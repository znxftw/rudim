use crate::board::state::BoardState;
use crate::common::piece::Piece;
use crate::common::side::Side;
use crate::common::square::Square;
use crate::eval::nnue::accumulator::Accumulator;
use crate::eval::nnue::features::get_feature_index;
use crate::eval::nnue::loader::Network;

impl BoardState {
    #[inline(always)]
    pub fn nnue_add_piece(&mut self, square: Square, side: Side, piece: Piece) {
        if let Some(w_idx) = get_feature_index(piece, side, square) {
            let mirrored_sq = square.mirrored();
            let b_idx = get_feature_index(piece, side.other(), mirrored_sq).unwrap();
            let next_idx = self.history.index + 1;
            self.history.accumulator_deltas[next_idx].push_add(w_idx as u16, b_idx as u16);
        }
    }

    #[inline(always)]
    pub fn nnue_remove_piece(&mut self, square: Square, side: Side, piece: Piece) {
        if let Some(w_idx) = get_feature_index(piece, side, square) {
            let mirrored_sq = square.mirrored();
            let b_idx = get_feature_index(piece, side.other(), mirrored_sq).unwrap();
            let next_idx = self.history.index + 1;
            self.history.accumulator_deltas[next_idx].push_del(w_idx as u16, b_idx as u16);
        }
    }

    #[inline(always)]
    pub fn ensure_accumulators_updated(&mut self, network: &Network) {
        let target_idx = self.history.index;
        if self.history.accumulator_deltas[target_idx].computed {
            return;
        }
        self.update_accumulators_slow(target_idx, network);
    }

    #[inline(never)]
    fn update_accumulators_slow(&mut self, target_idx: usize, network: &Network) {
        let mut base = target_idx;
        while base > 0 && !self.history.accumulator_deltas[base].computed {
            base -= 1;
        }

        if !self.history.accumulator_deltas[base].computed {
            self.refresh_accumulators(network);
            return;
        }

        for i in (base + 1)..=target_idx {
            let delta = self.history.accumulator_deltas[i];
            let (left, right) = self.history.accumulators.split_at_mut(i);
            let prev = &left[i - 1];
            let curr = &mut right[0];

            match (delta.num_adds, delta.num_dels) {
                (0, 0) => {
                    curr.white.copy_from(&prev.white);
                    curr.black.copy_from(&prev.black);
                }
                (1, 0) => {
                    curr.white
                        .add_feature_from(&prev.white, delta.adds_w[0] as usize, network);
                    curr.black
                        .add_feature_from(&prev.black, delta.adds_b[0] as usize, network);
                }
                (1, 1) => {
                    curr.white.add_1_sub_1_from(
                        &prev.white,
                        delta.adds_w[0] as usize,
                        delta.dels_w[0] as usize,
                        network,
                    );
                    curr.black.add_1_sub_1_from(
                        &prev.black,
                        delta.adds_b[0] as usize,
                        delta.dels_b[0] as usize,
                        network,
                    );
                }
                (1, 2) => {
                    curr.white.add_1_sub_2_from(
                        &prev.white,
                        delta.adds_w[0] as usize,
                        delta.dels_w[0] as usize,
                        delta.dels_w[1] as usize,
                        network,
                    );
                    curr.black.add_1_sub_2_from(
                        &prev.black,
                        delta.adds_b[0] as usize,
                        delta.dels_b[0] as usize,
                        delta.dels_b[1] as usize,
                        network,
                    );
                }
                (2, 2) => {
                    curr.white.add_2_sub_2_from(
                        &prev.white,
                        delta.adds_w[0] as usize,
                        delta.adds_w[1] as usize,
                        delta.dels_w[0] as usize,
                        delta.dels_w[1] as usize,
                        network,
                    );
                    curr.black.add_2_sub_2_from(
                        &prev.black,
                        delta.adds_b[0] as usize,
                        delta.adds_b[1] as usize,
                        delta.dels_b[0] as usize,
                        delta.dels_b[1] as usize,
                        network,
                    );
                }
                _ => {
                    unreachable!(
                        "Unexpected pending updates state: ({}, {})",
                        delta.num_adds, delta.num_dels
                    );
                }
            }

            self.history.accumulator_deltas[i].computed = true;
        }
    }

    pub fn refresh_accumulators(&mut self, network: &Network) {
        self.refresh_accumulator(Side::White, network);
        self.refresh_accumulator(Side::Black, network);
        self.history.accumulator_deltas[self.history.index].computed = true;
    }

    pub fn refresh_accumulator(&mut self, side: Side, network: &Network) {
        let mut acc = Accumulator::new();
        acc.init_with_biases(network);

        for &p_side in &[Side::White, Side::Black] {
            let relative_side = if p_side == side {
                Side::White
            } else {
                Side::Black
            };

            for &piece in &Piece::ALL {
                if piece == Piece::None {
                    continue;
                }
                let mut pieces_bb = self.get_pieces(p_side, piece);
                while pieces_bb.is_not_empty() {
                    let sq_raw = pieces_bb.get_lsb() as usize;
                    pieces_bb.clear_lsb();

                    let sq = Square::from(sq_raw);
                    let sq = if side == Side::White {
                        sq
                    } else {
                        sq.mirrored()
                    };

                    if let Some(feature_idx) = get_feature_index(piece, relative_side, sq) {
                        acc.add_feature(feature_idx, network);
                    }
                }
            }
        }

        if side == Side::White {
            self.history.accumulators[self.history.index].white = acc;
        } else {
            self.history.accumulators[self.history.index].black = acc;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::move_list::MoveList;
    use crate::common::move_type::MoveType;
    use crate::common::moves::Move;

    fn assert_matches_refresh(board: &mut BoardState, network: &Network, label: &str) {
        board.ensure_accumulators_updated(network);
        let idx = board.history.index;
        assert!(
            board.history.accumulator_deltas[idx].computed,
            "{label}: expected computed flag to be true"
        );
        let lazy_w = board.history.accumulators[idx].white;
        let lazy_b = board.history.accumulators[idx].black;

        board.refresh_accumulators(network);
        assert_eq!(
            lazy_w, board.history.accumulators[idx].white,
            "{label}: white accumulator mismatch"
        );
        assert_eq!(
            lazy_b, board.history.accumulators[idx].black,
            "{label}: black accumulator mismatch"
        );
    }

    fn find_move(board: &mut BoardState, uci: &str) -> Move {
        let parsed = Move::parse_long_algebraic(uci).unwrap();
        let mut moves = MoveList::new();
        board.generate_moves(&mut moves);
        moves
            .iter()
            .map(|e| e.mv)
            .find(|m| {
                m.source() == parsed.source()
                    && m.target() == parsed.target()
                    && (parsed.move_type() == MoveType::Quiet
                        || m.move_type().promotion_piece() == parsed.move_type().promotion_piece())
            })
            .unwrap_or_else(|| panic!("Move {uci} not found"))
    }

    #[test]
    fn test_lazy_multi_ply_chain_special_moves() {
        let network = Network::get_embedded();

        // Quiet + capture + en passant
        let mut board =
            BoardState::parse_fen("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2");
        assert!(!board.history.accumulator_deltas[0].computed);
        board.ensure_accumulators_updated(network);
        assert_matches_refresh(&mut board, network, "initial fen");

        let seq = ["d2d4", "e5d4", "c2c4", "d7d5", "c4c5"];
        for uci in seq {
            let m = find_move(&mut board, uci);
            board.make_move(m);
            assert!(!board.history.accumulator_deltas[board.history.index].computed);
        }
        assert_matches_refresh(&mut board, network, "after quiet/capture chain");

        // En passant chain without intermediate eval
        let mut ep_board =
            BoardState::parse_fen("rnbqkbnr/ppp2ppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 2");
        ep_board.ensure_accumulators_updated(network);
        let ep = find_move(&mut ep_board, "e5d6");
        ep_board.make_move(ep);
        let reply = find_move(&mut ep_board, "c7d6");
        ep_board.make_move(reply);
        assert!(!ep_board.history.accumulator_deltas[ep_board.history.index].computed);
        assert_matches_refresh(&mut ep_board, network, "after en passant chain");

        // Castling + promotion chain without intermediate eval (b8 blocks rank-8 attack)
        let mut castle_board = BoardState::parse_fen("1r2k2r/P7/8/8/8/8/8/R3K2R w KQk - 0 1");
        castle_board.ensure_accumulators_updated(network);
        let promo = find_move(&mut castle_board, "a7a8q");
        castle_board.make_move(promo);
        let b_castle = find_move(&mut castle_board, "e8g8");
        castle_board.make_move(b_castle);
        let w_castle = find_move(&mut castle_board, "e1c1");
        castle_board.make_move(w_castle);
        assert!(!castle_board.history.accumulator_deltas[castle_board.history.index].computed);
        assert_matches_refresh(&mut castle_board, network, "after promo/castle chain");
    }

    #[test]
    fn test_lazy_null_move_chain() {
        let network = Network::get_embedded();
        let mut board = BoardState::starting_position();
        board.ensure_accumulators_updated(network);

        let e4 = find_move(&mut board, "e2e4");
        board.make_move(e4);
        board.make_null_move();
        assert!(!board.history.accumulator_deltas[board.history.index].computed);
        let nf3 = find_move(&mut board, "g1f3");
        board.make_move(nf3);

        assert_matches_refresh(&mut board, network, "after null move chain");

        board.unmake_move(nf3);
        board.undo_null_move();
        assert_matches_refresh(&mut board, network, "after undo null move");
    }

    #[test]
    fn test_lazy_sibling_branch_does_not_leak_cached_state() {
        let network = Network::get_embedded();
        let mut board = BoardState::starting_position();
        board.ensure_accumulators_updated(network);

        let e4 = find_move(&mut board, "e2e4");
        board.make_move(e4);
        assert_matches_refresh(&mut board, network, "branch A (e4)");
        board.unmake_move(e4);

        let d4 = find_move(&mut board, "d2d4");
        board.make_move(d4);
        assert!(!board.history.accumulator_deltas[board.history.index].computed);
        assert_matches_refresh(&mut board, network, "branch B (d4)");
    }

    #[test]
    fn test_lazy_unmake_preserves_parent_computed_state() {
        let network = Network::get_embedded();
        let mut board = BoardState::starting_position();
        board.ensure_accumulators_updated(network);
        let root_w = board.history.accumulators[0].white;
        let root_b = board.history.accumulators[0].black;

        let e4 = find_move(&mut board, "e2e4");
        board.make_move(e4);
        assert!(!board.history.accumulator_deltas[1].computed);
        board.unmake_move(e4);

        assert!(board.history.accumulator_deltas[0].computed);
        assert_eq!(board.history.accumulators[0].white, root_w);
        assert_eq!(board.history.accumulators[0].black, root_b);
    }

    #[test]
    fn test_lazy_parse_fen_uncomputed_until_eval() {
        let network = Network::get_embedded();
        let mut board = BoardState::parse_fen(
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        );
        assert!(!board.history.accumulator_deltas[0].computed);

        // Move immediately from an uncomputed root FEN
        let dxe6 = find_move(&mut board, "d5e6");
        board.make_move(dxe6);
        assert_matches_refresh(&mut board, network, "after move from uncomputed root");

        // Unmake back to index 0 (still uncomputed), then materialize index 0
        board.unmake_move(dxe6);
        assert!(!board.history.accumulator_deltas[0].computed);
        assert_matches_refresh(&mut board, network, "materialized uncomputed root");
    }
}
