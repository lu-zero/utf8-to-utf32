# riscv64: the RVV kernel

`src/riscv64.rs` holds the conversion kernel, `rvv_impl`, and the no-output
validator, `rvv_validate_impl`; both run their block loops as `global_asm!`
functions. It is gated behind the `rvv`
Cargo feature and needs a nightly toolchain (`riscv_target_feature` and, with
`std`, `stdarch_riscv_feature_detection`). Default stable builds do not compile
it.

Rust's `core::arch` has no RVV intrinsics yet, so the vector work is inline
assembly. The hot loop — validation, ASCII widening and decode — is one
`global_asm!` function, `rvv_blocks`, which owns the block loop and returns to
Rust only on an error or at the end of the input. That lets the three lookup
tables be loaded into vector registers **once** instead of once per block, and
removes the compiler barriers between the phases. The error path stays in Rust
so `scalar::run` and `scalar::step` keep ownership of the error semantics.

Rust has no stable RVV intrinsics: they need scalable vector types that are
still experimental upstream. SVE has them on nightly, RVV does not. The
repository's RVV issue records the compiler-side gaps and the rationale for the
global-asm approach.

The decode paths use fixed-width register groups sized for 32-byte vectors, so
the level requires **VLEN=256**. The Rust `decode_block` helper, which decodes
the valid prefix before an error, uses two 16-lane groups and 32-byte stack
buffers; the hot loop's 4-byte path compresses byte streams and widens them in
registers. `vlmax` is read once and each iteration takes
`n = min(remaining - 3, vlmax)` bytes; the level is unsupported on wider or
narrower vectors.

## Overview

The block is at most 32 bytes. Each iteration sets `vl` from `n` bytes, where the
three bytes not counted are lookahead for the shifted loads. `adv` is `n`,
shortened by up to three when a character starts near the end of the region;
`i` advances by `adv`, so every block starts on a character boundary and no
character is decoded before its last byte has been validated. The rest goes to
the scalar tail.

1. A cheap SEW=8 `vmsgtu.vx` + `vfirst.m` test detects an all-ASCII region.
2. ASCII is widened to u32 in one `e32, m4` group.
3. Otherwise validation runs at SEW=8 over **n** lanes and produces the first
   invalid position. Using `n` rather than `adv` here is essential: see below.
4. Decode computes candidate code points at SEW=8, then two unrolled SEW=32
   groups widen them with `vzext.vf4`, select a lead mask and compact with
   `vcompress.vm`.
5. A failing block decodes the characters before the cut with SIMD, then scalar
   resolves one character and covers a growing stretch before SIMD retries.

## Validation

The check is the Keiser–Lemire lookup scheme, as in the
[NEON](aarch64.md) and [VSX](ppc64.md) kernels. Three 16-byte tables are padded
to 32 bytes so one full-width `vle8.v` loads each. The previous byte (and the
two before it) come from `vslideup.vi` shifts of the loaded block; nibble
indices feed three `vrgather.vv` lookups whose AND is the error-class vector.

All boolean combining happens in **mask registers** with `vmand.mm`, `vmor.mm`,
`vmxor.mm` and `vmnot.m`. Doing it in data registers after `vmv.v.v` is wrong:
mask registers hold one bit per lane and the upper bits of a copied lane are
undefined, so AND/OR on those bytes produces spurious errors. The check:

- `must` is set where a 3-byte lead two back or a 4-byte lead three back needs
  a continuation here. XOR with the lookup's `TWO_CONTS` bit catches both a
  missing continuation and an unexpected one.
- A 4-byte lead one back is invalid outright (C0, C1 and F5+ too).

Overlong, surrogate and above-U+10FFFF sequences need no explicit range check:
the table entries already distinguish the second-byte classes after E0, ED, F0
and F4. An earlier version carried those compares over from the x86 bitmask
scheme; removing them kept conformance and the exhaustive sweep green.

The first bad lane marks where a problem becomes *visible*, which can be one
byte after the offending lead. The kernel never uses it as an error position:
it finds the last lead strictly before it and lets `scalar::run` and
`scalar::step` produce the exact `valid_up_to` and `error_len`.

A lead inside the block whose continuation lies past the shortened advance is
also bad. Without this term a lead just before the cut could be decoded with a
continuation that belongs to the next block, and the invalid sequence would be
missed. For the term to work, validation must run with **`vl = n`, not
`vl = adv`**: a claim by a lead at `adv - 1` lands on lane `adv`, which would be
invisible if `adv` were the vector length. `adv` is applied only as a mask on
the error result. Getting this wrong made the validator silently accept invalid
input when the hot loop was first moved into global asm.

`tests/conformance.rs` and `tests/exhaustive.rs` run every supported level,
so the RVV validator is checked against `core::str::from_utf8` and
`utf8_chunks` on random, structured and exhaustive inputs, including block
boundaries. On a riscv64 machine run `cargo +nightly test --release --features
rvv` after a change to the validator or a decode path.

## Decoding

Decoding is two phases. At SEW=8, one pass over the whole block computes the
three bytes of every candidate code point. The length class comes from three
unsigned compares against C0, E0 and F0; `vmerge.vvm` selects among the 1-, 2-,
3- and 4-byte candidates for each byte:

| Byte | 1-byte | 2-byte | 3-byte | 4-byte |
|---|---|---|---|---|
| low | `b0` | `(b0 << 6) \| (b1 & 0x3F)` | `(b1 << 6) \| (b2 & 0x3F)` | `(b2 << 6) \| (b3 & 0x3F)` |
| high | 0 | `(b0 >> 2) & 7` | `((b0 & 0x0F) << 4) \| ((b1 & 0x3C) >> 2)` | `((b1 & 0x0F) << 4) \| ((b2 & 0x3C) >> 2)` |
| top | 0 | 0 | 0 | `((b0 & 7) << 2) \| ((b1 & 0x30) >> 4)` |

`vsll`/`vsrl` at SEW=8 keep only the low byte of each shift, which is exactly
the byte needed. The three byte vectors and the original `b0` are stored to
four 32-byte stack buffers. This is the `decode_block` helper in Rust, used only
for the valid prefix before an error; the hot loop's 4-byte path no longer does
this (see below).

At SEW=32 with **LMUL=2** the second phase loops over up to two
16-lane groups, each covering 16 bytes. Bytes from each buffer are widened with `vzext.vf4`,
combined as `lo | hi << 8 | top << 16`, and compacted with `vcompress.vm` under
a lead mask rebuilt from the widened `b0`. `vpopc.m` returns the character count
and the destination pointer advances by four times that count. LMUL=2 gives 16
u32 lanes at VLEN=256, so up to two iterations cover a 32-byte block. The lead mask is
the inverse of "continuation" (`b0 >= 0x80 && b0 < 0xC0`), ANDed with `idx < vl`
and built from `vid.v`. Each store writes `vl = min(rem, 16)` lanes rather than the
whole vector; lanes past the count are overwritten by the next store, which is
why `dst` must be at least `src.len()` long.

This replaced an earlier design that computed full u32 candidates four times
(four SEW=32 iterations per block). The byte-domain form does that arithmetic
once at SEW=8; combined with the global-asm loop it took the non-ASCII rows from
0.05 to 0.10–0.11 GB/s on the X60.

An LMUL=4 variant would cover the block in one SEW=32 group. Widening alone
works at `e32, m4` with non-overlapping registers (the ASCII path uses it), but
`vcompress.vm` at m4 needs a mask group that overlaps the data group on this
CPU and traps, so decode stays at m2.

The hot loop's 3-byte path (`Ldecode_3byte` in the `global_asm!`) assembles
code points with a masked `vwaddu.wv` whose masked-off lanes hold ASCII code
points already computed by `vwmulu.vv`. The `vsetvli` before it therefore uses
`ta, mu` (mask undisturbed): under `ta, ma`, RVV 1.0 permits vma=1 hardware to
overwrite those lanes with all-1s, corrupting ASCII output (issue #4,
demonstrated on QEMU with `rvv_ma_all_1s=true`; the X60 does not exhibit it).
That was the only masked write with live inactive lanes in `src/riscv64.rs`;
the other `ta, ma` sites govern unmasked ops, fully-defined `vmerge.vvm`
lanes, or `vcompress.vm` tails that are never read. Verified on f3_4
(2027-01-01) with the fix folded in: full suite green (conformance 7/7,
exhaustive 2/2, doctests 3/3) under `MALLOC_CHECK_=3`, and an ABBA×2 bench
A/B against the pre-fix tree shows every RVV row identical within noise
(rvv slice fn cjk 0.195–0.197 GB/s on both sides), so mask-undisturbed is
perf-neutral on the X60. Fix by carlosqwqqwq (PR #5).

## Error-dense input

`ERR_STRETCH` scalar bytes are decoded after a failing block, doubled for each
consecutive failure up to `ERR_BACKOFF_MAX`. This follows the other kernels:
validation, prefix decode and a restart on every error would otherwise dominate
on input with an error every few bytes.

## No-output validation

`rvv_validate_blocks` is a second `global_asm!` function: the block load,
boundary advance and lookup validation of `rvv_blocks`, without the decode and
store paths. It returns the index where validation stopped — the start of the
first bad block, or of the scalar tail — and the Rust wrapper finishes with
`scalar::validate_from`, so error positions keep exact std semantics. There is
no re-entry: unlike the conversion loop, which decodes the valid prefix and
resolves one character before retrying, the validator stops at the first bad
block and lets scalar resolve everything from there.

The validation sequence is verbatim from `rvv_blocks`: tables in v28..=v30 and
lane indices in v24 loaded once at entry, previous-byte slides v10..=v12,
three `vrgather.vv` lookups, all boolean combining in mask registers, `vl = n`
with `adv` applied only as a mask on the error result, and the extra term for
a lead whose continuation lies past the shortened advance. ASCII regions
advance by `n`; other blocks by `adv`. No stack is used. Labels are
`V`-prefixed to stay distinct from `rvv_blocks` in the shared assembly unit.

`Level::Rvv` maps to `validate_rvv` in `validate_kernel()` under
`all(target_arch = "riscv64", feature = "rvv")`; other levels keep the scalar
validator. Inputs below 35 bytes (`vlmax + 3`, with `supported()` gating vlmax
to 32) never reach the asm loop and take the direct scalar call, as on aarch64
and wasm32 below 64 bytes; the sweep below measures both sides of that
threshold.

## Measured behaviour

Measured on `f3_4`, a Spacemit X60 riscv64 machine with the V extension, with
Rust 1.102 nightly, an LTO release build and `--features rvv`. Each figure is
GB/s of UTF-8 input, the median of 7 runs of about 1 MB. The full table,
including the other implementations, is in `bench/results/riscv.md`; it came
from `CXXFLAGS="-march=rv64gcv" cargo +nightly run --release -p utf32-bench
--features utf8-to-utf32/rvv`. The `CXXFLAGS` setting is required: without the V
extension in the C++ build, simdutf's RVV backend is not compiled and its row
measures the generic scalar fallback instead.

| GB/s | ascii | latin | cjk | box/mixed | emoji | dirty |
|---|---|---|---|---|---|---|
| simdutf 0.7 RVV | 1.29 | 0.28 | 0.37 | 0.30 | 0.27 | – |
| scalar slice fn | 0.39 | 0.09 | 0.11 | 0.08 | 0.09 | – |
| RVV slice fn | 1.30 | 0.20 | 0.20 | 0.19 | 0.19 | – |
| RVV lossy_into (C1) | 1.29 | 0.20 | 0.20 | 0.19 | 0.21 | 0.08 |

The figures above are one run; the `bench/results/riscv.md` file is another,
and the non-ASCII rows differ by a few hundredths between runs on this machine.
RVV beats scalar on every clean class: 1.30 against 0.39 on ASCII, about 2x on
Latin, CJK and box, and 0.19 against 0.09 on emoji. ASCII was sped up by testing
for it right after the block load, before the scalar advance chain, and widening
from the loaded vector instead of reloading it. The non-ASCII gains come from
the signed-byte lead mask, the max-classified 1-2/1-3 byte fast paths and the
compress-then-widen 4-byte path. The `Decoder`'s ASCII path is 2.59 against
scalar's 0.69. Dirty input is about even in lossy mode; the `Decoder` is
slower there (0.03 against 0.05), the same restart cost described in
[the main architecture page](../architecture.md).

The remaining headroom is now limited to the 2- to 4-byte classes: simdutf's
RVV backend, the `rvv-bench` implementation later upstreamed into simdutf, is
still faster there — 0.37 against 0.20 on CJK and 0.27 against 0.19 on emoji —
but we match it on ASCII (1.30 against 1.29 GB/s). Both paths now use the same
compress-then-widen arithmetic, so the gap lies in the loop structure (VLA and
an m2-to-2xm1 unroll with early exit) and in our error and `Decoder` layering.
Earlier result files recorded simdutf near scalar here, which was the scalar
fallback from a C++ build without the V extension, not its vector code.

The validator was changed from a ~90-instruction compare tree to three
`vrgather.vv` lookups with mask-register boolean logic. A microbenchmark of
2,000,000 calls on 32-byte CJK input ran in 236 ms against 363 ms for the
compare tree (1.54x) on this machine, same release build and tool. That gain is
not visible in the end-to-end table: the SEW=32 decode dominated until the
byte-domain rewrite, and the global-asm loop then lifted the non-ASCII rows to
0.10–0.11; the later fast paths took them to 0.19–0.20.

The ASCII path needed two changes: a cheap `vfirst.m` non-ASCII test before the
full validator (running it on every block had made ASCII 0.15 GB/s), and
widening with `e32, m4` in one instruction group instead of an m1 loop. The
source and destination must not share the `v0..=v3` register group: `v1`/`v2`
traps with SIGILL, while the first version's `v4`/`v8` and the current
global-asm `v16`/`v20` are safe. The ASCII path sets `vl` from the block length, but the VLEN=256 gate and
loop guard make that always 32, so the kernel as a whole is fixed-width; it
kept throughput on this machine, where a full register is already 32 bytes.
The non-ASCII decode remains fixed to VLEN=256 by its register groups and the
error-prefix helper's 32-byte buffers.

### Validation only (2026-12-27)

`validate_rvv`, measured on f3_4 with nightly 1.102, LTO release,
`CXXFLAGS="-march=rv64gcv"`, pinned to core 7, base and patched binaries
alternated in two ABBA blocks (four processes per side, each reporting
median of 7 per row; table is the median across processes). Raw logs:
`/tmp/rvv-bench/` on the host. The patched binary predates the 35-byte
direct-scalar threshold, which only affects inputs below 35 bytes; the
~1 MB rows below are unchanged by it, and conformance plus exhaustive
were re-run green on hardware after the threshold. A final re-run with
the threshold binary (tree 51d2b08) on 2026-12-27 confirmed the table:
two processes pinned to core 7 gave `ours rvv validate`
2.51/0.40/0.39/0.39/0.38 GB/s, drift at or below 0.02 GB/s per row,
within noise of the pre-threshold numbers. Raw logs: /tmp/rvv-final/ on
the host.

| GB/s | ascii | latin | cjk | box/mixed | emoji |
|---|---|---|---|---|---|
| ours scalar validate | 0.64 | 0.16 | 0.08 | 0.19 | 0.17 |
| ours rvv validate | 2.52 | 0.40 | 0.39 | 0.39 | 0.39 |
| std validate | 2.16 | 0.21 | 0.20 | 0.20 | 0.23 |
| simdutf C++ validate | 4.84 | 0.98 | 0.98 | 0.98 | 0.98 |

3.94x/2.50x/4.88x/2.05x/2.26x over scalar validate; wins over std
validate on every class (1.2x-2.0x). simdutf's RVV backend stays ahead
at pure validation (0.40x-0.52x of simdutf C++ validate). Conversion
guardrails between base and patched binaries are within 0.8% on every
row.

Sweep (external probe, median of 3 processes, ABBA order, pinned core 7;
pre-threshold rows in /tmp/rvv-bench/rvv-sweep-1..3, post-threshold
re-run 2026-12-27 in /tmp/rvv-final/sweep-1..3):

- Below 35 bytes the threshold makes both levels the direct scalar call;
  before it, inputs of 8-32 bytes paid the table setup and lost
  0.59x-0.93x (ascii len=8: 62.5 -> 104.4 ns). The post-threshold re-run
  measured 0.87x-0.98x (ascii len=8: 63.4 -> 72.4 ns), a constant ~8-10 ns
  from `validate_with` checking `level.is_supported()` before the direct
  scalar return while `riscv64::supported()` re-reads vlmax through
  `vlen_bytes()` on every call; the default `validate()` guard has no
  level check and is at parity by construction. Caching `supported()`
  in a static removed ~5-6 ns per call (post-caching sweep 2026-12-27:
  sub-35-byte rows 0.95x-1.00x, ascii len=8 72.4 -> 67.5 ns, parity at
  63-65 bytes; raw logs /tmp/rvv-cache/ on the host); the remaining ~3 ns
  is the cached atomic load plus branch in the support check itself.
- 35-96 byte inputs win 1.4x-3.5x on non-ASCII classes; one-block ASCII
  loses a few percent to table setup.
- Long valid inputs win 3.0x-6.8x.
- Errors in the first block cost 1.3x-2.6x (byte 0: 77.5 -> 202.7 ns,
  byte 63: 161.5 -> 291.5 ns); errors at byte 1024+ and truncated tails
  are 2.7x-3.2x faster.

### Ideas that were evaluated

| Idea | Outcome |
|---|---|
| ALU-only validation when no byte below `adv` is `>= 0xE0`, after rogue-unit's 1+2-byte tier (the NEON experiment in [aarch64.md](aarch64.md)): mask-register compares instead of the three `vrgather.vv` lookups, the class test doubling as the decode 3-byte test | Rejected. Correctness held on hardware (conformance 6/6, exhaustive 2/2), but Latin gained only 0.8% (0.194 to 0.196 GB/s) while every lookup-path class lost: CJK 0.196 to 0.191, box 0.188 to 0.185, emoji 0.193 to 0.179; ascii and dirty unchanged. utf32-bench, median of 7, base and patched binaries alternated on one pinned core of f3_4, 3-decimal print. `rvv_blocks` grew 250 to 270 instructions and 16 to 20 branches; on this in-order core the added taken branches cost more than the gathers saved. |
| No-output validation kernel (`rvv_validate_blocks`) | Kept: 2.1x-4.9x over scalar validate on ~1 MB clean inputs and wins over std validate on every class; early errors in the first block 1.3x-2.6x slower (scalar resolves from the block start), late errors 2.7x-3.2x faster; inputs below 35 B take the direct scalar call. Numbers in `bench/results/riscv.md`. |

## Why the hot loop is `global_asm!`

The first implementation used separate `asm!` helpers per phase. That costs
three things the intrinsic-based NEON and VSX kernels do not pay:

- the three lookup tables reload on **every block** (`vle8.v` into fresh
  registers), where NEON loads them once at kernel entry;
- every `asm!` is a compiler barrier, so LLVM cannot schedule or allocate
  registers across the phases and emits its own `vsetvli` when it spills;
- the constants and pointers are re-materialised per helper.

`rvv_blocks` fixes all three: one function owns the block loop, so the tables
are loaded once at entry into `v28..=v30`, constants stay in registers, and no
compiler barrier sits between validation and decode. It returns
`(i, o, first_bad)` to Rust on an error; Rust computes the cut, uses the Rust
`decode_block` helper for the valid prefix, then `scalar::run`/`step` resolve
the error and re-enter. Error semantics therefore stay in `scalar`.

The source still needs `.option arch, +v` — LLVM does not enable the extension
for a bare `global_asm!` block. The tables are Rust statics referenced with
`sym` operands rather than in an assembly `.rodata` section.

## What still waits on compiler support

- **The error-prefix decode stack buffers.** Four 32-byte buffers carry
  lo/hi/top/b0 from SEW=8 to SEW=32 in `decode_block`. Inside one asm function
  they could stay in vector registers, but the extension state and groups
  have to be managed by hand;
  LMUL=2 groups overlap easily (writing `vle8.v v9` after `vzext.vf4 v8` corrupts
  the `v8..=v9` widened value), and a real mistake here produces SIGILL or
  SIGBUS rather than a compile error.
- **`vsetvli` state is not modelled by rustc.** No `asm!` block here emits `~{vtype}`/`~{vl}` clobbers and none sets
  `preserves_flags` (all three use only `options(nostack)`), so LLVM assumes the
  vector state dies at each `asm!` boundary anyway. Real RVV
  intrinsics with scalable vector types would let the kernel be ordinary Rust
  like NEON/VSX. Typed vector operands in inline assembly help with operand
  naming but do not model this state.
- **`vrgather.vv` is a general gather**, not a dedicated table shuffle like
  NEON `tbl` or VSX `vec_perm`. This one is hardware, not compiler.

## Acknowledgements

The signed-byte non-continuation mask and the max-classified 1-2/1-3 byte
decode fast paths are inspired by [Olaf Bernstein’s `rvv-bench`
`vector-utf`](https://github.com/camel-cdr/rvv-bench/blob/main/vector-utf/8toN_gather.c)
and its accompanying [article](https://camel-cdr.github.io/rvv-bench-results/articles/vector-utf.html).
The 4-byte decode path contains routines translated from `vector-utf`, under
the MIT notice in [`LICENSE-rvv-bench`](../LICENSE-rvv-bench).
