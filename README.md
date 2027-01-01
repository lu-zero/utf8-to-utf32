# utf8-to-utf32

[![LICENSE](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![Crates.io](https://img.shields.io/crates/v/utf8-to-utf32.svg)](https://crates.io/crates/utf8-to-utf32)
[![docs.rs](https://docs.rs/utf8-to-utf32/badge.svg)](https://docs.rs/utf8-to-utf32)

This crate converts UTF-8 to UTF-32 in pure Rust, validating as it goes. It uses SIMD kernels on supported platforms and has no C or C++ dependencies.

- **Strict conversion.** Errors follow `core::str::from_utf8` exactly (`valid_up_to`, `error_len`, maximal-subpart lengths), and the error also reports how many code points were written.
- **Lossy conversion.** Each maximal invalid subpart becomes one U+FFFD, which gives the same output as `String::from_utf8_lossy`. An optional *C1 mode* passes a lone `0x80..=0x9F` byte through as its raw value, which is what terminal emulators want for C1 controls.
- **Chunk decoder** (`Decoder` / `Piece`). It splits input into ASCII runs, decoded runs, invalid subparts, and a truncated tail that you carry over to the next read.

## Performance

Speedup over scalar, by input type and architecture (each row is one machine;
the ratio is to scalar **on that machine**, so absolute GB/s are not compared
across rows):

![SIMD speedup over scalar by input type and architecture](docs/performance-summary.svg)

Our best SIMD level against the fastest other implementation on the same
machine:

![Our SIMD throughput over the fastest other implementation by input type and architecture](docs/performance-competitors.svg)

POWER9 leads every class against the alternatives. On x86, our best SIMD level
leads every class except emoji, where simdutf C++ is ahead (0.89x); NEON loses
ASCII and CJK to simdutf C++ (the ASCII ordering is not stable across builds),
and RVV matches simdutf's RVV backend on ASCII but loses the 2- to 4-byte
classes. On wasmtime the SIMD128 kernel wins ASCII, CJK and box against scalar
but loses emoji and dirty to it.
Full tables, benchmark method, per-architecture notes and raw results are in
[docs/performance.md](docs/performance.md), including the
[comparison table](docs/performance.md#versus-other-implementations);
[Documentation](#documentation) links the architecture pages.

## Usage

```toml
[dependencies]
utf8-to-utf32 = "0.3"
```

```rust
use core::mem::MaybeUninit;
use utf8_to_utf32::{utf8_to_utf32, utf8_to_utf32_lossy_into, Decoder, Piece};

// Strict: dst must be at least src.len() long.
let src = "│ build ✓ ok".as_bytes();
let mut dst = vec![MaybeUninit::<u32>::uninit(); src.len()];
let n = utf8_to_utf32(src, &mut dst).unwrap();

// Lossy, with raw C1 controls.
let mut out = Vec::new();
utf8_to_utf32_lossy_into(b"a\x9bb\xff", &mut out, true);
assert_eq!(out, [0x61, 0x9b, 0x62, 0xFFFD]);

// Chunk decoder (lending style: Wide borrows the decoder's buffer).
let mut dec = Decoder::new();
let mut pieces = dec.pieces(b"some ascii output...\xe2\x94\x80\xe2\x94");
while let Some(p) = pieces.next_piece() {
    match p {
        Piece::Ascii(bytes) => { /* fast path */ }
        Piece::Wide(cps) => { /* code points */ }
        Piece::Invalid(bytes) => { /* U+FFFD or C1 */ }
        Piece::Incomplete(tail) => { /* keep for the next read */ }
    }
}
```

There are explicit-level variants (`*_with(Level, ..)`) for testing and benchmarking. With `std`, the `UTF32_LEVEL=scalar|sse4.1|avx2|avx512|neon|vsx|rvv|wasm` environment variable sets the default level.

## Features

`std` (default) enables runtime CPU detection and `UTF32_LEVEL`, and implies
`alloc`, which provides the Vec-based APIs. Without `std` the crate is
`no_std` and the level comes from compile-time target features, for example
`-C target-feature=+avx2`.

| Target | SIMD levels | Toolchain |
|---|---|---|
| x86 / x86_64 | scalar, SSE4.1, AVX2, AVX-512 | stable, 1.89+ (AVX-512 intrinsics stabilized in 1.89) |
| aarch64 | scalar, NEON | stable, 1.89+ |
| powerpc64 | scalar | stable, 1.89+ |
| POWER9 | scalar, VSX (`--features vsx`) | nightly for VSX; POWER8 falls back to scalar |
| riscv64 | scalar | stable, 1.89+ |
| riscv64 with V | scalar, RVV (`--features rvv`, VLEN=256) | nightly for RVV |
| other | scalar | stable, 1.89+ |

## Documentation

- [docs/performance.md](docs/performance.md): benchmark method, full tables and the cross-architecture summary.
- [docs/architecture.md](docs/architecture.md): layers, dispatch, the kernel contract, the scalar module and the `Decoder`.
- [docs/architecture/x86.md](docs/architecture/x86.md): the SSE4.1, AVX2 and AVX-512 kernels on x86 and x86_64.
- [docs/architecture/aarch64.md](docs/architecture/aarch64.md): the NEON kernel, including measurements and ideas that were evaluated.
- [docs/architecture/ppc64.md](docs/architecture/ppc64.md): the VSX kernel, its SWAR masks and the measured `Decoder` cost on error-dense input.
- [docs/architecture/riscv.md](docs/architecture/riscv.md): the RVV kernel, its inline-asm design and the block contract.
- [docs/architecture/wasm.md](docs/architecture/wasm.md): the SIMD128 kernel on wasm32, its platform constraints and the wasmtime/V8 measurements.

## Acknowledgements

This crate builds on the work of others:

- **Olaf Bernstein** — his [`rvv-bench` `vector-utf`](https://github.com/camel-cdr/rvv-bench/blob/main/vector-utf/8toN_gather.c) and the accompanying [article](https://camel-cdr.github.io/rvv-bench-results/articles/vector-utf.html) supplied the signed-byte non-continuation mask, the max-classified 1–2/1–3 byte fast paths, and routines translated into the RVV 4-byte decode path. His MIT notice is in [`LICENSE-rvv-bench`](LICENSE-rvv-bench). His RVV conversion work is also upstreamed in simdutf, where it is the vector implementation we benchmark against.
- **[simdutf](https://github.com/simdutf/simdutf)** (C++) — the established UTF-8 conversion library; the strict implementation we compare against in the benchmark tables.
- **[simdutf8](https://github.com/rusticstuff/simdutf8)** (Rust) — fast UTF-8 validation; its `from_utf8` + `chars()` row is the reference for validation-only throughput.
- **`core::str::from_utf8` and `utf8_chunks`** — the oracle for error semantics (`valid_up_to`, `error_len`, maximal subparts) and lossy output.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
