active level (dispatch): Avx512
| GB/s (median of 7)           |     ascii |     latin |       cjk | box/mixed |     emoji |     dirty |
| simdutf C++ (strict)         |      5.65 |      3.28 |      3.53 |      3.29 |      3.28 |         - |
| simdutf8 + chars             |      1.22 |      1.08 |      1.91 |      1.19 |      1.70 |         - |
| std from_utf8 + chars        |      1.23 |      0.61 |      0.95 |      0.74 |      0.82 |         - |
| simdutf C++ validate         |     38.53 |     14.74 |     15.08 |     14.89 |     15.08 |         - |
| simdutf8 validate            |     74.68 |     11.31 |     14.47 |     14.38 |     14.40 |         - |
| std validate                 |     31.64 |      1.31 |      1.75 |      1.43 |      1.38 |         - |
| ours dispatch validate       |     73.53 |     15.45 |     15.77 |     15.65 |     15.60 |         - |
| utf8_chunks + chars (C1)     |      0.64 |      0.40 |      0.73 |      0.42 |      0.63 |      0.57 |
| ours scalar validate         |     13.90 |      1.22 |      0.62 |      1.47 |      1.40 |         - |
| ours scalar slice fn         |      4.04 |      1.31 |      1.13 |      1.15 |      1.12 |         - |
| ours scalar lossy_into (C1)  |      3.96 |      1.24 |      1.13 |      1.16 |      1.13 |      1.24 |
| ours scalar Decoder pieces   |     13.29 |      1.33 |      1.13 |      1.15 |      1.13 |      0.61 |
| ours sse4.1 validate         |     45.61 |      4.09 |      2.53 |      2.47 |      2.44 |         - |
| ours sse4.1 slice fn         |      6.07 |      1.94 |      1.35 |      1.31 |      1.03 |         - |
| ours sse4.1 lossy_into (C1)  |      6.06 |      1.93 |      1.35 |      1.24 |      1.03 |      1.06 |
| ours sse4.1 Decoder pieces   |     30.41 |      1.92 |      1.34 |      1.27 |      1.03 |      0.61 |
| ours avx2 validate           |     45.71 |      5.78 |      5.70 |      5.32 |      4.39 |         - |
| ours avx2 slice fn           |      5.75 |      2.86 |      2.73 |      2.65 |      1.64 |         - |
| ours avx2 lossy_into (C1)    |      5.72 |      2.94 |      2.72 |      2.65 |      1.64 |      1.16 |
| ours avx2 Decoder pieces     |     52.00 |      2.90 |      2.73 |      2.60 |      1.65 |      0.56 |
| ours avx512 validate         |     73.36 |     15.43 |     15.77 |     15.52 |     15.78 |         - |
| ours avx512 slice fn         |      5.85 |      4.98 |      4.83 |      4.08 |      2.88 |         - |
| ours avx512 lossy_into (C1)  |      5.81 |      4.95 |      4.81 |      3.98 |      2.87 |      1.07 |
| ours avx512 Decoder pieces   |     45.79 |      4.95 |      4.71 |      4.07 |      2.88 |      0.58 |
