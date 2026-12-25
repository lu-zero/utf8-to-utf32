//! wasm32 SIMD128 kernel.
//!
//! The input is processed in 64-byte blocks (four `v128` vectors) that always
//! start on a character boundary, mirroring the NEON kernel:
//!
//! 1. An all-ASCII block is widened directly.
//! 2. Otherwise the block is validated with the Keiser–Lemire lookup scheme
//!    (three `swizzle` lookups on the nibbles of adjacent bytes) and one 64-bit
//!    lead-byte mask is built. If a character is cut by the end of the block,
//!    the block is shortened (decided from its last three bytes only) so the
//!    next one starts there.
//! 3. Blocks without 4-byte leads are decoded in the byte domain, 16 positions
//!    at a time (high and low bytes of every candidate 16-bit code point), then
//!    compacted with `swizzle` straight into u32 lanes. Quarters with 4-byte
//!    leads add a third output byte and compact 4 positions at a time.
//! 4. A block that fails validation still has the characters before the first
//!    bad lane decoded with SIMD; the scalar path then resolves exactly one
//!    character (reporting or replacing the error) and SIMD restarts after it.
//!
//! Differences from NEON, all forced by the wasm instruction set: previous-byte
//! vectors are const `shuffle`s of the two adjacent block vectors (no `vext`),
//! the movemask is a single `i8x16.bitmask` (no `vpaddq` chain), block
//! booleans are `any_true` over OR-ed compare masks (no horizontal max),
//! zips are const `shuffle`s,
//! and `vbslq` is `v128.bitselect`. Loads and stores are 1-aligned, so the
//! unaligned decoder loads (`p+1`..`p+3`) are plain `v128_load`/`v128_store`.

#![cfg_attr(not(feature = "alloc"), allow(dead_code))]

use crate::scalar;
use crate::{Mode, Utf32Error};
use core::arch::wasm32::*;

// ---- Keiser–Lemire validation tables (bit encoding shared with NEON) -------

const TOO_SHORT: u8 = 1 << 0;
const TOO_LONG: u8 = 1 << 1;
const OVERLONG_3: u8 = 1 << 2;
const TOO_LARGE: u8 = 1 << 3;
const SURROGATE: u8 = 1 << 4;
const OVERLONG_2: u8 = 1 << 5;
const TOO_LARGE_1000: u8 = 1 << 6;
const OVERLONG_4: u8 = 1 << 6;
const TWO_CONTS: u8 = 1 << 7;
const CARRY: u8 = TOO_SHORT | TOO_LONG | TWO_CONTS;

/// Indexed by the high nibble of the previous byte.
static B1_HIGH: [u8; 16] = [
    TOO_LONG,
    TOO_LONG,
    TOO_LONG,
    TOO_LONG,
    TOO_LONG,
    TOO_LONG,
    TOO_LONG,
    TOO_LONG,
    TWO_CONTS,
    TWO_CONTS,
    TWO_CONTS,
    TWO_CONTS,
    TOO_SHORT | OVERLONG_2,
    TOO_SHORT,
    TOO_SHORT | OVERLONG_3 | SURROGATE,
    TOO_SHORT | TOO_LARGE | TOO_LARGE_1000 | OVERLONG_4,
];

/// Indexed by the low nibble of the previous byte.
static B1_LOW: [u8; 16] = [
    CARRY | OVERLONG_3 | OVERLONG_2 | OVERLONG_4,
    CARRY | OVERLONG_2,
    CARRY,
    CARRY,
    CARRY | TOO_LARGE,
    CARRY | TOO_LARGE | TOO_LARGE_1000,
    CARRY | TOO_LARGE | TOO_LARGE_1000,
    CARRY | TOO_LARGE | TOO_LARGE_1000,
    CARRY | TOO_LARGE | TOO_LARGE_1000,
    CARRY | TOO_LARGE | TOO_LARGE_1000,
    CARRY | TOO_LARGE | TOO_LARGE_1000,
    CARRY | TOO_LARGE | TOO_LARGE_1000,
    CARRY | TOO_LARGE | TOO_LARGE_1000,
    CARRY | TOO_LARGE | TOO_LARGE_1000 | SURROGATE,
    CARRY | TOO_LARGE | TOO_LARGE_1000,
    CARRY | TOO_LARGE | TOO_LARGE_1000,
];

/// Indexed by the high nibble of the current byte.
static B2_HIGH: [u8; 16] = [
    TOO_SHORT,
    TOO_SHORT,
    TOO_SHORT,
    TOO_SHORT,
    TOO_SHORT,
    TOO_SHORT,
    TOO_SHORT,
    TOO_SHORT,
    TOO_LONG | OVERLONG_2 | TWO_CONTS | OVERLONG_3 | TOO_LARGE_1000 | OVERLONG_4,
    TOO_LONG | OVERLONG_2 | TWO_CONTS | OVERLONG_3 | TOO_LARGE,
    TOO_LONG | OVERLONG_2 | TWO_CONTS | SURROGATE | TOO_LARGE,
    TOO_LONG | OVERLONG_2 | TWO_CONTS | SURROGATE | TOO_LARGE,
    TOO_SHORT,
    TOO_SHORT,
    TOO_SHORT,
    TOO_SHORT,
];

// ---- Compaction tables (same precomputed indices as NEON) ------------------

/// For an 8-position group mask `m`: two `swizzle` index vectors that pick the
/// (lo, hi) byte pair of the k-th selected position out of a `zip(lo, hi)`
/// vector, into the low two bytes of u32 lane k % 4 (upper bytes zeroed).
/// `[m][0]` yields selected positions 0..4, `[m][1]` positions 4..8.
const fn tbl_pairs() -> [[[u8; 16]; 2]; 256] {
    let mut t = [[[0xFFu8; 16]; 2]; 256];
    let mut m = 0;
    while m < 256 {
        let mut k = 0;
        let mut pos = 0;
        while pos < 8 {
            if m & (1 << pos) != 0 {
                let (v, lane) = (k / 4, k % 4);
                t[m][v][lane * 4] = (pos * 2) as u8;
                t[m][v][lane * 4 + 1] = (pos * 2 + 1) as u8;
                k += 1;
            }
            pos += 1;
        }
        m += 1;
    }
    t
}
static TBL_PAIRS: [[[u8; 16]; 2]; 256] = tbl_pairs();

/// For a 4-position group mask `m`: `swizzle` indices compacting the selected
/// u32 lanes.
const fn tbl_u32() -> [[u8; 16]; 16] {
    let mut t = [[0xFFu8; 16]; 16];
    let mut m = 0;
    while m < 16 {
        let mut k = 0;
        let mut lane = 0;
        while lane < 4 {
            if m & (1 << lane) != 0 {
                let mut b = 0;
                while b < 4 {
                    t[m][k * 4 + b] = (lane * 4 + b) as u8;
                    b += 1;
                }
                k += 1;
            }
            lane += 1;
        }
        m += 1;
    }
    t
}
static TBL_U32: [[u8; 16]; 16] = tbl_u32();

/// Bytes handled by the scalar path after the first invalid block. Each further
/// invalid block in a row doubles it, up to `ERR_STRETCH << ERR_BACKOFF_MAX`; a
/// valid block resets it. Dense errors therefore converge to scalar speed.
const ERR_STRETCH: usize = 32;
const ERR_BACKOFF_MAX: u32 = 5;

// ---- Helpers ---------------------------------------------------------------

/// Splat a byte constant (the intrinsic takes `i8`; bit pattern is what matters).
#[inline(always)]
fn splat(x: u8) -> v128 {
    i8x16_splat(x as i8)
}

/// Bit j set iff byte j of the compare result `v` (0x00 / 0xFF lanes) is set.
#[inline(always)]
unsafe fn movemask(v: v128) -> u32 {
    i8x16_bitmask(v) as u32
}

/// 64-bit version of [`movemask`] for four compare results.
#[inline(always)]
unsafe fn movemask64(v: [v128; 4]) -> u64 {
    (i8x16_bitmask(v[0]) as u64)
        | ((i8x16_bitmask(v[1]) as u64) << 16)
        | ((i8x16_bitmask(v[2]) as u64) << 32)
        | ((i8x16_bitmask(v[3]) as u64) << 48)
}

/// `vsliq_n_u8::<N>(a, b)` of NEON: `(b << N) | (a & ((1 << N) - 1))` — the
/// first argument supplies the inserted low bits, the second is shifted left.
#[inline(always)]
unsafe fn sli<const N: u32>(a: v128, b: v128) -> v128 {
    v128_or(i8x16_shl(b, N), v128_and(a, splat(((1u32 << N) - 1) as u8)))
}

#[inline(always)]
unsafe fn store_ascii16(dst: *mut u32, v: v128) {
    let lo = i16x8_extend_low_u8x16(v);
    let hi = i16x8_extend_high_u8x16(v);
    v128_store(dst as *mut v128, i32x4_extend_low_u16x8(lo));
    v128_store(dst.add(4) as *mut v128, i32x4_extend_high_u16x8(lo));
    v128_store(dst.add(8) as *mut v128, i32x4_extend_low_u16x8(hi));
    v128_store(dst.add(12) as *mut v128, i32x4_extend_high_u16x8(hi));
}

struct Tables {
    b1h: v128,
    b1l: v128,
    b2h: v128,
}

/// Non-zero lanes mark invalid sequences in `a`, whose preceding 16 bytes are
/// `prev` (zero at a character boundary). Truncated sequences at the end of `a`
/// are not reported. `LONG` enables the check for continuation bytes required by
/// 3/4-byte leads two or three bytes back; it can be off when no byte in the
/// block is >= 0xE0.
#[inline(always)]
unsafe fn validate<const LONG: bool>(prev: v128, a: v128, t: &Tables) -> v128 {
    // Previous-byte vectors as const shuffles of the two adjacent vectors:
    // lane i of p1 is byte i-1 of `a` (lane 0 is the last byte of `prev`).
    let p1 =
        i8x16_shuffle::<15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30>(prev, a);
    let sc = v128_and(
        v128_and(
            i8x16_swizzle(t.b1h, u8x16_shr(p1, 4)),
            i8x16_swizzle(t.b1l, v128_and(p1, splat(0x0F))),
        ),
        i8x16_swizzle(t.b2h, u8x16_shr(a, 4)),
    );
    if !LONG {
        return sc;
    }
    let p2 =
        i8x16_shuffle::<14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29>(prev, a);
    let p3 =
        i8x16_shuffle::<13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28>(prev, a);
    // Bit 7 set where a continuation byte is required by a 3/4-byte lead 2/3 back.
    let must = v128_and(
        v128_or(
            u8x16_sub_sat(p2, splat(0x60)),
            u8x16_sub_sat(p3, splat(0x70)),
        ),
        splat(0x80),
    );
    v128_xor(must, sc)
}

/// Decodes the characters of the window at `p` whose lead bytes are set in
/// `lm` (16 bits), all of which are 1..=3 bytes long. Returns the new output index.
#[inline(always)]
unsafe fn decode_bmp(p: *const u8, a: v128, lm: u32, dst: *mut u32, mut o: usize) -> usize {
    let v1 = v128_load(p.add(1) as *const v128);
    let v2 = v128_load(p.add(2) as *const v128);
    let m2 = u8x16_ge(a, splat(0xC0));
    let m3 = u8x16_ge(a, splat(0xE0));
    // 2-byte: (a & 0x1F) << 6 | (v1 & 0x3F)
    let lo2 = sli::<6>(v1, a);
    let hi2 = v128_and(u8x16_shr(a, 2), splat(0x07));
    // 3-byte: (a & 0x0F) << 12 | (v1 & 0x3F) << 6 | (v2 & 0x3F)
    let lo3 = sli::<6>(v2, v1);
    let hi3 = sli::<4>(u8x16_shr(v128_and(v1, splat(0x3C)), 2), a);
    let lo = v128_bitselect(lo3, v128_bitselect(lo2, a, m2), m3);
    let hi = v128_bitselect(hi3, v128_and(m2, hi2), m3);
    let c0 = i8x16_shuffle::<0, 16, 1, 17, 2, 18, 3, 19, 4, 20, 5, 21, 6, 22, 7, 23>(lo, hi);
    let c1 = i8x16_shuffle::<8, 24, 9, 25, 10, 26, 11, 27, 12, 28, 13, 29, 14, 30, 15, 31>(lo, hi);
    let m0 = (lm & 0xFF) as usize;
    let m1 = (lm >> 8) as usize;
    let d = dst as *mut u8;
    let t = &TBL_PAIRS[m0];
    v128_store(
        d.add(o * 4) as *mut v128,
        i8x16_swizzle(c0, v128_load(t[0].as_ptr() as *const v128)),
    );
    let n0 = (m0 as u32).count_ones() as usize;
    if n0 > 4 {
        v128_store(
            d.add(o * 4 + 16) as *mut v128,
            i8x16_swizzle(c0, v128_load(t[1].as_ptr() as *const v128)),
        );
    }
    o += n0;
    let t = &TBL_PAIRS[m1];
    v128_store(
        d.add(o * 4) as *mut v128,
        i8x16_swizzle(c1, v128_load(t[0].as_ptr() as *const v128)),
    );
    let n1 = (m1 as u32).count_ones() as usize;
    if n1 > 4 {
        v128_store(
            d.add(o * 4 + 16) as *mut v128,
            i8x16_swizzle(c1, v128_load(t[1].as_ptr() as *const v128)),
        );
    }
    o + n1
}

/// Like [`decode_bmp`] but for windows that may contain 4-byte characters:
/// every position gets three output bytes, which are interleaved into u32 lanes
/// and compacted four positions at a time.
#[inline(always)]
unsafe fn decode_wide(p: *const u8, a: v128, lm: u32, dst: *mut u32, o: usize) -> usize {
    let v1 = v128_load(p.add(1) as *const v128);
    let v2 = v128_load(p.add(2) as *const v128);
    let v3 = v128_load(p.add(3) as *const v128);
    let m2 = u8x16_ge(a, splat(0xC0));
    let m3 = u8x16_ge(a, splat(0xE0));
    let m4 = u8x16_ge(a, splat(0xF0));
    let lo2 = sli::<6>(v1, a);
    let hi2 = v128_and(u8x16_shr(a, 2), splat(0x07));
    let lo3 = sli::<6>(v2, v1);
    let hi3 = sli::<4>(u8x16_shr(v128_and(v1, splat(0x3C)), 2), a);
    // 4-byte: (a & 7) << 18 | (v1 & 0x3F) << 12 | (v2 & 0x3F) << 6 | (v3 & 0x3F)
    let lo4 = sli::<6>(v3, v2);
    let mid4 = sli::<4>(u8x16_shr(v128_and(v2, splat(0x3C)), 2), v1);
    let top4 = sli::<2>(
        u8x16_shr(v128_and(v1, splat(0x30)), 4),
        v128_and(a, splat(0x07)),
    );
    let lo = v128_bitselect(lo4, v128_bitselect(lo3, v128_bitselect(lo2, a, m2), m3), m4);
    let mid = v128_bitselect(mid4, v128_bitselect(hi3, v128_and(m2, hi2), m3), m4);
    let top = v128_and(m4, top4);
    wide_compact(lo, mid, top, lm, dst, o)
}

/// Interleave (lo, mid, top) into u32 lanes and compact them by the lead mask
/// `lm`, four positions at a time. Shared tail of [`decode_wide`] and
/// [`decode_wide4`].
#[inline(always)]
unsafe fn wide_compact(
    lo: v128,
    mid: v128,
    top: v128,
    lm: u32,
    dst: *mut u32,
    mut o: usize,
) -> usize {
    let z = i8x16_splat(0);
    let lm_lo = i8x16_shuffle::<0, 16, 1, 17, 2, 18, 3, 19, 4, 20, 5, 21, 6, 22, 7, 23>(lo, mid);
    let lm_hi =
        i8x16_shuffle::<8, 24, 9, 25, 10, 26, 11, 27, 12, 28, 13, 29, 14, 30, 15, 31>(lo, mid);
    let t_lo = i8x16_shuffle::<0, 16, 1, 17, 2, 18, 3, 19, 4, 20, 5, 21, 6, 22, 7, 23>(top, z);
    let t_hi =
        i8x16_shuffle::<8, 24, 9, 25, 10, 26, 11, 27, 12, 28, 13, 29, 14, 30, 15, 31>(top, z);
    let x = [
        i8x16_shuffle::<0, 1, 16, 17, 2, 3, 18, 19, 4, 5, 20, 21, 6, 7, 22, 23>(lm_lo, t_lo),
        i8x16_shuffle::<8, 9, 24, 25, 10, 11, 26, 27, 12, 13, 28, 29, 14, 15, 30, 31>(lm_lo, t_lo),
        i8x16_shuffle::<0, 1, 16, 17, 2, 3, 18, 19, 4, 5, 20, 21, 6, 7, 22, 23>(lm_hi, t_hi),
        i8x16_shuffle::<8, 9, 24, 25, 10, 11, 26, 27, 12, 13, 28, 29, 14, 15, 30, 31>(lm_hi, t_hi),
    ];
    let mut g = 0;
    while g < 4 {
        let gm = ((lm >> (4 * g)) & 0xF) as usize;
        let packed = i8x16_swizzle(x[g], v128_load(TBL_U32[gm].as_ptr() as *const v128));
        v128_store(dst.add(o) as *mut v128, packed);
        o += (gm as u32).count_ones() as usize;
        g += 1;
    }
    o
}

/// Like [`decode_wide`], specialized for quarters whose every lead is a 4-byte
/// lead: the 2/3-byte arithmetic and the class selects are skipped. Lanes that
/// are not leads produce garbage that compaction discards.
#[inline(always)]
unsafe fn decode_wide4(p: *const u8, a: v128, lm: u32, dst: *mut u32, o: usize) -> usize {
    let v1 = v128_load(p.add(1) as *const v128);
    let v2 = v128_load(p.add(2) as *const v128);
    let v3 = v128_load(p.add(3) as *const v128);
    // 4-byte: (a & 7) << 18 | (v1 & 0x3F) << 12 | (v2 & 0x3F) << 6 | (v3 & 0x3F)
    let lo4 = sli::<6>(v3, v2);
    let mid4 = sli::<4>(u8x16_shr(v128_and(v2, splat(0x3C)), 2), v1);
    let top4 = sli::<2>(
        u8x16_shr(v128_and(v1, splat(0x30)), 4),
        v128_and(a, splat(0x07)),
    );
    wide_compact(lo4, mid4, top4, lm, dst, o)
}

/// Decodes the characters of a 64-byte block whose lead bytes are set in `lm`.
/// `has4` is whether any byte of the block is >= 0xF0 (the NEON block max test).
#[inline(always)]
unsafe fn decode_block(
    p: *const u8,
    a: [v128; 4],
    lm: u64,
    has4: bool,
    dst: *mut u32,
    mut o: usize,
) -> usize {
    let mut q = 0;
    while q < 4 {
        let m = ((lm >> (16 * q)) & 0xFFFF) as u32;
        if m == 0 {
            q += 1;
            continue;
        }
        if !has4 {
            // No 4-byte lead in the block, so none in this quarter either:
            // skip the m4 bitmask entirely.
            o = decode_bmp(p.add(16 * q), a[q], m, dst, o);
        } else {
            let m4 = i8x16_bitmask(u8x16_ge(a[q], splat(0xF0))) as u32;
            if m4 == 0 {
                o = decode_bmp(p.add(16 * q), a[q], m, dst, o);
            } else if m & !m4 == 0 {
                // Every lead in the quarter is a 4-byte lead.
                o = decode_wide4(p.add(16 * q), a[q], m, dst, o);
            } else {
                o = decode_wide(p.add(16 * q), a[q], m, dst, o);
            }
        }
        q += 1;
    }
    o
}

#[target_feature(enable = "simd128")]
unsafe fn wasm_impl(src: &[u8], dst: *mut u32, mode: Mode) -> Result<usize, Utf32Error> {
    let len = src.len();
    let p = src.as_ptr();
    let (mut i, mut o) = (0usize, 0usize);
    let tables = Tables {
        b1h: v128_load(B1_HIGH.as_ptr() as *const v128),
        b1l: v128_load(B1_LOW.as_ptr() as *const v128),
        b2h: v128_load(B2_HIGH.as_ptr() as *const v128),
    };
    let mut streak = 0u32;
    let z = i8x16_splat(0);
    let c64 = i8x16_splat(-64);
    let ge_80 = splat(0x80);
    let ge_e0 = splat(0xE0);
    let ge_f0 = splat(0xF0);
    // 64 bytes plus the lookahead of the decoders.
    while i + 80 <= len {
        let pi = p.add(i);
        let a = [
            v128_load(pi as *const v128),
            v128_load(pi.add(16) as *const v128),
            v128_load(pi.add(32) as *const v128),
            v128_load(pi.add(48) as *const v128),
        ];
        // Any byte >= 0x80 iff the OR of the block has the high bit set (0x80
        // is the sign bit), so one compare + any_true replaces four bitmasks.
        let or4 = v128_or(v128_or(a[0], a[1]), v128_or(a[2], a[3]));
        let any80 = v128_any_true(u8x16_ge(or4, ge_80));
        if !any80 {
            store_ascii16(dst.add(o), a[0]);
            store_ascii16(dst.add(o + 16), a[1]);
            store_ascii16(dst.add(o + 32), a[2]);
            store_ascii16(dst.add(o + 48), a[3]);
            i += 64;
            o += 64;
            continue;
        }

        // The OR-trick is invalid above 0x80 (0x80|0x60 == 0xE0): OR the
        // compare masks instead, then one any_true instead of four bitmasks.
        let long = v128_any_true(v128_or(
            v128_or(u8x16_ge(a[0], ge_e0), u8x16_ge(a[1], ge_e0)),
            v128_or(u8x16_ge(a[2], ge_e0), u8x16_ge(a[3], ge_e0)),
        ));
        let e = if !long {
            [
                validate::<false>(z, a[0], &tables),
                validate::<false>(a[0], a[1], &tables),
                validate::<false>(a[1], a[2], &tables),
                validate::<false>(a[2], a[3], &tables),
            ]
        } else {
            [
                validate::<true>(z, a[0], &tables),
                validate::<true>(a[0], a[1], &tables),
                validate::<true>(a[1], a[2], &tables),
                validate::<true>(a[2], a[3], &tables),
            ]
        };
        let bad = v128_any_true(v128_or(v128_or(e[0], e[1]), v128_or(e[2], e[3])));
        let cs = |v: v128| i8x16_lt(v, c64);
        let leads = !movemask64([cs(a[0]), cs(a[1]), cs(a[2]), cs(a[3])]);
        let has4 = v128_any_true(v128_or(
            v128_or(u8x16_ge(a[0], ge_f0), u8x16_ge(a[1], ge_f0)),
            v128_or(u8x16_ge(a[2], ge_f0), u8x16_ge(a[3], ge_f0)),
        ));

        if bad {
            let nz = |v: v128| u8x16_gt(v, z);
            let badm = movemask64([nz(e[0]), nz(e[1]), nz(e[2]), nz(e[3])]);
            let q = badm.trailing_zeros() as usize;
            // Characters starting before the last lead below the first bad lane are valid.
            let below = leads & ((1u64 << q) - 1);
            let cut = if below == 0 {
                0
            } else {
                63 - below.leading_zeros() as usize
            };
            let lm = leads & ((1u64 << cut) - 1);
            o = decode_block(pi, a, lm, has4, dst, o);
            i += cut;
            // Errors tend to cluster: let scalar cover a stretch before SIMD retries.
            let stop = (i + (ERR_STRETCH << streak)).min(len);
            streak = (streak + 1).min(ERR_BACKOFF_MAX);
            (i, o) = scalar::step(scalar::run(src, i, i + 1, dst, o), src, dst, mode)?;
            while i < stop {
                (i, o) = scalar::step(scalar::run(src, i, stop, dst, o), src, dst, mode)?;
            }
            continue;
        }

        streak = 0;
        // Does a character start in the last three bytes and run past the block?
        let adv = if *pi.add(63) >= 0xC0 {
            63
        } else if *pi.add(62) >= 0xE0 {
            62
        } else if *pi.add(61) >= 0xF0 {
            61
        } else {
            64
        };
        let lm = if adv == 64 {
            leads
        } else {
            leads & ((1u64 << adv) - 1)
        };
        o = decode_block(pi, a, lm, has4, dst, o);
        i += adv;
    }
    scalar::finish(src, i, dst, o, mode)
}

pub(crate) unsafe fn convert_wasm(
    src: &[u8],
    dst: *mut u32,
    mode: Mode,
) -> Result<usize, Utf32Error> {
    wasm_impl(src, dst, mode)
}

#[cfg(feature = "alloc")]
#[target_feature(enable = "simd128")]
unsafe fn ascii_len_wasm_impl(src: &[u8]) -> usize {
    let mut i = 0;
    while i + 16 <= src.len() {
        let v = v128_load(src.as_ptr().add(i) as *const v128);
        let m = movemask(u8x16_ge(v, splat(0x80)));
        if m != 0 {
            return i + m.trailing_zeros() as usize;
        }
        i += 16;
    }
    i + scalar::ascii_len(&src[i..])
}
#[cfg(feature = "alloc")]
pub(crate) unsafe fn ascii_len_wasm(src: &[u8]) -> usize {
    ascii_len_wasm_impl(src)
}
