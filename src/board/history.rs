use crate::common::castle::Castle;
use crate::common::piece::Piece;
use crate::common::square::Square;
use crate::eval::nnue::accumulator::{AccumulatorDelta, Accumulators};

pub const HISTORY_SIZE: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoardHistory {
    pub captured_piece: Piece,
    pub en_passant_square: Square,
    pub castling_rights: Castle,
    pub board_hash: u64,
    pub half_move_clock: u8,
}

impl Default for BoardHistory {
    fn default() -> Self {
        Self {
            captured_piece: Piece::None,
            en_passant_square: Square::NoSquare,
            castling_rights: Castle::NONE,
            board_hash: 0,
            half_move_clock: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct History {
    pub entries: Box<[BoardHistory]>,
    pub accumulators: Box<[Accumulators]>,
    pub accumulator_deltas: Box<[AccumulatorDelta]>,
    pub index: usize,
}

impl History {
    pub fn new() -> Self {
        Self {
            entries: vec![BoardHistory::default(); HISTORY_SIZE].into_boxed_slice(),
            accumulators: vec![Accumulators::default(); HISTORY_SIZE].into_boxed_slice(),
            accumulator_deltas: vec![AccumulatorDelta::default(); HISTORY_SIZE].into_boxed_slice(),
            index: 0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save(
        &mut self,
        captured_piece: Piece,
        en_passant: Square,
        original_castling_rights: Castle,
        board_hash: u64,
        half_move_clock: u8,
    ) {
        if self.index < HISTORY_SIZE {
            self.entries[self.index] = BoardHistory {
                captured_piece,
                en_passant_square: en_passant,
                castling_rights: original_castling_rights,
                board_hash,
                half_move_clock,
            };
            self.index += 1;
        } else {
            panic!("History stack overflow");
        }
    }

    pub fn restore(&mut self) -> BoardHistory {
        if self.index > 0 {
            self.index -= 1;
            self.entries[self.index]
        } else {
            panic!("History stack underflow");
        }
    }

    pub fn clear(&mut self) {
        for i in 0..self.index {
            self.entries[i] = BoardHistory::default();
            self.accumulator_deltas[i] = AccumulatorDelta::default();
        }
        self.index = 0;
    }

    pub fn has_hash_appeared_twice(&self, board_hash: u64, starting_index: usize) -> bool {
        let mut count = 0;

        for i in (starting_index..self.index.saturating_sub(1))
            .rev()
            .step_by(2)
        {
            if self.entries[i].board_hash == board_hash {
                count += 1;
            }

            if count == 2 {
                return true;
            }
        }
        false
    }

    pub fn is_empty(&self) -> bool {
        self.index == 0
    }
}

impl Default for History {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_history_save_restore() {
        let mut history = History::new();

        history.save(Piece::Pawn, Square::E3, Castle::WHITE_SHORT, 123456789, 42);

        assert!(!history.is_empty());
        assert_eq!(history.index, 1);

        let restored = history.restore();
        assert_eq!(restored.captured_piece, Piece::Pawn);
        assert_eq!(restored.en_passant_square, Square::E3);
        assert_eq!(restored.castling_rights, Castle::WHITE_SHORT);
        assert_eq!(restored.board_hash, 123456789);
        assert_eq!(restored.half_move_clock, 42);
        assert!(history.is_empty());
    }

    #[test]
    fn test_history_clear() {
        let mut history = History::new();
        history.save(Piece::None, Square::NoSquare, Castle::NONE, 0, 0);
        assert!(!history.is_empty());
        history.clear();
        assert!(history.is_empty());
        assert_eq!(history.index, 0);
    }

    #[test]
    fn test_has_hash_appeared_twice() {
        let mut history = History::new();
        let hash = 0xDEADBEEF;

        assert!(!history.has_hash_appeared_twice(hash, 0));

        history.save(Piece::None, Square::NoSquare, Castle::NONE, hash, 0);
        assert!(!history.has_hash_appeared_twice(hash, 0));

        history.save(Piece::None, Square::NoSquare, Castle::NONE, 0x123, 0);
        history.save(Piece::None, Square::NoSquare, Castle::NONE, hash, 0);
        history.save(Piece::None, Square::NoSquare, Castle::NONE, 0x456, 0);

        assert!(history.has_hash_appeared_twice(hash, 0));
        assert!(!history.has_hash_appeared_twice(0x123, 0));
        assert!(!history.has_hash_appeared_twice(hash, 1));

        // Even if the same hash appears at odd plies back (opposite side to move), it is skipped.
        let mut odd_history = History::new();
        odd_history.save(Piece::None, Square::NoSquare, Castle::NONE, hash, 0);
        odd_history.save(Piece::None, Square::NoSquare, Castle::NONE, 0x123, 0);
        odd_history.save(Piece::None, Square::NoSquare, Castle::NONE, hash, 0);
        assert!(!odd_history.has_hash_appeared_twice(hash, 0));
    }

    #[test]
    fn test_should_save_and_restore_board_history() {
        use crate::board::state::BoardState;
        use crate::common::helpers::STARTING_FEN;
        use crate::common::move_type::MoveType;
        use crate::common::moves::Move;

        let mut board_state = BoardState::parse_fen(STARTING_FEN);
        let original_state_pieces = board_state.pieces;
        let original_state_side = board_state.side_to_move;
        let original_board_hash = board_state.board_hash;

        let move_e2e4 = Move::new(Square::E2, Square::E4, MoveType::Quiet);

        board_state.make_move(move_e2e4);

        assert_ne!(board_state.pieces, original_state_pieces);
        assert_ne!(board_state.side_to_move, original_state_side);
        assert_ne!(board_state.board_hash, original_board_hash);

        board_state.unmake_move(move_e2e4);

        assert_eq!(board_state.pieces, original_state_pieces);
        assert_eq!(board_state.side_to_move, original_state_side);
        assert_eq!(board_state.board_hash, original_board_hash);
    }
}
