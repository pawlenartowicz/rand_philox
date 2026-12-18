//! Philox4x32-10 block function — the counter-based primitive, KAT-frozen.
//!
//! Self-contained: pulls in nothing else. The output stream is the
//! reproducibility contract; the known-answer vectors below pin the algorithm
//! (a wrong constant, round count, or key-bump order fails the first line).
//!
//! **Random123** = the counter-based RNG library of Salmon, Moraes, Dror & Shaw
//! (2011), "Parallel Random Numbers: As Easy as 1, 2, 3", Proc. SC'11 — the
//! Philox constants, round count, and known-answer vectors below are taken from
//! it.

/// Round multiplier constants (Random123 PHILOX_M4x32_{0,1}).
const PHILOX_M0: u32 = 0xD251_1F53;
const PHILOX_M1: u32 = 0xCD9E_8D57;
/// Per-round key bumps: golden ratio and √3−1 (Random123 PHILOX_W32_{0,1}).
const PHILOX_W0: u32 = 0x9E37_79B9;
const PHILOX_W1: u32 = 0xBB67_AE85;

#[inline]
fn mulhilo(a: u32, b: u32) -> (u32, u32) {
    let p = (a as u64) * (b as u64);
    ((p >> 32) as u32, p as u32) // (hi, lo)
}

#[inline]
fn round(ctr: [u32; 4], key: [u32; 2]) -> [u32; 4] {
    let (hi0, lo0) = mulhilo(PHILOX_M0, ctr[0]);
    let (hi1, lo1) = mulhilo(PHILOX_M1, ctr[2]);
    [hi1 ^ ctr[1] ^ key[0], lo1, hi0 ^ ctr[3] ^ key[1], lo0]
}

/// 10-round Philox4x32 block function: maps a 128-bit counter `ctr` and 64-bit
/// `key` to four pseudo-random `u32` words. A pure function — same `(ctr, key)`
/// always yields the same words, with no carried state — which is what makes the
/// derived [`Philox`](crate::Philox) stream addressable and reproducible across
/// hosts and thread counts.
///
/// Convention: round 0 uses the original key; rounds 1..9 bump the key first
/// (canonical Random123 order). Validated against the three published Random123
/// known-answer vectors (see the crate's KAT test).
///
/// `ctr`: the 128-bit counter as four `u32` words. `key`: the 64-bit key as two
/// `u32` words. Returns the four output words.
#[inline]
#[must_use]
pub fn philox4x32_10(ctr: [u32; 4], key: [u32; 2]) -> [u32; 4] {
    rounds(ctr, key)
}

/// Body of [`philox4x32_10`], always inlined, so `Philox::refill`'s block
/// function carries the rounds itself and never calls `philox4x32_10`.
#[inline(always)]
pub(crate) fn rounds(ctr: [u32; 4], mut key: [u32; 2]) -> [u32; 4] {
    let mut c = round(ctr, key);
    for _ in 1..10 {
        key[0] = key[0].wrapping_add(PHILOX_W0);
        key[1] = key[1].wrapping_add(PHILOX_W1);
        c = round(c, key);
    }
    c
}

/// Whether the lane loop compiles to SIMD code: NEON, SSE2/AVX2, and `wasm32`
/// with `simd128`.
pub(crate) const SIMD: bool = cfg!(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    all(target_arch = "wasm32", target_feature = "simd128")
));

/// Blocks evaluated together by [`philox4x32_10_lanes`], per target. 16 lanes
/// vectorize on NEON and SSE2/AVX2. Without SIMD (default `wasm32` and any
/// other target), 2 lanes of plain scalar code (wider arrays spill to memory).
/// On `wasm32` with `simd128`, 4 lanes. `fill_u32` ns per word, wasmtime / V8
/// (Node 22), one core at 2.2 GHz: 4 lanes 3.66 / 4.11, 8 lanes 4.35 / 4.84,
/// 2 lanes 5.75 / 4.66; the default `wasm32` build 3.97 / 3.14. Turning the
/// lane loop off in a `simd128` build does not recover the default build's
/// speed: LLVM vectorizes the 2-lane loop itself (7.56 / 5.29).
pub(crate) const LANES: usize = if !SIMD {
    2
} else if cfg!(target_arch = "wasm32") {
    4
} else {
    16
};

/// Whether [`philox4x32_10_lanes`] takes the low product half from a native
/// 32-bit multiply (`true`) or from the widening 64-bit product it computes
/// anyway (`false`), for the build's own target features. The 32-bit multiply
/// is faster where the vector unit has a cheap one: NEON, `simd128`, AVX2.
/// x86_64 below AVX2 has none (SSE2) or a slow one (SSE4.1 `pmulld`), and there
/// the widening product is faster. Bulk fill, ns per word on one x86_64 core at
/// 2.2 GHz, 32-bit multiply vs widening product: SSE2 2.31 vs 1.54, SSE4.1
/// 1.69 vs 1.60, AVX2 1.08 vs 1.52; `wasm32` `simd128` at 4 lanes, wasmtime /
/// V8: 3.66 / 4.11 vs 5.66 / 5.29. Scalar code: widening product.
pub(crate) const LOW_MUL32: bool =
    SIMD && (cfg!(not(target_arch = "x86_64")) || cfg!(target_feature = "avx2"));

/// [`philox4x32_10`] on `LANES` independent blocks at once, struct-of-arrays:
/// `c[w][l]` is counter word `w` of lane `l` on entry and output word `w` on
/// exit. Lane `l` computes exactly `philox4x32_10` of its own counter, so the
/// result is bit-identical to `LANES` scalar calls. `MUL32` picks how the low
/// product half is formed (see [`LOW_MUL32`]); both forms give the same bits.
#[inline(always)]
pub(crate) fn philox4x32_10_lanes<const MUL32: bool>(c: &mut [[u32; LANES]; 4], mut key: [u32; 2]) {
    let [mut x0, mut x1, mut x2, mut x3] = *c;
    for r in 0..10 {
        if r > 0 {
            key[0] = key[0].wrapping_add(PHILOX_W0);
            key[1] = key[1].wrapping_add(PHILOX_W1);
        }
        let mut n = [[0u32; LANES]; 4];
        for l in 0..LANES {
            let p0 = u64::from(x0[l]) * u64::from(PHILOX_M0);
            let p1 = u64::from(x2[l]) * u64::from(PHILOX_M1);
            n[0][l] = (p1 >> 32) as u32 ^ x1[l] ^ key[0];
            n[2][l] = (p0 >> 32) as u32 ^ x3[l] ^ key[1];
            if MUL32 {
                n[1][l] = x2[l].wrapping_mul(PHILOX_M1);
                n[3][l] = x0[l].wrapping_mul(PHILOX_M0);
            } else {
                n[1][l] = p1 as u32;
                n[3][l] = p0 as u32;
            }
        }
        [x0, x1, x2, x3] = n;
    }
    *c = [x0, x1, x2, x3];
}

#[cfg(test)]
mod tests {
    use super::*;

    // Random123 v1.x published known-answer vectors for philox4x32_10. A wrong
    // round/bump order or constant fails the first line. These are the algorithm
    // freeze: they must never move.
    #[test]
    fn philox_known_answer_vectors() {
        assert_eq!(
            philox4x32_10([0, 0, 0, 0], [0, 0]),
            [0x6627_e8d5, 0xe169_c58d, 0xbc57_ac4c, 0x9b00_dbd8]
        );
        assert_eq!(
            philox4x32_10([0xffff_ffff; 4], [0xffff_ffff, 0xffff_ffff]),
            [0x408f_276d, 0x41c8_3b0e, 0xa20b_c7c6, 0x6d54_51fd]
        );
        assert_eq!(
            philox4x32_10(
                [0x243f_6a88, 0x85a3_08d3, 0x1319_8a2e, 0x0370_7344],
                [0xa409_3822, 0x299f_31d0]
            ),
            [0xd16c_fe09, 0x94fd_cceb, 0x5001_e420, 0x2412_6ea1]
        );
    }
}
