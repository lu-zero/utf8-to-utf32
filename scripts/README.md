# Scripts

`performance.py` writes the throughput graphs of the README and of
`docs/architecture/`. It reads the table that `utf32-bench` prints, so a new
measurement only needs the result file to be replaced:

```sh
cargo run --release -p utf32-bench --bin utf32-bench | grep '^|' > bench/results/neon.md
scripts/performance.py bench/results/neon.md docs/performance-aarch64.svg "aarch64, one machine, median of 7."
scripts/performance.py bench/results/default.md docs/performance-x86.svg "Intel Xeon with AVX-512 VBMI2, median of 7."
```

The VSX level needs nightly and the `vsx` feature; run the benchmark on a
powerpc64 machine:

```sh
cargo +nightly run --release -p utf32-bench --features utf8-to-utf32/vsx | grep '^|' > bench/results/ppc64.md
scripts/performance.py bench/results/ppc64.md docs/performance-ppc64.svg "POWER9, one machine, median of 7."
```

`performance_summary.py` builds a cross-architecture graph from the same result
files and prints its markdown table:

```sh
scripts/performance_summary.py > /tmp/opencode/performance-summary.md
```

It compares each SIMD level to scalar on the same machine, so absolute GB/s from
different machines are never compared.

`performance_competitors.py` does the same for our best SIMD level against the
fastest other implementation on the same machine. It writes
`docs/performance-competitors.svg` and prints its markdown table:

```sh
scripts/performance_competitors.py > /tmp/opencode/performance-competitors.md
```

The competitor is the fastest of simdutf C++, simdutf8 + `chars()` and std
`from_utf8` + `chars()`; on dirty input, where the strict rows do not run, it is
`utf8_chunks` + `chars()` (C1).

The RVV level needs nightly, the `rvv` feature and a CPU with the V extension;
run the benchmark on a riscv64 machine. `CXXFLAGS` must enable the V extension
for the bundled simdutf C++, otherwise its RVV backend is not compiled and the
`simdutf C++ (strict)` row measures the generic scalar fallback instead:

```sh
CXXFLAGS="-march=rv64gcv" cargo +nightly run --release -p utf32-bench --features utf8-to-utf32/rvv | grep '^|' > bench/results/riscv.md
```

The wasm level runs the same bench as a WASI 0.2 component under wasmtime
(`wasm32-unknown-unknown` has no clock for `Instant`). The simdutf C++ row is
absent: its C++ dependency cannot cross-compile to wasm, so the bench builds
with `--no-default-features`, which cfg-gates that row out:

```sh
RUSTFLAGS="-C target-feature=+simd128" cargo build --release --target wasm32-wasip2 -p utf32-bench --bin utf32-bench --no-default-features
wasmtime run target/wasm32-wasip2/release/utf32-bench.wasm | grep '^|' > bench/results/wasm.md
scripts/performance.py bench/results/wasm.md docs/performance-wasm.svg "wasm32 SIMD128 under wasmtime 52 on aarch64, median of 7."
```

The caption names the machine. It needs only Python 3. The colours are those
of the winnow-args figures: teal titles, grey axes, green for this crate
(darker for wider vectors), red for simdutf, blue-grey for `std`.
