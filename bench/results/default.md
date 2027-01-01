active level (dispatch): Avx512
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
