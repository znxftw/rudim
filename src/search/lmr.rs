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
    let d = depth as f64;
    let m = number_of_legal_moves as f64;
    let red = 0.36 + (d.ln() * m.ln() / 2.26); // SPSA
    (red.round() as u8).min(depth - 1)
}
