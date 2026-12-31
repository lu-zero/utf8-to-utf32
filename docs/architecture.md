# Architecture

How the crate turns UTF-8 into UTF-32: the public layers, how a kernel is
chosen, what every kernel has to do, and where to look for each architecture.

- [x86 / x86_64](architecture/x86.md): SSE4.1, AVX2 and AVX-512 kernels.
- [aarch64](architecture/aarch64.md): the NEON kernel.
- [powerpc64](architecture/ppc64.md): the VSX kernel (nightly, `vsx` feature).
- [riscv64](architecture/riscv.md): the RVV kernel (nightly, `rvv` feature).
- [wasm32](architecture/wasm.md): the SIMD128 kernel (`+simd128` target feature).

The diagrams use mermaid. Teal boxes are the main path, green boxes are
decoding, and dashed grey boxes are fallbacks.

## Layers

```mermaid
%%{init: {"theme":"base","themeVariables":{"fontFamily":"ui-sans-serif,system-ui,Segoe UI,Helvetica,Arial,sans-serif","primaryColor":"#5fafaf14","primaryBorderColor":"#5fafaf","primaryTextColor":"#5fafaf","lineColor":"#8a8a8a","textColor":"#8a8a8a","edgeLabelBackground":"transparent","clusterBkg":"#8a8a8a0d","clusterBorder":"#8a8a8a"}}}%%
flowchart TB
    classDef teal fill:#5fafaf14,stroke:#5fafaf,stroke-width:1.5px,color:#5fafaf
    classDef green fill:#5faf5f14,stroke:#5faf5f,stroke-width:1.5px,color:#5faf5f
    classDef grey fill:#8a8a8a14,stroke:#8a8a8a,stroke-width:1.5px,stroke-dasharray:5 3,color:#8a8a8a

    subgraph api["public API (src/lib.rs)"]
        direction LR
        validate["validate / validate_with<br/>borrowed &str, std errors"]:::teal
        strict["utf8_to_utf32<br/>strict, std errors"]:::teal
        lossy["utf8_to_utf32_lossy[_into]<br/>U+FFFD or raw C1"]:::teal
        dec["Decoder / Pieces<br/>Ascii, Wide, Invalid, Incomplete"]:::teal
    end

    disp["Level + active_level()<br/>detect once, cache a fn pointer"]:::teal
    vdisp["ValidateKernel dispatch<br/>separate cached fn pointer"]:::teal
    sse_val["x86.rs<br/>SSE4.1 validation, no output"]:::green
    avx2_val["x86.rs<br/>AVX2 validation, no output"]:::green
    avx512_val["x86.rs<br/>AVX-512 validation, no output"]:::green
    neon_val["aarch64.rs<br/>NEON validation, no output"]:::green
    ppc_val["powerpc64.rs<br/>VSX validation, no output"]:::green
    wasm_val["wasm32.rs<br/>SIMD128 validation, no output"]:::green
    rvv_val["riscv64.rs<br/>RVV validation, no output"]:::green

    subgraph kern["kernels: unsafe fn(&[u8], *mut u32, mode) -> Result"]
        direction LR
        x86["x86.rs<br/>SSE4.1, AVX2, AVX-512"]:::green
        arm["aarch64.rs<br/>NEON"]:::green
        ppc["powerpc64.rs<br/>VSX"]:::green
        riscv["riscv64.rs<br/>RVV"]:::green
        wasm["wasm32.rs<br/>SIMD128"]:::green
        sc["scalar.rs<br/>portable, exact errors"]:::grey
    end

    validate --> vdisp
    vdisp --> sse_val
    vdisp --> avx2_val
    vdisp --> avx512_val
    vdisp --> neon_val
    vdisp --> ppc_val
    vdisp --> wasm_val
    vdisp --> rvv_val
    vdisp --> sc
    strict --> disp
    lossy --> disp
    dec --> disp
    disp --> x86
    disp --> arm
    disp --> ppc
    disp --> riscv
    disp --> wasm
    disp --> sc
    x86 -. "tails, bad blocks" .-> sc
    arm -. "tails, bad blocks" .-> sc
    ppc -. "tails, bad blocks" .-> sc
    riscv -. "tails, bad blocks" .-> sc
    wasm -. "tails, bad blocks" .-> sc
```

Every conversion function ends up in one *kernel*, a function of this shape:

```rust
type Kernel = unsafe fn(&[u8], *mut u32, Mode) -> Result<usize, Utf32Error>;
```

The third argument is the *mode*: `Mode::Strict` returns the first error,
`Mode::Lossy` replaces each maximal invalid subpart with U+FFFD, and
`Mode::LossyC1` also lets a lone `0x80..=0x9F` byte through as its raw value.
The mode only matters when an error is met, and errors are always resolved by
the scalar code, so the SIMD kernels do not need to know about it beyond
passing it on.

`validate` and `validate_with` use a separate `ValidateKernel`, not the
conversion `Kernel`. SSE4.1 and AVX2 reuse their bitmask block checks without
output; AVX-512, NEON, VSX, wasm32 and RVV use Keiser–Lemire lookup
validators; `Scalar` uses the scalar walk.
Inputs below 64 bytes bypass dispatch for a direct scalar call on x86,
x86_64, aarch64, wasm32 and powerpc64 with the `vsx` feature; RVV uses 35
bytes. Bad blocks and tails use `scalar::validate_from` from the block
boundary (or up to 3 bytes before it for fixed-stride lookup blocks) for
absolute std error positions. Conversion kernels still
require a `src.len()`-element destination and write whole vectors.

Explicit-level APIs (`validate_with`, `utf8_to_utf32_with`, the lossy `*_with`
variants and `Decoder::with_level`) return `Error::Unsupported` when the
requested level cannot run here instead of panicking; input errors keep their
`Utf8Error`/`Utf32Error` semantics inside the same `Error` enum. The
destination-length assert stays: it guards the unsafe whole-vector stores, not
caller mistaking a level.

## Dispatch

`Level` lists the implementations (`Scalar`, `Sse41`, `Avx2`, `Avx512`,
`Neon`, `Vsx`, `Rvv`, `Wasm`). `Level::is_supported` uses runtime detection with `std` and
compile-time target features without it (`Wasm` is compile-time only even with
`std`: wasm has no runtime feature-detect macro, and the kernel module is
cfg'd on `target_feature = "simd128"` so non-SIMD builds emit no SIMD code).
`active_level()` picks the best
supported level, or the one named by `UTF32_LEVEL`, and caches it. Conversion
and validation function pointers have separate `AtomicPtr` caches, so those
hot paths are one relaxed load and one indirect call. Aarch64 and wasm32
validation below 64 bytes bypasses the cache for a direct scalar call. The `*_with(Level, ..)`
functions skip those caches and are what the tests use; benchmarks cover both
explicit levels and cached dispatch.

## What a kernel must do

All conversion kernels, whatever the architecture, follow the same contract
and the same overall loop:

```mermaid
%%{init: {"theme":"base","themeVariables":{"fontFamily":"ui-sans-serif,system-ui,Segoe UI,Helvetica,Arial,sans-serif","primaryColor":"#5fafaf14","primaryBorderColor":"#5fafaf","primaryTextColor":"#5fafaf","lineColor":"#8a8a8a","textColor":"#8a8a8a","edgeLabelBackground":"transparent"}}}%%
flowchart TB
    classDef teal fill:#5fafaf14,stroke:#5fafaf,stroke-width:1.5px,color:#5fafaf
    classDef green fill:#5faf5f14,stroke:#5faf5f,stroke-width:1.5px,color:#5faf5f
    classDef grey fill:#8a8a8a14,stroke:#8a8a8a,stroke-width:1.5px,stroke-dasharray:5 3,color:#8a8a8a

    start(["i = start of a character"]):::teal
    room{"enough input left<br/>for one block?"}:::teal
    ascii{"block all ASCII?"}:::teal
    widen["widen to u32, advance"]:::green
    check["validate the block"]:::teal
    ok{"valid?"}:::teal
    decode["decode the characters<br/>that end inside the block"]:::green
    bad["scalar resolves the bad spot:<br/>return the error, or write<br/>U+FFFD and continue"]:::grey
    tail["scalar tail"]:::grey
    done(["Ok(written)"]):::teal

    start --> room
    room -- yes --> ascii
    room -- no --> tail
    ascii -- yes --> widen --> start
    ascii -- no --> check --> ok
    ok -- yes --> decode --> start
    ok -- no --> bad --> start
    tail --> done
```

Three rules hold for all of them:

1. **A block starts on a character boundary.** The kernel never begins in the
   middle of a character, so validation never has to look at bytes before the
   block. A character cut by the end of the block is left for the next block
   (the block is shortened), never decoded early.
2. **The scalar code owns the error semantics.** A kernel only decides *that* a
   block is bad. The exact `valid_up_to`, `error_len` and the lossy
   replacement all come from `scalar::run` and `scalar::step`, which follow
   `core::str::from_utf8` byte for byte.
3. **Output stores are wider than the output.** Compaction writes a whole
   vector and then advances `o` by the number of characters, so garbage lands
   past `o` and is overwritten by the next store. That is why `dst` must be at
   least `src.len()` long even when fewer code points result: every store stays
   below `i + block`, and `o <= i` always holds because a character is at least
   one byte. A kernel also stops one block early (the *lookahead*) so
   unaligned loads never leave `src`.

## The scalar module

`src/scalar.rs` is both the fallback level and the error resolver.

| Function | Role |
|---|---|
| `decode_one` | Decodes one non-ASCII character. Returns the code point and length, or `Err(Some(n))` for an invalid subpart of `n` bytes, or `Err(None)` for a valid but truncated tail. The range checks after `E0`, `ED`, `F0` and `F4` live here. |
| `validate` | Validates without output for the public validation API, skipping ASCII runs and reporting errors through `decode_one`. |
| `validate_from` | On x86, x86_64, aarch64, powerpc64 (`vsx` feature), wasm32 and RVV (`rvv` feature), validates a suffix and rebases `valid_up_to` to the full input for SIMD bad-block and tail fallback. |
| `run` | Decodes characters from `i` until `i >= until`, widening 8 ASCII bytes at a time. Stops with the exact error. |
| `step` | Resolves a decode error: strict returns it, lossy modes write U+FFFD (or the raw C1 byte) and return the position after the invalid subpart. Inlined into its callers — an outlined helper here made the per-error cost depend on register allocation around the call. |
| `finish` | The scalar tail loop used when a kernel runs out of blocks. |
| `ascii_len` | Length of the leading ASCII run, used by the `Decoder` and validation. |

A kernel calls `step(run(src, i, end, dst, o), ..)` whenever it gives up on
SIMD, and carries on from the position and output index it returns.

## The `Decoder`

`Decoder` wraps a kernel for terminal-style use. It owns a scratch `Vec<u32>`
and a `Pieces` cursor over one input:

```mermaid
%%{init: {"theme":"base","themeVariables":{"fontFamily":"ui-sans-serif,system-ui,Segoe UI,Helvetica,Arial,sans-serif","primaryColor":"#5fafaf14","primaryBorderColor":"#5fafaf","primaryTextColor":"#5fafaf","lineColor":"#8a8a8a","textColor":"#8a8a8a","edgeLabelBackground":"transparent"}}}%%
flowchart LR
    classDef teal fill:#5fafaf14,stroke:#5fafaf,stroke-width:1.5px,color:#5fafaf
    classDef green fill:#5faf5f14,stroke:#5faf5f,stroke-width:1.5px,color:#5faf5f
    classDef grey fill:#8a8a8a14,stroke:#8a8a8a,stroke-width:1.5px,stroke-dasharray:5 3,color:#8a8a8a

    next["next_piece()"]:::teal
    pend{"error pending<br/>at this position?"}:::teal
    asc{"ASCII run<br/>≥ 16 bytes<br/>or at the end?"}:::teal
    win["strict kernel on a window<br/>of up to 16 KiB"]:::green
    pInv["Piece::Invalid"]:::grey
    pAsc["Piece::Ascii"]:::teal
    pWide["Piece::Wide"]:::green
    pInc["Piece::Incomplete"]:::grey

    next --> pend
    pend -- yes --> pInv
    pend -- no --> asc
    asc -- yes --> pAsc
    asc -- no --> win
    win -- "ok, or error after a valid prefix" --> pWide
    win -- "error at the first byte" --> pInv
    win -- "truncated at the end" --> pInc
```

A window that fails after a valid prefix is returned as a `Wide` piece, and
the error becomes the *pending* piece for the next call. Each error therefore
costs one extra kernel call. This is the reason the `Decoder` is slow on input
with an error every few bytes (see the performance sections of the
per-architecture pages).

Counting the calls makes the cost concrete. On the `bench/` dirty input (an
error every ~12 bytes, 820 KiB) there are 30,000 errors and **60,000 kernel
entries**, one for the `Wide` prefix and one that resolves the pending
`Invalid`.

Each entry receives a window of 16 KiB but the kernel stops at the first
error, so only the first block of that window does any work. Feeding the
`Decoder` a lossy kernel, or adding a mode that returns all pieces of a window
in one call, would remove those re-entries; both change the kernel contract
and are design decisions rather than fixes to this loop.

## Tests and benchmarks

| Path | What it covers |
|---|---|
| `tests/conformance.rs` | Every supported level's conversion and validation APIs against `core::str::from_utf8`, `utf8_chunks` and the lossy modes, on random and structured inputs, with block-boundary sweeps. |
| `tests/exhaustive.rs` | Every 3-byte combination at several offsets, and sampled 4-byte tails, against `std` for conversion and validation. It runs every supported level, and is the check to run after touching any validator. |
| `bench/` | `utf32-bench` compares clean-input conversion and validation-only throughput for all levels with simdutf (C++), simdutf8 and `std`. `bench/results/` keeps the output per machine. |

VSX is gated behind the `vsx` Cargo feature and needs a nightly toolchain and
a POWER9 CPU; on POWER8 the level is unsupported and scalar runs instead. On
every other target, and on stable builds, the level is absent and the tree
builds unchanged. RVV is gated behind the `rvv` Cargo feature in the same way;
it needs a nightly toolchain and a CPU with the V extension.
