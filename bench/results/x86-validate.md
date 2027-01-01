# x86 validation measurements

Intel(R) Xeon(R) Processor @ 2.90 GHz (AVX-512 VBMI2), virtualised two-vCPU
environment, load average about 0.8 during both runs; `taskset -c 0`, default
features, Rust 1.89.0, `utf32-bench`, median of 7.

Run 1 is the AVX-512 validator with the same `tzcnt`-based leading-ASCII skip
as the SSE4.1 and AVX2 validators. Run 2 replaces it with an explicit
`hi == 0` branch for all-ASCII windows. Run 3 replaces the bitmask validator
with the AVX-512 VBMI Keiser–Lemire lookup validator and an eight-block ASCII
probe with prefetch; it was repeated once because the shared host made some
competitor rows noisy. Run 4 adds a skip over the leading ASCII blocks of a
failed probe, and Run 5 replaces the probe and prefetch with a minimal
64-byte AVX2 ASCII loop. The host is shared, so compare rows within a run;
the ASCII gain repeats across runs and the 1–3% mixed-class cost of the
branch was confirmed by interleaved A/B runs of the two binaries.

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

## Run 3: AVX-512 lookup validator

Run 3 replaces `avx512_validate_impl` with the Keiser–Lemire VBMI lookup
validator. The multi-byte rows moved from 6.14/5.73/5.25/4.05 to
15.55/15.57/15.43/15.72 GB/s (Latin/CJK/box/emoji); pure ASCII moved from
46.58 to 72.86 GB/s with the eight-block probe and prefetch.

active level (dispatch): Avx512
ascii: 1147 KB
latin: 1054 KB
cjk: 1015 KB
box/mixed: 1142 KB
emoji: 673 KB
dirty: 820 KB
| GB/s (median of 7)           |     ascii |     latin |       cjk | box/mixed |     emoji |     dirty |
| simdutf C++ (strict)         |      5.95 |      3.28 |      3.56 |      3.29 |      3.30 |         - |
| simdutf8 + chars             |      1.20 |      1.07 |      1.93 |      1.15 |      1.70 |         - |
| std from_utf8 + chars        |      1.22 |      0.77 |      0.80 |      0.72 |      0.93 |         - |
| simdutf C++ validate         |     38.28 |     14.95 |     14.95 |     14.75 |     11.80 |         - |
| simdutf8 validate            |     80.81 |      8.74 |     13.48 |     13.38 |      8.17 |         - |
| std validate                 |     27.63 |      1.49 |      1.30 |      1.35 |      1.92 |         - |
| ours dispatch validate       |     74.09 |     15.52 |     15.57 |     15.44 |     15.71 |         - |
| utf8_chunks + chars (C1)     |      0.37 |      0.41 |      0.69 |      0.40 |      0.50 |      0.54 |
| ours scalar validate         |     13.84 |      1.22 |      0.62 |      1.47 |      1.41 |         - |
| ours scalar slice fn         |      3.66 |      1.22 |      1.14 |      1.13 |      1.19 |         - |
| ours scalar lossy_into (C1)  |      3.64 |      1.27 |      1.15 |      1.15 |      1.18 |      1.15 |
| ours scalar Decoder pieces   |     18.89 |      1.30 |      1.15 |      1.15 |      1.17 |      0.63 |
| ours sse4.1 validate         |     11.56 |      3.71 |      2.62 |      2.32 |      2.41 |         - |
| ours sse4.1 slice fn         |      6.09 |      1.75 |      1.39 |      1.31 |      1.05 |         - |
| ours sse4.1 lossy_into (C1)  |      6.12 |      1.73 |      1.39 |      1.31 |      1.05 |      1.21 |
| ours sse4.1 Decoder pieces   |     30.73 |      1.74 |      1.38 |      1.31 |      1.05 |      0.63 |
| ours avx2 validate           |      9.39 |      5.60 |      4.94 |      4.69 |      4.10 |         - |
| ours avx2 slice fn           |      5.80 |      2.75 |      2.31 |      2.25 |      1.47 |         - |
| ours avx2 lossy_into (C1)    |      5.83 |      2.71 |      2.31 |      2.26 |      1.47 |      1.15 |
| ours avx2 Decoder pieces     |     54.26 |      2.77 |      2.31 |      2.24 |      1.47 |      0.63 |
| ours avx512 validate         |     72.86 |     15.55 |     15.57 |     15.43 |     15.72 |         - |
| ours avx512 slice fn         |      5.88 |      5.09 |      4.84 |      3.59 |      2.95 |         - |
| ours avx512 lossy_into (C1)  |      5.87 |      5.11 |      4.86 |      3.74 |      2.95 |      1.00 |
| ours avx512 Decoder pieces   |     47.00 |      5.17 |      4.74 |      4.05 |      2.96 |      0.60 |

## Run 3 repeat

Same binary, same pinned core, immediately repeated. AVX-512 validate stayed
at 15.41–15.73 GB/s on the multi-byte classes and read 66.06 GB/s on ASCII
(the scalar ASCII row read 8.09 here instead of 13.84); the competitor rows
are cleaner than in the first run.

active level (dispatch): Avx512
ascii: 1147 KB
latin: 1054 KB
cjk: 1015 KB
box/mixed: 1142 KB
emoji: 673 KB
dirty: 820 KB
| GB/s (median of 7)           |     ascii |     latin |       cjk | box/mixed |     emoji |     dirty |
| simdutf C++ (strict)         |      5.25 |      3.29 |      3.52 |      3.29 |      3.29 |         - |
| simdutf8 + chars             |      1.22 |      1.07 |      1.35 |      1.17 |      1.70 |         - |
| std from_utf8 + chars        |      1.21 |      0.77 |      0.66 |      0.72 |      0.96 |         - |
| simdutf C++ validate         |     37.79 |     14.76 |     14.93 |     14.86 |     15.08 |         - |
| simdutf8 validate            |     70.75 |     13.36 |     13.45 |     13.43 |     13.56 |         - |
| std validate                 |     27.45 |      1.64 |      1.30 |      1.26 |      1.90 |         - |
| ours dispatch validate       |     65.83 |     15.41 |     15.59 |     15.49 |     15.73 |         - |
| utf8_chunks + chars (C1)     |      0.37 |      0.41 |      0.62 |      0.38 |      0.50 |      0.54 |
| ours scalar validate         |      8.09 |      1.23 |      0.59 |      1.36 |      1.41 |         - |
| ours scalar slice fn         |      3.40 |      1.27 |      0.77 |      1.07 |      1.18 |         - |
| ours scalar lossy_into (C1)  |      3.64 |      1.27 |      1.13 |      1.09 |      1.18 |      1.15 |
| ours scalar Decoder pieces   |     16.77 |      1.30 |      1.14 |      1.12 |      1.19 |      0.64 |
| ours sse4.1 validate         |     11.53 |      3.74 |      2.62 |      2.35 |      2.41 |         - |
| ours sse4.1 slice fn         |      5.62 |      1.77 |      1.39 |      1.34 |      1.04 |         - |
| ours sse4.1 lossy_into (C1)  |      5.65 |      1.76 |      1.39 |      1.34 |      1.04 |      1.22 |
| ours sse4.1 Decoder pieces   |     30.26 |      1.76 |      1.39 |      1.33 |      1.05 |      0.64 |
| ours avx2 validate           |      9.54 |      5.62 |      4.96 |      3.72 |      4.09 |         - |
| ours avx2 slice fn           |      5.51 |      2.81 |      2.32 |      2.20 |      1.45 |         - |
| ours avx2 lossy_into (C1)    |      5.51 |      2.80 |      2.31 |      2.26 |      1.44 |      1.17 |
| ours avx2 Decoder pieces     |     51.43 |      2.80 |      2.31 |      2.25 |      1.34 |      0.64 |
| ours avx512 validate         |     66.06 |     15.41 |     15.64 |     15.34 |     15.73 |         - |
| ours avx512 slice fn         |      5.55 |      5.09 |      4.86 |      4.29 |      2.95 |         - |
| ours avx512 lossy_into (C1)  |      5.51 |      5.07 |      4.86 |      4.05 |      2.94 |      0.97 |
| ours avx512 Decoder pieces   |     44.85 |      5.14 |      4.75 |      4.28 |      2.95 |      0.60 |


## Run 4: lookup validator with sparse-prefix skip

A failed eight-block probe now advances over its leading all-ASCII blocks
before handing the first non-ASCII block to the main loop, so sparse
non-ASCII text does not re-probe the same chunk per ASCII block. The
benchmark classes read within the spread of Run 3: AVX-512 validate was
15.60/15.70/15.48/15.79 GB/s on multi-byte and 75.65 GB/s on ASCII.

active level (dispatch): Avx512
ascii: 1147 KB
latin: 1054 KB
cjk: 1015 KB
box/mixed: 1142 KB
emoji: 673 KB
dirty: 820 KB
| GB/s (median of 7)           |     ascii |     latin |       cjk | box/mixed |     emoji |     dirty |
|---|---|---|---|---|---|---|
| simdutf C++ (strict)         |      5.37 |      3.28 |      3.56 |      3.28 |      3.29 |         - |
| simdutf8 + chars             |      0.94 |      1.08 |      1.93 |      1.16 |      1.70 |         - |
| std from_utf8 + chars        |      1.23 |      0.78 |      0.80 |      0.74 |      0.96 |         - |
| simdutf C++ validate         |     38.34 |     14.94 |     15.01 |     14.83 |     15.08 |         - |
| simdutf8 validate            |     82.20 |     13.47 |     13.50 |     13.40 |     13.52 |         - |
| std validate                 |     27.79 |      1.66 |      1.30 |      1.34 |      1.94 |         - |
| ours dispatch validate       |     75.52 |     15.59 |     15.68 |     15.56 |     15.78 |         - |
| utf8_chunks + chars (C1)     |      0.38 |      0.41 |      0.69 |      0.40 |      0.50 |      0.46 |
| ours scalar validate         |     13.94 |      1.22 |      0.63 |      1.47 |      1.41 |         - |
| ours scalar slice fn         |      3.71 |      1.25 |      1.14 |      1.16 |      1.19 |         - |
| ours scalar lossy_into (C1)  |      3.71 |      1.25 |      1.14 |      1.16 |      1.19 |      1.14 |
| ours scalar Decoder pieces   |     13.32 |      1.27 |      1.14 |      1.15 |      1.14 |      0.59 |
| ours sse4.1 validate         |     11.45 |      3.75 |      2.61 |      2.35 |      2.41 |         - |
| ours sse4.1 slice fn         |      6.16 |      1.77 |      1.38 |      1.34 |      1.05 |         - |
| ours sse4.1 lossy_into (C1)  |      6.16 |      1.77 |      1.39 |      1.33 |      1.05 |      1.20 |
| ours sse4.1 Decoder pieces   |     27.86 |      1.76 |      1.38 |      1.33 |      1.05 |      0.59 |
| ours avx2 validate           |      9.27 |      5.63 |      4.96 |      4.69 |      4.09 |         - |
| ours avx2 slice fn           |      5.88 |      2.80 |      2.31 |      2.26 |      1.45 |         - |
| ours avx2 lossy_into (C1)    |      5.91 |      2.80 |      2.30 |      2.25 |      1.45 |      1.14 |
| ours avx2 Decoder pieces     |     56.44 |      2.79 |      2.06 |      2.26 |      1.47 |      0.58 |
| ours avx512 validate         |     75.65 |     15.60 |     15.70 |     15.48 |     15.79 |         - |
| ours avx512 slice fn         |      5.93 |      5.11 |      4.84 |      3.81 |      2.66 |         - |
| ours avx512 lossy_into (C1)  |      5.91 |      5.13 |      4.68 |      4.01 |      2.94 |      1.02 |
| ours avx512 Decoder pieces   |     47.15 |      5.17 |      4.62 |      4.23 |      2.95 |      0.57 |

## Run 5: minimal 64-byte AVX2 ASCII loop

Replaces the eight-block zmm probe and prefetch with a 64-byte loop using
two 32-byte AVX2 loads, `vpor` and `vpmovmskb`, while keeping the lookup
path unchanged. AVX-512 validate read 72.60 GB/s on ASCII (simdutf8 read
73.45 GB/s, Run 4 read 75.65 GB/s) and 15.69/15.72/15.62/15.70 GB/s on
multi-byte.

active level (dispatch): Avx512
ascii: 1147 KB
latin: 1054 KB
cjk: 1015 KB
box/mixed: 1142 KB
emoji: 673 KB
dirty: 820 KB
| GB/s (median of 7)           |     ascii |     latin |       cjk | box/mixed |     emoji |     dirty |
| simdutf C++ (strict)         |      5.39 |      3.29 |      3.55 |      3.29 |      3.28 |         - |
| simdutf8 + chars             |      1.23 |      1.06 |      1.93 |      1.16 |      1.71 |         - |
| std from_utf8 + chars        |      1.23 |      0.76 |      0.80 |      0.72 |      0.97 |         - |
| simdutf C++ validate         |     37.89 |     14.93 |     14.99 |     14.90 |     15.11 |         - |
| simdutf8 validate            |     73.45 |     13.46 |     13.52 |     13.45 |     13.55 |         - |
| std validate                 |     27.45 |      1.66 |      1.29 |      1.31 |      1.94 |         - |
| ours dispatch validate       |     72.63 |     15.64 |     15.68 |     15.61 |     15.79 |         - |
| utf8_chunks + chars (C1)     |      0.38 |      0.41 |      0.69 |      0.40 |      0.50 |      0.54 |
| ours scalar validate         |     13.92 |      1.22 |      0.62 |      1.47 |      1.36 |         - |
| ours scalar slice fn         |      3.69 |      1.28 |      1.14 |      1.16 |      1.17 |         - |
| ours scalar lossy_into (C1)  |      3.69 |      1.25 |      1.14 |      1.14 |      1.18 |      1.15 |
| ours scalar Decoder pieces   |     13.29 |      1.29 |      1.14 |      1.14 |      1.16 |      0.61 |
| ours sse4.1 validate         |     11.56 |      3.74 |      2.62 |      2.33 |      2.39 |         - |
| ours sse4.1 slice fn         |      5.75 |      1.75 |      1.39 |      1.33 |      1.03 |         - |
| ours sse4.1 lossy_into (C1)  |      5.72 |      1.77 |      1.38 |      1.33 |      1.04 |      1.22 |
| ours sse4.1 Decoder pieces   |     30.48 |      1.75 |      1.37 |      1.32 |      1.04 |      0.60 |
| ours avx2 validate           |      9.33 |      5.63 |      4.93 |      4.69 |      4.09 |         - |
| ours avx2 slice fn           |      5.49 |      2.80 |      2.04 |      2.24 |      1.42 |         - |
| ours avx2 lossy_into (C1)    |      5.52 |      2.78 |      2.29 |      2.25 |      1.41 |      1.15 |
| ours avx2 Decoder pieces     |     50.96 |      2.76 |      2.30 |      2.26 |      1.46 |      0.60 |
| ours avx512 validate         |     72.60 |     15.69 |     15.72 |     15.62 |     15.70 |         - |
| ours avx512 slice fn         |      5.58 |      5.15 |      4.86 |      4.33 |      2.95 |         - |
| ours avx512 lossy_into (C1)  |      5.50 |      3.52 |      4.87 |      4.33 |      2.95 |      1.01 |
| ours avx512 Decoder pieces   |     45.50 |      4.90 |      4.75 |      4.28 |      2.96 |      0.58 |

## Follow-up: SSE4.1/AVX2 all-ASCII backport (Mistral Vibe, after Run 5)

Every `ours sse4.1 validate` and `ours avx2 validate` row above predates this
change. After Run 5, Mistral Vibe backported the Run 2 `hi == 0`
constant-increment branch to `sse41_validate_impl` and `avx2_validate_impl`
on a Gentoo aarch64 host; the `tzcnt` path is kept for mixed windows.
Correctness was re-verified there under `qemu-x86_64 -cpu max` (QEMU 11.1.4,
levels Scalar/Sse41/Avx2): conformance 7/7, exhaustive 2/2. Disassembly
confirms the all-ASCII path no longer executes `tzcnt`. Run 6 is the
real-hardware re-measurement of the ascii rows; the 11.56 / 9.33 GB/s figures
above describe the pre-fix loops.

## Run 6: re-measurement after the SSE4.1/AVX2 all-ASCII backport

Both validators now use the `hi == 0` constant-increment branch. On the same
two-vCPU Intel Xeon as Run 5, pinned to core 0, SSE4.1 validate read 37.87 GB/s
on ASCII (was 11.56) and AVX2 validate read 68.14 GB/s (was 9.33); scalar read
13.93 GB/s. Multi-byte rows stayed in the Run 5 range. AVX-512 validate read
93.72 GB/s on ASCII and 15.62–15.79 GB/s on multi-byte; in the same run
simdutf8 validate read 95.74 GB/s on ASCII and 13.47–13.56 GB/s on multi-byte,
and simdutf C++ validate read 38.63 GB/s on ASCII and 14.94–15.09 GB/s on
multi-byte. A first full run of this branch reported an outlier 11.69 GB/s for
AVX-512 validate on emoji and was repeated; across the two runs the pure-ASCII
rows moved together (AVX-512 validate 76.95–93.72 GB/s, simdutf8
78.42–95.74 GB/s), so the roughly 2% gap is stable while absolute ASCII
throughput is sensitive to the shared host.

active level (dispatch): Avx512
ascii: 1147 KB
latin: 1054 KB
cjk: 1015 KB
box/mixed: 1142 KB
emoji: 673 KB
dirty: 820 KB
| GB/s (median of 7)           |     ascii |     latin |       cjk | box/mixed |     emoji |     dirty |
| simdutf C++ (strict)         |      5.22 |      3.29 |      3.55 |      3.28 |      3.30 |         - |
| simdutf8 + chars             |      0.92 |      1.07 |      1.93 |      1.15 |      1.71 |         - |
| std from_utf8 + chars        |      1.22 |      0.78 |      0.80 |      0.74 |      0.94 |         - |
| simdutf C++ validate         |     38.63 |     14.94 |     14.96 |     14.97 |     15.09 |         - |
| simdutf8 validate            |     95.74 |     13.48 |     13.48 |     13.47 |     13.56 |         - |
| std validate                 |     27.88 |      1.66 |      1.30 |      1.29 |      1.84 |         - |
| ours dispatch validate       |     93.84 |     15.65 |     15.66 |     15.61 |     15.78 |         - |
| utf8_chunks + chars (C1)     |      0.37 |      0.41 |      0.69 |      0.40 |      0.50 |      0.54 |
| ours scalar validate         |     13.93 |      1.23 |      0.62 |      1.47 |      1.41 |         - |
| ours scalar slice fn         |      3.69 |      1.28 |      1.14 |      1.16 |      1.18 |         - |
| ours scalar lossy_into (C1)  |      3.68 |      1.26 |      1.14 |      1.15 |      1.18 |      1.14 |
| ours scalar Decoder pieces   |     13.93 |      1.29 |      1.14 |      1.16 |      1.18 |      0.63 |
| ours sse4.1 validate         |     37.87 |      3.88 |      2.61 |      2.34 |      2.40 |         - |
| ours sse4.1 slice fn         |      6.08 |      1.77 |      1.39 |      1.34 |      1.05 |         - |
| ours sse4.1 lossy_into (C1)  |      6.08 |      1.77 |      1.39 |      1.34 |      1.05 |      1.22 |
| ours sse4.1 Decoder pieces   |     31.33 |      1.76 |      1.39 |      1.33 |      1.04 |      0.59 |
| ours avx2 validate           |     68.14 |      5.58 |      4.83 |      4.60 |      4.01 |         - |
| ours avx2 slice fn           |      5.80 |      2.81 |      2.32 |      2.27 |      1.45 |         - |
| ours avx2 lossy_into (C1)    |      5.83 |      2.81 |      2.32 |      2.27 |      1.45 |      1.16 |
| ours avx2 Decoder pieces     |     58.49 |      2.74 |      2.28 |      2.24 |      1.47 |      0.63 |
| ours avx512 validate         |     93.72 |     15.66 |     15.63 |     15.62 |     15.79 |         - |
| ours avx512 slice fn         |      5.82 |      5.15 |      4.84 |      4.32 |      2.95 |         - |
| ours avx512 lossy_into (C1)  |      3.83 |      5.15 |      4.80 |      4.30 |      2.95 |      1.01 |
| ours avx512 Decoder pieces   |     49.87 |      5.17 |      4.37 |      4.29 |      2.96 |      0.59 |
