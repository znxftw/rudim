pub mod accumulator;
pub mod features;
pub mod loader;

use crate::board::state::BoardState;
use crate::common::side::Side;

use self::loader::Network;

pub const ACC_SIZE: usize = 256;
pub const INPUT_SIZE: usize = 768;

pub const SCALE: i32 = 400;

pub fn evaluate(board: &mut BoardState) -> i16 {
    let network = Network::get_embedded();
    evaluate_internal(board, network)
}

pub fn evaluate_internal(board: &mut BoardState, network: &Network) -> i16 {
    board.update_accumulators(network);

    let side_to_move = board.side_to_move;
    let (acc_active, acc_passive) = if side_to_move == Side::White {
        (
            &board.history.accumulators[board.history.index].white,
            &board.history.accumulators[board.history.index].black,
        )
    } else {
        (
            &board.history.accumulators[board.history.index].black,
            &board.history.accumulators[board.history.index].white,
        )
    };

    let output_weights = &network.output_weights;
    let mut output = screlu_dot(&acc_active.state, &acc_passive.state, output_weights);

    // QA=255, QB=64, SCALE=400
    output /= 255;
    output += i32::from(network.output_bias);
    output *= SCALE;
    output /= 255 * 64;

    output.clamp(-29000, 29000) as i16
}

/// Computes the SCReLU dot product for both perspectives.
///
/// Precondition: for the AVX2 `i16` fast path, all `weights` must lie in
/// `[-128, 128]` so `val.clamp(0, 255) * weight` fits in signed `i16`.
#[inline(always)]
fn screlu_dot(
    active: &[i16; ACC_SIZE],
    passive: &[i16; ACC_SIZE],
    weights: &[i16; ACC_SIZE * 2],
) -> i32 {
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    {
        // SAFETY: AVX2 is statically enabled via target_feature="avx2".
        unsafe { screlu_dot_avx2(active, passive, weights) }
    }

    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    {
        screlu_dot_scalar(active, passive, weights)
    }
}

#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
#[target_feature(enable = "avx2")]
unsafe fn screlu_dot_avx2(
    active: &[i16; ACC_SIZE],
    passive: &[i16; ACC_SIZE],
    weights: &[i16; ACC_SIZE * 2],
) -> i32 {
    use std::arch::x86_64::*;

    debug_assert!(weights.iter().all(|&w| (-128..=128).contains(&w)));

    let zero = _mm256_setzero_si256();
    let qa = _mm256_set1_epi16(255);
    let mut sum0 = _mm256_setzero_si256();
    let mut sum1 = _mm256_setzero_si256();

    // SAFETY: ACC_SIZE == 256 is a multiple of 16, so every offset i..i+16
    // stays strictly in bounds of active, passive, and both halves of weights.
    unsafe {
        let mut i = 0;
        while i < ACC_SIZE {
            let va = _mm256_loadu_si256(active.as_ptr().add(i) as *const __m256i);
            let va = _mm256_min_epi16(_mm256_max_epi16(va, zero), qa);
            let wa = _mm256_loadu_si256(weights.as_ptr().add(i) as *const __m256i);
            let vwa = _mm256_mullo_epi16(va, wa);
            sum0 = _mm256_add_epi32(sum0, _mm256_madd_epi16(vwa, va));

            let vp = _mm256_loadu_si256(passive.as_ptr().add(i) as *const __m256i);
            let vp = _mm256_min_epi16(_mm256_max_epi16(vp, zero), qa);
            let wp = _mm256_loadu_si256(weights.as_ptr().add(ACC_SIZE + i) as *const __m256i);
            let vwp = _mm256_mullo_epi16(vp, wp);
            sum1 = _mm256_add_epi32(sum1, _mm256_madd_epi16(vwp, vp));

            i += 16;
        }
    }

    let sum = _mm256_add_epi32(sum0, sum1);
    let low = _mm256_castsi256_si128(sum);
    let high = _mm256_extracti128_si256::<1>(sum);
    let mut s = _mm_add_epi32(low, high);
    s = _mm_add_epi32(s, _mm_shuffle_epi32::<0b01_00_11_10>(s));
    s = _mm_add_epi32(s, _mm_shuffle_epi32::<0b00_00_00_01>(s));
    _mm_cvtsi128_si32(s)
}

#[cfg(any(test, not(all(target_arch = "x86_64", target_feature = "avx2"))))]
fn screlu_dot_scalar(
    active: &[i16; ACC_SIZE],
    passive: &[i16; ACC_SIZE],
    weights: &[i16; ACC_SIZE * 2],
) -> i32 {
    let mut output: i32 = 0;

    for (&input, &weight) in active.iter().zip(&weights[0..ACC_SIZE]) {
        let val = i32::from(input).clamp(0, 255);
        let screlu = val * val;
        output += screlu * i32::from(weight);
    }

    for (&input, &weight) in passive.iter().zip(&weights[ACC_SIZE..2 * ACC_SIZE]) {
        let val = i32::from(input).clamp(0, 255);
        let screlu = val * val;
        output += screlu * i32::from(weight);
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::state::BoardState;

    #[test]
    fn test_nnue_forward_pass_mathematical_correctness() {
        let mut network = Network::new_boxed();
        network.output_bias = 10;
        network.output_weights[..ACC_SIZE].fill(2);
        network.output_weights[ACC_SIZE..2 * ACC_SIZE].fill(3);

        let mut board = BoardState::new();

        let idx = board.history.index;
        board.history.accumulators[idx].white.state.fill(10);
        board.history.accumulators[idx].black.state.fill(20);

        board.side_to_move = Side::White;
        let score = evaluate_internal(&mut board, &network);

        // Active state value: 10.clamp(0, 255) = 10. screlu = 10 * 10 = 100.
        // Passive state value: 20.clamp(0, 255) = 20. screlu = 20 * 20 = 400.
        // sum = 256 * (100 * 2) + 256 * (400 * 3) = 51200 + 307200 = 358400
        // Dequantize:
        // output = 358400 / 255 = 1405
        // output += 10 (bias) = 1415
        // output *= 400 (SCALE) = 566000
        // output /= 16320 (QA * QB) = 34
        assert_eq!(score, 34);
    }

    #[test]
    fn test_embedded_output_weights_fit_i16_screlu() {
        let network = Network::get_embedded();
        for (idx, &w) in network.output_weights.iter().enumerate() {
            assert!(
                (-128..=128).contains(&w),
                "output_weights[{idx}] = {w} exceeds [-128, 128]"
            );
        }
    }

    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    #[test]
    fn test_screlu_dot_avx2_matches_scalar() {
        let network = Network::get_embedded();

        // Test with embedded weights and varied clamped/unclamped inputs.
        let mut active = [0i16; ACC_SIZE];
        let mut passive = [0i16; ACC_SIZE];
        let boundary_inputs = [
            i16::MIN,
            -1000,
            -256,
            -1,
            0,
            1,
            42,
            127,
            254,
            255,
            256,
            1000,
            i16::MAX,
        ];
        for i in 0..ACC_SIZE {
            active[i] = boundary_inputs[i % boundary_inputs.len()];
            passive[i] = boundary_inputs[(i * 7 + 3) % boundary_inputs.len()];
        }

        let scalar = screlu_dot_scalar(&active, &passive, &network.output_weights);
        let simd = unsafe { screlu_dot_avx2(&active, &passive, &network.output_weights) };
        assert_eq!(simd, scalar);

        // Test extreme weight bounds (-128 and 128) paired with max clamped input (255).
        let mut extreme_weights = [0i16; ACC_SIZE * 2];
        for i in 0..ACC_SIZE {
            active[i] = if i % 3 == 0 {
                300
            } else if i % 3 == 1 {
                -50
            } else {
                255
            };
            passive[i] = if i % 2 == 0 { 255 } else { 0 };
            extreme_weights[i] = if i % 2 == 0 { 128 } else { -128 };
            extreme_weights[ACC_SIZE + i] = if i % 2 == 0 { -128 } else { 127 };
        }

        let scalar_ext = screlu_dot_scalar(&active, &passive, &extreme_weights);
        let simd_ext = unsafe { screlu_dot_avx2(&active, &passive, &extreme_weights) };
        assert_eq!(simd_ext, scalar_ext);

        // Pseudo-random fuzz across multiple patterns.
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || -> u64 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };

        for _ in 0..64 {
            for i in 0..ACC_SIZE {
                active[i] = (next() % 1024) as i16 - 512;
                passive[i] = (next() % 1024) as i16 - 512;
                extreme_weights[i] = (next() % 257) as i16 - 128;
                extreme_weights[ACC_SIZE + i] = (next() % 257) as i16 - 128;
            }
            let s = screlu_dot_scalar(&active, &passive, &extreme_weights);
            let v = unsafe { screlu_dot_avx2(&active, &passive, &extreme_weights) };
            assert_eq!(v, s);
        }
    }
}
