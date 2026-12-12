use crate::bitboard::Bitboard;
use crate::bitboard::magics::MagicEntry;
use crate::common::constants::SQUARES;
use crate::common::square::Square;

include!(concat!(env!("OUT_DIR"), "/lookups_gen.rs"));

#[inline(always)]
pub fn pawn_attacks() -> &'static [[u64; SQUARES]; 2] {
    &PAWN_ATTACKS
}
#[inline(always)]
pub fn knight_attacks() -> &'static [u64; SQUARES] {
    &KNIGHT_ATTACKS
}
#[inline(always)]
pub fn king_attacks() -> &'static [u64; SQUARES] {
    &KING_ATTACKS
}

#[inline(always)]
pub fn get_bishop_attacks_from_table(square: Square, occupancy: Bitboard) -> Bitboard {
    let entry = &BISHOP_MAGIC_ENTRIES[square as usize];
    Bitboard(BISHOP_ATTACKS[entry.index(occupancy)])
}

#[inline(always)]
pub fn get_rook_attacks_from_table(square: Square, occupancy: Bitboard) -> Bitboard {
    let entry = &ROOK_MAGIC_ENTRIES[square as usize];
    Bitboard(ROOK_ATTACKS[entry.index(occupancy)])
}

#[inline(always)]
pub fn get_queen_attacks_from_table(square: Square, occupancy: Bitboard) -> Bitboard {
    Bitboard(
        get_bishop_attacks_from_table(square, occupancy).0
            | get_rook_attacks_from_table(square, occupancy).0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bitboard::{
            attacks::{
                get_bishop_attacks, get_king_attacks, get_knight_attacks, get_pawn_attacks,
                get_queen_attacks, get_rook_attacks,
            },
            magics::{get_bishop_mask, get_occupancy_mapping, get_rook_mask},
        },
        common::side::Side,
    };

    #[test]
    fn magic_entry_layout_and_table_sizes() {
        assert_eq!(std::mem::size_of::<MagicEntry>(), 32);
        assert_eq!(std::mem::align_of::<MagicEntry>(), 32);
        assert_eq!(BISHOP_ATTACKS.len(), 5_248);
        assert_eq!(ROOK_ATTACKS.len(), 102_400);
    }

    #[test]
    fn bishop_table_matches_computed_for_all_occupancies() {
        for sq in 0..SQUARES {
            let square = Square::from(sq);
            let mask = get_bishop_mask(square);
            let bits = mask.0.count_ones() as i32;
            for index in 0..(1usize << bits) {
                let occupancy = get_occupancy_mapping(index, bits, mask);
                assert_eq!(
                    get_bishop_attacks_from_table(square, occupancy),
                    get_bishop_attacks(square, occupancy),
                    "Bishop mismatch at sq={sq}, index={index}"
                );
            }
        }
    }

    #[test]
    fn rook_table_matches_computed_for_all_occupancies() {
        for sq in 0..SQUARES {
            let square = Square::from(sq);
            let mask = get_rook_mask(square);
            let bits = mask.0.count_ones() as i32;
            for index in 0..(1usize << bits) {
                let occupancy = get_occupancy_mapping(index, bits, mask);
                assert_eq!(
                    get_rook_attacks_from_table(square, occupancy),
                    get_rook_attacks(square, occupancy),
                    "Rook mismatch at sq={sq}, index={index}"
                );
            }
        }
    }

    #[test]
    fn pawn_table_matches_computed_for_all_squares() {
        for (sq, item) in pawn_attacks()[Side::White as usize]
            .iter()
            .enumerate()
            .take(SQUARES)
        {
            let square = Square::from(sq);
            assert_eq!(
                get_pawn_attacks(square, Side::White).0,
                *item,
                "White pawn mismatch at sq={sq}"
            );
        }
        for (sq, item) in pawn_attacks()[Side::Black as usize]
            .iter()
            .enumerate()
            .take(SQUARES)
        {
            let square = Square::from(sq);
            assert_eq!(
                get_pawn_attacks(square, Side::Black).0,
                *item,
                "Black pawn mismatch at sq={sq}"
            );
        }
    }

    #[test]
    fn knight_table_matches_computed_for_all_squares() {
        for sq in 0..SQUARES {
            let square = Square::from(sq);
            assert_eq!(
                get_knight_attacks(square).0,
                knight_attacks()[sq],
                "Knight mismatch at sq={sq}"
            );
        }
    }

    #[test]
    fn king_table_matches_computed_for_all_squares() {
        for sq in 0..SQUARES {
            let square = Square::from(sq);
            assert_eq!(
                get_king_attacks(square).0,
                king_attacks()[sq],
                "King mismatch at sq={sq}"
            );
        }
    }

    #[test]
    fn bishop_table_lookup_matches_computed_no_blockers() {
        let occupancy = Bitboard(0);
        for sq in 0..SQUARES {
            let square = Square::from(sq);
            let expected = get_bishop_attacks(square, occupancy).0;
            let actual = get_bishop_attacks_from_table(square, occupancy).0;
            assert_eq!(expected, actual, "Bishop (no blockers) mismatch at sq={sq}");
        }
    }

    #[test]
    fn bishop_table_lookup_matches_computed_with_blocker() {
        let mut occupancy = Bitboard(0);
        occupancy.set_bit(Square::D4 as usize);
        let square = Square::E5;
        let expected = get_bishop_attacks(square, occupancy).0;
        let actual = get_bishop_attacks_from_table(square, occupancy).0;
        assert_eq!(expected, actual);
    }

    #[test]
    fn rook_table_lookup_matches_computed_no_blockers() {
        let occupancy = Bitboard(0);
        for sq in 0..SQUARES {
            let square = Square::from(sq);
            let expected = get_rook_attacks(square, occupancy).0;
            let actual = get_rook_attacks_from_table(square, occupancy).0;
            assert_eq!(expected, actual, "Rook (no blockers) mismatch at sq={sq}");
        }
    }

    #[test]
    fn rook_table_lookup_matches_computed_with_blockers() {
        let mut occupancy = Bitboard(0);
        occupancy.set_bit(Square::E3 as usize);
        occupancy.set_bit(Square::F5 as usize);
        let square = Square::E5;
        let expected = get_rook_attacks(square, occupancy).0;
        let actual = get_rook_attacks_from_table(square, occupancy).0;
        assert_eq!(expected, actual);
    }

    #[test]
    fn queen_table_lookup_matches_computed_no_blockers() {
        let occupancy = Bitboard(0);
        for sq in 0..SQUARES {
            let square = Square::from(sq);
            let expected = get_queen_attacks(square, occupancy).0;
            let actual = get_queen_attacks_from_table(square, occupancy).0;
            assert_eq!(expected, actual, "Queen (no blockers) mismatch at sq={sq}");
        }
    }

    #[test]
    fn queen_table_lookup_matches_computed_with_blockers() {
        let mut occupancy = Bitboard(0);
        occupancy.set_bit(Square::D4 as usize);
        occupancy.set_bit(Square::E3 as usize);
        occupancy.set_bit(Square::F5 as usize);
        let square = Square::E5;
        let expected = get_queen_attacks(square, occupancy).0;
        let actual = get_queen_attacks_from_table(square, occupancy).0;
        assert_eq!(expected, actual);
    }
}
