# x86 validation measurements

Intel(R) Xeon(R) Processor @ 2.90 GHz (AVX-512 VBMI2), virtualised two-vCPU
environment, load average about 0.8 during both runs; `taskset -c 0`, default
features, Rust 1.89.0, `utf32-bench`, median of 7.

Run 1 is the AVX-512 validator with the same `tzcnt`-based leading-ASCII skip
as the SSE4.1 and AVX2 validators. Run 2 replaces it with an explicit
`hi == 0` branch for all-ASCII windows. The host is shared, so compare rows
within a run; the ASCII gain repeats across runs and the 1–3% mixed-class
cost of the branch was confirmed by interleaved A/B runs of the two binaries.

## Run 1: mirror of the SSE4.1/AVX2 validator

active level (dispatch): Avx512
| GB/s (median of 7)           |     ascii |     latin |       cjk | box/mixed |     emoji |     dirty |
| simdutf C++ (strict)         |      3.38 |      3.28 |      3.56 |      3.28 |      3.29 |         - |
| simdutf8 + chars             |      1.21 |      1.07 |      1.92 |      1.16 |      1.70 |         - |
| std from_utf8 + chars        |      1.22 |      0.74 |      0.80 |      0.75 |      0.97 |         - |
| simdutf C++ validate         |     38.33 |     14.95 |     15.00 |     14.83 |     15.12 |         - |
| simdutf8 validate            |     83.03 |     13.47 |     13.48 |     13.39 |     13.52 |         - |
| std validate                 |     27.63 |      1.66 |      1.30 |      1.37 |      1.93 |         - |
| ours dispatch validate       |      9.03 |      6.27 |      5.82 |      4.97 |      4.10 |         - |
| utf8_chunks + chars (C1)     |      0.37 |      0.41 |      0.69 |      0.40 |      0.50 |      0.54 |
| ours scalar validate         |     13.87 |      1.22 |      0.61 |      1.47 |      1.41 |         - |
| ours scalar slice fn         |      3.69 |      1.28 |      1.14 |      1.14 |      1.17 |         - |
| ours scalar lossy_into (C1)  |      3.69 |      1.27 |      1.15 |      1.12 |      1.18 |      1.15 |
| ours scalar Decoder pieces   |     13.27 |      1.29 |      1.14 |      1.15 |      1.18 |      0.60 |
| ours sse4.1 validate         |     11.61 |      3.78 |      2.62 |      2.34 |      2.41 |         - |
| ours sse4.1 slice fn         |      6.18 |      1.77 |      1.38 |      1.33 |      1.04 |         - |
| ours sse4.1 lossy_into (C1)  |      6.17 |      1.77 |      1.39 |      1.33 |      1.04 |      1.23 |
| ours sse4.1 Decoder pieces   |     31.01 |      1.75 |      1.38 |      1.33 |      1.04 |      0.60 |
| ours avx2 validate           |      9.06 |      5.63 |      4.96 |      4.70 |      4.09 |         - |
| ours avx2 slice fn           |      5.90 |      2.77 |      2.25 |      2.24 |      1.40 |         - |
| ours avx2 lossy_into (C1)    |      5.93 |      2.80 |      2.24 |      2.12 |      1.45 |      1.16 |
| ours avx2 Decoder pieces     |     53.29 |      2.74 |      2.22 |      2.21 |      1.47 |      0.61 |
| ours avx512 validate         |      9.32 |      5.60 |      4.99 |      5.32 |      4.10 |         - |
| ours avx512 slice fn         |      5.95 |      3.40 |      3.64 |      4.31 |      2.95 |         - |
| ours avx512 lossy_into (C1)  |      5.93 |      3.91 |      2.76 |      4.19 |      2.95 |      1.03 |
| ours avx512 Decoder pieces   |     47.43 |      5.14 |      4.76 |      4.24 |      2.94 |      0.57 |

## Run 2: explicit all-ASCII branch

active level (dispatch): Avx512
| GB/s (median of 7)           |     ascii |     latin |       cjk | box/mixed |     emoji |     dirty |
| simdutf C++ (strict)         |      5.97 |      3.29 |      3.55 |      3.29 |      3.28 |         - |
| simdutf8 + chars             |      1.22 |      1.08 |      1.93 |      1.16 |      1.69 |         - |
| std from_utf8 + chars        |      1.23 |      0.77 |      0.80 |      0.74 |      0.96 |         - |
| simdutf C++ validate         |     38.41 |     14.88 |     14.95 |     14.83 |     14.99 |         - |
| simdutf8 validate            |     78.95 |     13.23 |     13.46 |     13.46 |     13.48 |         - |
| std validate                 |     27.84 |      1.64 |      1.30 |      1.30 |      1.90 |         - |
| ours dispatch validate       |     46.58 |      6.13 |      5.73 |      5.26 |      4.06 |         - |
| utf8_chunks + chars (C1)     |      0.37 |      0.41 |      0.69 |      0.41 |      0.50 |      0.54 |
| ours scalar validate         |     13.94 |      1.23 |      0.61 |      1.47 |      1.41 |         - |
| ours scalar slice fn         |      3.70 |      1.22 |      1.12 |      1.14 |      1.19 |         - |
| ours scalar lossy_into (C1)  |      3.70 |      1.27 |      1.14 |      1.15 |      1.19 |      1.14 |
| ours scalar Decoder pieces   |     13.31 |      1.30 |      1.14 |      1.15 |      1.18 |      0.59 |
| ours sse4.1 validate         |     11.54 |      3.79 |      2.62 |      2.34 |      2.40 |         - |
| ours sse4.1 slice fn         |      6.36 |      1.76 |      1.39 |      1.33 |      1.04 |         - |
| ours sse4.1 lossy_into (C1)  |      6.38 |      1.77 |      1.39 |      1.33 |      1.04 |      1.21 |
| ours sse4.1 Decoder pieces   |     27.79 |      1.77 |      1.39 |      1.31 |      1.04 |      0.59 |
| ours avx2 validate           |      9.29 |      5.62 |      4.96 |      4.69 |      4.09 |         - |
| ours avx2 slice fn           |      6.05 |      2.79 |      2.25 |      2.22 |      1.46 |         - |
| ours avx2 lossy_into (C1)    |      6.06 |      2.79 |      2.25 |      2.25 |      1.46 |      1.15 |
| ours avx2 Decoder pieces     |     55.45 |      2.77 |      2.24 |      2.23 |      1.44 |      0.58 |
| ours avx512 validate         |     46.58 |      6.14 |      5.73 |      5.25 |      4.05 |         - |
| ours avx512 slice fn         |      6.11 |      4.84 |      4.85 |      4.31 |      2.94 |         - |
| ours avx512 lossy_into (C1)  |      6.07 |      5.07 |      4.84 |      4.25 |      2.94 |      1.00 |
| ours avx512 Decoder pieces   |     46.57 |      5.13 |      4.75 |      3.93 |      2.94 |      0.57 |
