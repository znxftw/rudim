include!(concat!(env!("OUT_DIR"), "/lmr_gen.rs"));

#[inline(always)]
pub fn needs_reduction(
    depth: u8,
    number_of_legal_moves: usize,
    is_tactical: bool,
    in_check: bool,
) -> bool {
    depth >= 3 && number_of_legal_moves >= 3 && !is_tactical && !in_check
}

#[inline(always)]
pub fn get_reduction(depth: u8, number_of_legal_moves: usize) -> u8 {
    let d = (depth as usize).min(LMR_TABLE.len() - 1);
    let m = number_of_legal_moves.min(LMR_TABLE[0].len() - 1);
    LMR_TABLE[d][m]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lmr_table_matches_formula() {
        for d in 1..LMR_TABLE.len() {
            for m in 1..LMR_TABLE[0].len() {
                let expected = ((0.5 + ((d as f64).ln() * (m as f64).ln() / 1.95)).round() as u8)
                    .min(d as u8 - 1);
                assert_eq!(
                    get_reduction(d as u8, m),
                    expected,
                    "mismatch at depth={d}, moves={m}"
                );
            }
        }
    }

    #[test]
    fn lmr_table_clamps_out_of_bounds() {
        assert_eq!(get_reduction(0, 0), 0);
        assert_eq!(get_reduction(10, 100), get_reduction(10, 63));
        assert_eq!(get_reduction(100, 10), get_reduction(63, 10));
        assert_eq!(get_reduction(100, 100), get_reduction(63, 63));
    }
}
