# wasm32: the SIMD128 kernel

`src/wasm32.rs` holds one kernel, `wasm_impl`, a port of the
[NEON design](aarch64.md) to wasm SIMD128 (`v128`, stable since Rust 1.54).
The block structure, validation scheme and compaction tables are identical;
the instruction-set differences force specific mappings, listed below. The
module is compiled only when `target_feature = "simd128"` is enabled, so
builds without `+simd128` emit no SIMD code at all and dispatch falls back to
the scalar kernel.

## Overview

The input is processed in **64-byte blocks** (four `v128` vectors), exactly
like NEON. The loop runs while `i + 80 <= len`: the block covers 64 bytes and the
decoders' shifted loads reach at most byte 66, so the bound leaves a 13-byte
cushion. What is left goes to the scalar tail.

```mermaid
%%{init: {"theme":"base","themeVariables":{"fontFamily":"ui-sans-serif,system-ui,Segoe UI,Arial,sans-serif","primaryColor":"#5fafaf14","primaryBorderColor":"#5faf5f","primaryTextColor":"#5fafaf","lineColor":"#8a8a8a","edgeLabelBackground":"#ffffff"}}}%%
flowchart TB
    classDef teal fill:#5fafaf14,stroke:#5fafaf,stroke-width:1.5px,color:#5fafaf
    classDef green fill:#5faf5f14,stroke:#5faf5f,stroke-width:1.5px,color:#5faf5f
    classDef grey fill:#8a8a8a14,stroke:#8a8a8a,stroke-width:1.5px,stroke-dasharray:5 3,color:#8a8a8a

    load["load 4 × 16 B (1-aligned v128.load)"]:::teal
    mx["any byte >= 0x80 / 0xE0 / 0xF0?<br/>(bitmask tests, no horizontal max)"]:::teal
    asc{"all ASCII?"}:::teal
    widen["widen 64 bytes to u32<br/>(extend_low/high_u8x16 + _u16x8)"]:::green
    val["validate each 16 B vector<br/>(Keiser–Lemire, 3 swizzle lookups)"]:::teal
    lead["64-bit lead mask<br/>(4 × i8x16.bitmask)"]:::teal
    bad{"any error lane?<br/>(v128.any_true)"}:::teal
    adv["advance: 64, or 61 to 63 if a<br/>character starts in the last 3 bytes<br/>and runs past the block"]:::teal
    dec["decode_block: 4 quarters,<br/>byte-domain arithmetic + swizzle compaction"]:::green
    cut["cut = last lead before the first error lane<br/>decode the characters before cut"]:::teal
    scalar["scalar resolves ONE character<br/>then a backoff stretch"]:::grey
    next(["next block at i"]):::teal

    load --> mx --> asc
    asc -- yes --> widen --> next
    asc -- no --> val --> lead --> bad
    bad -- no --> adv --> dec --> next
    bad -- yes --> cut --> scalar --> next
```

### Invariants

The three kernel-contract invariants of [architecture.md](architecture.md)
hold unchanged: blocks start on a character boundary, `o <= i` with stores
bounded by `dst >= src.len()`, and a block that fails validation writes only
its valid prefix. Two wasm-specific facts the port relies on (both verified
against the stdarch sources and empirically on node):

- **`v128_load`/`v128_store` are 1-aligned** (`read_unaligned`/`write_unaligned`
  in stdarch), so the decoders' shifted loads at `p+1`..`p+3` and the block
  loads at drifting offsets are plain intrinsics, no shuffle-based
  realignment needed.
- **There is no runtime feature-detect macro for wasm** in rustc 1.101
  (checked against the standard library sources), so `Level::Wasm` support is
  compile-time `cfg!(target_feature = "simd128")` only.

## Platform constraints

- **Building**: `simd128` is not in the default target features of
  `wasm32-unknown-unknown` or `wasm32-wasip2` (checked with
  `rustc --print cfg`). Enable it with `RUSTFLAGS="-C target-feature=+simd128"`.
  Without it the module is cfg'd out entirely: the wasm binary contains no
  SIMD instructions, instantiates on any engine, and `Level::Wasm` is
  unsupported so dispatch uses scalar.
- **Intrinsic mappings** (names verified against the rustc 1.101 stdarch
  sources and a compile probe): `vld1q_u8` → `v128_load`, `vqtbl1q_u8` →
  `i8x16_swizzle` (indices >= 16 give 0, same as `tbl`), `vextq_u8` → const
  `i8x16_shuffle` of the two adjacent vectors, the `vpaddq` movemask chain →
  one `i8x16_bitmask` (returns `u16`; four of them combine into the u64 lead
  mask), `vmaxvq_u8` → bitmask tests (`u8x16_ge` + `bitmask != 0`), `vbslq_u8`
  → `v128_bitselect(x, y, mask)`, `vzip1/2q_u8/u16` → const `i8x16_shuffle`
  index lists, `vqsubq_u8` → `u8x16_sub_sat`, `vmovl` →
  `i16x8_extend_low/high_u8x16` + `i32x4_extend_low/high_u16x8`.
- **No `vcompress` on wasm** — but compaction does not need it: NEON's
  table-driven compaction (`TBL_PAIRS`, `TBL_U32`, precomputed `const fn`
  index vectors) ports directly to `i8x16_swizzle`, and `count_ones` replaces
  the `CNT8` table (wasm has a native `i32.popcnt`).
- **Fixed 128-bit vectors**: no RVV-style vector-length agility; the block is
  always four vectors.

## Validation

Identical to NEON: the same `B1_HIGH`/`B1_LOW`/`B2_HIGH` tables and bit
encoding, three lookups on the nibbles of the previous and current bytes,
combined with AND. The previous-byte vectors `p1`/`p2`/`p3` replace
`vextq_u8::<15/14/13>(prev, a)` with const `i8x16_shuffle`s of `(prev, a)`:
lane `i` of `p1` is byte `i-1` of `a`, lane 0 being the last byte of `prev`.
The `LONG` term (continuation required by a 3/4-byte lead two or three bytes
back) uses `u8x16_sub_sat` against `0x60`/`0x70`, OR, AND `0x80`, XOR with the
lookup result — and is skipped entirely (`validate::<false>`) when a bitmask
test shows no byte >= 0xE0 in the block.

## The lead mask

`cs = i8x16_lt(v, splat(-64))` — a *signed* compare, true exactly for
continuation bytes `0x80..=0xBF`. Four `i8x16_bitmask` results combine into
the u64 lead mask (`leads = !movemask64(...)`), where NEON needed a `vpaddq`
chain per vector.

## Decoding

Byte-domain arithmetic as in NEON, with two wasm-specific helpers:

- `sli::<N>(a, b)` ports `vsliq_n_u8::<N>(a, b)`, which is
  `(b << N) | (a & ((1 << N) - 1))` — the **first** argument supplies the
  inserted low bits, the **second** is shifted left. (Derived from the decode
  math; getting this order wrong silently misdecodes.)
- Class selects use `v128_bitselect(x, y, mask)` = NEON's `vbslq_u8(mask, x, y)`.

Zips are const `i8x16_shuffle` index lists, and compaction is the NEON
`TBL_PAIRS`/`TBL_U32` tables applied with `i8x16_swizzle`; `count_ones`
replaces the `CNT8` lookup table. Quarters whose leads are **all** 4-byte
leads (`lm & !bitmask(m4) == 0`) go to `decode_wide4`, which skips the
2/3-byte arithmetic and the class selects entirely — lanes that are not leads
produce garbage that compaction discards.

## Failing blocks

Identical to NEON: `cut` is the last lead before the first bad lane, the
characters before it are decoded with SIMD, then the scalar path resolves
exactly one character (`scalar::run` + `scalar::step` with the mode) and
covers a backoff stretch (`ERR_STRETCH << streak`, capped at
`ERR_BACKOFF_MAX`), after which SIMD restarts. Error semantics stay entirely
in the scalar module.

## Dispatch

`Level::Wasm = 8` (public variant; breaking for downstream exhaustive
matches, hence the 0.3.0 version bump). `is_supported` is
`cfg!(target_feature = "simd128")` on wasm32, so `detect()` picks `Wasm`
automatically on SIMD builds and `UTF32_LEVEL=wasm` works through
`from_name`. Without `+simd128` the `kernel()`/`ascii_len()` arms are cfg'd
out and the wildcard arms return the scalar functions.

## Measured behaviour

Measured with an **external harness** (`/tmp/wasm-harness`, not in-tree)
running on **node v24.14.0 / V8** (TurboFan after warmup) on the AmpereOne
aarch64 host: 1 MB inputs, ABBA alternation against `Level::Scalar`, best of
3 rounds. Ratios were stable across three runs to within a few percent.

| class | scalar GB/s | wasm GB/s | ratio |
|---|---|---|---|
| ASCII | 1.94 | 4.52 | 2.33x |
| Latin (2-byte) | 0.68 | 1.07 | 1.58x |
| CJK (3-byte) | 0.64 | 0.98 | 1.53x |
| box drawing and ASCII | 0.58 | 0.94 | 1.63x |
| emoji (4-byte) | 0.75 | 0.82 | 1.10x |
| dirty (lossy) | 0.48 | 0.55 | 1.16x |

Correctness on wasm: **0 mismatches** over the ported in-tree suite —
20,000-iteration random fuzz, block-boundary sweeps, error runs, exhaustive
pairs, all Unicode scalar values, a sampled exhaustive 3-byte cross product
and sampled 4-byte leads — with strict results checked against
`core::str::from_utf8` (including `valid_up_to`/`error_len`/`written`) and
lossy results against `utf8_chunks` and `String::from_utf8_lossy`. Bench
checksums are identical between the scalar and wasm levels on every class.

Caveats: measurements are **V8-only** (other engines such as JSC or wasmtime
are untested), come from an external harness rather than the in-tree
`utf32-bench` (which cannot run on `wasm32-unknown-unknown` —
`std::time::Instant` has no clock there), and absolute GB/s are not
comparable with the other architecture pages.

### Ideas that were evaluated

| Idea | Outcome |
|---|---|
| `decode_wide4`: skip 2/3-byte arithmetic and class selects in quarters whose leads are all 4-byte | Kept: emoji went from 0.90x (a loss) to 1.10x on V8; conformance stayed at 0 mismatches. |
| Runtime SIMD detection at dispatch | Not possible: rustc 1.101 has no wasm feature-detect macro; detection is compile-time `cfg!(target_feature = "simd128")` only. |
| In-tree wasm tests via `wasm-bindgen-test` | Not attempted: an external node harness was used instead; adding the dev-dependency is a separate decision. |

### Known weak spots

- **emoji (pure 4-byte input)** is the weakest class at ≈1.1x: `decode_wide`
  remains the heaviest path (three output bytes per position plus four
  compaction groups). `decode_wide4` recovered it from a 0.90x loss.
- **dirty input** wins only ≈1.16x: the error path is scalar-dominated, as on
  the other kernels.
- All measurements are V8-only; engine-specific results may differ.
