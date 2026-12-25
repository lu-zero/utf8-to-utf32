| GB/s (median of 7)           |     ascii |     latin |       cjk | box/mixed |     emoji |     dirty |
| simdutf8 + chars             |      0.66 |      0.65 |      0.92 |      0.69 |      0.80 |         - |
| std from_utf8 + chars        |      0.63 |      0.40 |      0.43 |      0.39 |      0.44 |         - |
| utf8_chunks + chars (C1)     |      0.34 |      0.36 |      0.45 |      0.38 |      0.45 |      0.39 |
| ours scalar slice fn         |      2.26 |      0.80 |      0.61 |      0.68 |      0.70 |         - |
| ours scalar lossy_into (C1)  |      2.26 |      0.80 |      0.61 |      0.68 |      0.70 |      0.78 |
| ours scalar Decoder pieces   |      8.60 |      0.80 |      0.61 |      0.68 |      0.70 |      0.29 |
| ours wasm slice fn           |      4.54 |      0.84 |      0.82 |      0.80 |      0.57 |         - |
| ours wasm lossy_into (C1)    |      4.54 |      0.84 |      0.82 |      0.79 |      0.57 |      0.62 |
| ours wasm Decoder pieces     |      7.28 |      0.84 |      0.82 |      0.79 |      0.57 |      0.26 |
