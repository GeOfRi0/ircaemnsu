use super::*;
use std::arch::x86_64::*;

#[inline]
pub(super) fn evaluate(board: &mut Board, bucket: usize) -> Option<i32> {
    let p = board.acc_ply;
    let meta = board.acc_meta[p];
    if p == 0 || meta.computed != [false; 2] || p >= board.acc_stack.len() {
        return None;
    }
    let parent = board.acc_meta[p - 1];
    if parent.computed != [true; 2] || parent.keys != meta.keys {
        return None;
    }
    let net = network();
    if !net.packed_output {
        return None;
    }
    let (left, right) = board.acc_stack.split_at_mut(p);
    let src = &left[p - 1];
    let dst = &mut right[0];
    let stm = board.side_to_move.index();
    let ws = &net.out_weights_stm[bucket];
    let wn = &net.out_weights_nstm[bucket];
    let weights = if stm == 0 { [ws, wn] } else { [wn, ws] };
    let rows = |(piece, sq): (u8, u8)| {
        std::array::from_fn(|side| {
            let (b, mirror) = decode_key(meta.keys[side]);
            &net.ft_weights[feature_index(side, b, mirror, piece as usize, sq as usize)]
        })
    };
    let sum = match meta.dirty {
        DirtyPiece::Add1Sub1 { add1, sub1 } => {
            update_dot(src, dst, weights, rows(add1), [rows(sub1)])
        }
        DirtyPiece::Add1Sub2 { add1, sub1, sub2 } => {
            update_dot(src, dst, weights, rows(add1), [rows(sub1), rows(sub2)])
        }
        _ => return None,
    };
    board.acc_meta[p].computed = [true; 2];
    Some(scale_output(sum, net.out_biases[bucket]))
}

#[inline(always)]
#[allow(unsafe_code)]
fn update_dot<const N: usize>(
    src: &Accumulator,
    dst: &mut Accumulator,
    weights: [&AccVec; 2],
    add: [&AccVec; 2],
    remove: [[&AccVec; 2]; N],
) -> i64 {
    const {
        assert!(HIDDEN_SIZE.is_multiple_of(64));
        assert!(QA * 128 <= i16::MAX as i32);
        assert!((HIDDEN_SIZE as i64 / 4) * 128 * (QA as i64).pow(2) <= i32::MAX as i64);
    }
    // SAFETY: the module is compiled only for x86-64 with AVX2 enabled.
    let (zero, limit) = unsafe { (_mm256_setzero_si256(), _mm256_set1_epi16(QA as i16)) };
    let mut sums = [zero; 4];
    for side in 0..2 {
        let input = src.side(side);
        let output = dst.side_mut(side);
        for start in (0..HIDDEN_SIZE).step_by(64) {
            for (lane, sum) in sums.iter_mut().enumerate() {
                let i = start + 16 * lane;
                // AVX2 is enabled for this module. Each AccVec is 64-byte aligned,
                // and i..i+16 is in bounds at a multiple of 32 bytes.
                unsafe {
                    let load = |v: &AccVec| _mm256_load_si256(v.0.as_ptr().add(i).cast());
                    let mut x = _mm256_add_epi16(load(input), load(add[side]));
                    for row in &remove {
                        x = _mm256_sub_epi16(x, load(row[side]));
                    }
                    _mm256_store_si256(output.0.as_mut_ptr().add(i).cast(), x);
                    let v = _mm256_min_epi16(_mm256_max_epi16(x, zero), limit);
                    let vw = _mm256_mullo_epi16(v, load(weights[side]));
                    *sum = _mm256_add_epi32(*sum, _mm256_madd_epi16(vw, v));
                }
            }
        }
    }
    let mut lanes = [0i32; 8];
    // SAFETY: AVX2 is enabled and eight i32s fit one unaligned store.
    unsafe {
        let total = _mm256_add_epi32(
            _mm256_add_epi32(sums[0], sums[1]),
            _mm256_add_epi32(sums[2], sums[3]),
        );
        _mm256_storeu_si256(lanes.as_mut_ptr().cast(), total);
    }
    lanes.into_iter().map(i64::from).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fused_extremes_wrap_before_activation() {
        for (a, inc, dec) in [(i16::MAX, 1, 0), (i16::MIN, 0, 1), (255, 0, 0), (15, 250, 30)] {
            let input = AccVec([a; HIDDEN_SIZE]);
            let src = Accumulator { white: input, black: input };
            let plus = AccVec([inc; HIDDEN_SIZE]);
            let minus = AccVec([dec; HIDDEN_SIZE]);
            for w in [-128, 128] {
                let weights = AccVec([w; HIDDEN_SIZE]);
                let mut dst = Accumulator::zeroed();
                let sum = update_dot(&src, &mut dst, [&weights; 2], [&plus; 2], [[&minus; 2]; 2]);
                let val = a.wrapping_add(inc).wrapping_sub(dec).wrapping_sub(dec);
                assert_eq!(dst.white.0, [val; HIDDEN_SIZE]);
                assert_eq!(dst.white, dst.black);
                let v = i64::from(val).clamp(0, i64::from(QA));
                assert_eq!(sum, 2 * HIDDEN_SIZE as i64 * v * v * i64::from(w));
            }
        }
    }
}
