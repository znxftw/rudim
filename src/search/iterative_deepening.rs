use crate::board::state::BoardState;
use crate::common::constants::{ASPIRATION_WINDOW_MARGIN, MAX_CENTIPAWN_EVAL, MAX_PLY};
use crate::common::moves::Move;
use crate::search::negamax;
use crate::search::pv_table::PvTable;
use crate::search::search_state::SearchState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

const STAB_BASE: f64 = 1.32; // SPSA
const STAB_SLOPE: f64 = 0.11; // SPSA
const STAB_MIN: f64 = 0.70;
const SCORE_DROP_THRESHOLD: i16 = 25; // SPSA (unchanged)
const SCORE_DROP_SCALE_MAX: f64 = 1.49; // SPSA
const FAIL_LOW_BONUS: f64 = 0.24; // SPSA
const NODE_TM_BASE: f64 = 1.52; // SPSA
const NODE_TM_SCALE: f64 = 1.08; // SPSA
const NODE_TM_MIN: f64 = 0.50;
const NODE_TM_MAX: f64 = 1.50;

pub fn search(
    board_state: &mut BoardState,
    depth: u8,
    cancellation_token: &AtomicBool,
    emit_info: bool,
    search_state: &mut SearchState,
) {
    search_state.reset_search();
    search_state.move_ordering.clear_killers();
    search_state.move_ordering.decay_history();

    let mut previous_pv = Vec::new();
    let mut pv_table = PvTable::new();

    let mut last_score: i16 = 0;
    let mut previous_best_move = Move::NO_MOVE;
    let mut stability_count: u8 = 0;

    let timer = Instant::now();

    for current_depth in 1..=depth {
        search_state.seldepth = 0;
        search_state.enforce_time_limit = current_depth > 1;

        // Aspiration Windows
        let mut alpha = i16::MIN + 1;
        let mut beta = i16::MAX - 1;

        if current_depth > 1 {
            alpha = last_score
                .saturating_sub(ASPIRATION_WINDOW_MARGIN)
                .max(i16::MIN + 1);
            beta = last_score
                .saturating_add(ASPIRATION_WINDOW_MARGIN)
                .min(i16::MAX - 1);
        }

        let mut current_score;
        let mut failed_low = false;

        loop {
            current_score = negamax::search(
                board_state,
                current_depth,
                alpha,
                beta,
                cancellation_token,
                &previous_pv,
                &mut pv_table,
                search_state,
            );

            if cancellation_token.load(Ordering::Relaxed) {
                break;
            }

            // TODO: Gradually expand window?
            if current_score <= alpha {
                failed_low = true;
                alpha = i16::MIN + 1;
            } else if current_score >= beta {
                beta = i16::MAX - 1;
            } else {
                break;
            }
        }

        let previous_score = last_score;
        last_score = current_score;
        search_state.score = current_score;

        if cancellation_token.load(Ordering::Relaxed) {
            break;
        }

        previous_pv = pv_table.line().to_vec();
        search_state.best_move = previous_pv.first().copied().unwrap_or(Move::NO_MOVE);

        if search_state.best_move != Move::NO_MOVE && search_state.best_move == previous_best_move {
            stability_count = stability_count.saturating_add(1);
        } else {
            stability_count = 0;
        }
        previous_best_move = search_state.best_move;

        let time_ms = timer.elapsed().as_millis().max(1) as f64;
        let nps = (search_state.nodes as f64 / time_ms * 1000.0) as i32;

        let pv_string = previous_pv
            .iter()
            .map(|m| {
                let promotion = m
                    .promotion_char()
                    .map(|c| c.to_string())
                    .unwrap_or_else(String::new);
                format!("{}{}{}", m.source(), m.target(), promotion)
            })
            .collect::<Vec<String>>()
            .join(" ");

        if emit_info {
            let score_str = format_score(search_state.score);
            println!(
                "info depth {} seldepth {} score {} nodes {} time {} nps {} hashfull {} pv {}",
                current_depth,
                search_state.seldepth,
                score_str,
                search_state.nodes,
                time_ms,
                nps,
                search_state.tt.hashfull(),
                pv_string
            );
        }

        let best_move_nodes = search_state.root_nodes_for(search_state.best_move);
        let time_scale = stability_time_scale(current_depth, stability_count)
            * score_drop_time_scale(current_depth, previous_score, current_score, failed_low)
            * node_time_scale(
                current_depth,
                best_move_nodes,
                search_state.nodes.max(0) as u64,
            );
        if search_state.soft_time_exceeded_scaled(time_scale) {
            break;
        }
    }

    search_state.time_limits = None;
    search_state.enforce_time_limit = false;
}

fn node_time_scale(depth: u8, best_move_nodes: u64, total_nodes: u64) -> f64 {
    if depth < 4 || total_nodes == 0 {
        return 1.0;
    }

    let best_move_frac = (best_move_nodes as f64 / total_nodes as f64).clamp(0.0, 1.0);
    ((NODE_TM_BASE - best_move_frac) * NODE_TM_SCALE).clamp(NODE_TM_MIN, NODE_TM_MAX)
}

fn score_drop_time_scale(
    depth: u8,
    previous_score: i16,
    current_score: i16,
    failed_low: bool,
) -> f64 {
    if depth < 4 {
        return 1.0;
    }

    let drop = previous_score.saturating_sub(current_score);
    let mut scale = 1.0;

    if drop > SCORE_DROP_THRESHOLD {
        let extra = ((drop - SCORE_DROP_THRESHOLD) as f64 / 100.0).min(0.50);
        scale += extra;
    }

    if failed_low {
        scale += FAIL_LOW_BONUS;
    }

    scale.min(SCORE_DROP_SCALE_MAX)
}

fn stability_time_scale(depth: u8, stability_count: u8) -> f64 {
    if depth < 4 {
        return 1.0;
    }

    let steps = stability_count.min(5) as f64;
    (STAB_BASE - STAB_SLOPE * steps).max(STAB_MIN)
}

pub fn format_score(score: i16) -> String {
    let score_abs = (score as i32).abs();
    if (MAX_CENTIPAWN_EVAL as i32 - score_abs) <= MAX_PLY as i32 {
        let d = crate::common::constants::MAX_CENTIPAWN_EVAL as i32 - score_abs;
        let y = (d + 1) / 2;
        let sign = if score < 0 { -1 } else { 1 };
        format!("mate {}", y * sign)
    } else {
        format!("cp {}", score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_score() {
        assert_eq!(format_score(100), "cp 100");
        assert_eq!(format_score(-500), "cp -500");
        assert_eq!(format_score(MAX_CENTIPAWN_EVAL - 1), "mate 1");
        assert_eq!(format_score(MAX_CENTIPAWN_EVAL - 3), "mate 2");
    }

    #[test]
    fn test_seldepth_tracks_and_resets() {
        use crate::common::helpers::STARTING_FEN;

        let mut board = BoardState::parse_fen(STARTING_FEN);
        let cancel = AtomicBool::new(false);
        let mut search_state = SearchState::new();

        search(&mut board, 1, &cancel, false, &mut search_state);
        assert_eq!(search_state.seldepth, 1);

        let mut tactical_board = BoardState::parse_fen("4k3/8/3p4/4p3/3P4/8/8/4K3 w - - 0 1");
        search(&mut tactical_board, 1, &cancel, false, &mut search_state);
        assert_eq!(search_state.seldepth, 2);

        search_state.reset_search();
        assert_eq!(search_state.seldepth, 0);
    }

    #[test]
    fn test_completes_depth_one_and_clears_expired_time_limits() {
        use crate::common::helpers::STARTING_FEN;
        use crate::search::search_state::TimeLimits;
        use std::time::Duration;

        let mut board = BoardState::parse_fen(STARTING_FEN);
        let cancel = AtomicBool::new(false);
        let mut search_state = SearchState::new();
        search_state.time_limits = Some(TimeLimits::new(
            Instant::now(),
            Duration::ZERO,
            Duration::ZERO,
        ));

        search(&mut board, 8, &cancel, false, &mut search_state);

        assert_ne!(search_state.best_move, Move::NO_MOVE);
        assert!(search_state.time_limits.is_none());
        assert!(!search_state.enforce_time_limit);
    }

    #[test]
    fn test_stability_time_scale() {
        assert_eq!(stability_time_scale(1, 0), 1.0);
        assert_eq!(stability_time_scale(3, 5), 1.0);
        assert!((stability_time_scale(4, 0) - 1.32).abs() < 1e-9);
        assert!((stability_time_scale(4, 1) - 1.21).abs() < 1e-9);
        assert!((stability_time_scale(4, 2) - 1.10).abs() < 1e-9);
        assert!((stability_time_scale(4, 3) - 0.99).abs() < 1e-9);
        assert!((stability_time_scale(4, 4) - 0.88).abs() < 1e-9);
        assert!((stability_time_scale(6, 5) - 0.77).abs() < 1e-9);
        assert!((stability_time_scale(10, 20) - 0.77).abs() < 1e-9);
    }

    #[test]
    fn test_score_drop_time_scale() {
        assert_eq!(score_drop_time_scale(1, 100, -100, true), 1.0);
        assert_eq!(score_drop_time_scale(3, 100, -100, true), 1.0);

        assert_eq!(score_drop_time_scale(4, 50, 80, false), 1.0);
        assert_eq!(score_drop_time_scale(4, 50, 25, false), 1.0);

        assert!((score_drop_time_scale(4, 50, 0, false) - 1.25).abs() < 1e-9);
        assert!((score_drop_time_scale(4, 100, -50, false) - 1.49).abs() < 1e-9);

        assert!((score_drop_time_scale(4, 50, 50, true) - 1.24).abs() < 1e-9);
        assert!((score_drop_time_scale(4, 100, 0, true) - 1.49).abs() < 1e-9);
    }

    #[test]
    fn test_node_time_scale() {
        assert_eq!(node_time_scale(1, 90, 100), 1.0);
        assert_eq!(node_time_scale(3, 90, 100), 1.0);
        assert_eq!(node_time_scale(4, 0, 0), 1.0);

        // Easy move (90% nodes on best move) -> (1.52 - 0.90) * 1.08 = 0.6696
        assert!((node_time_scale(4, 90, 100) - 0.6696).abs() < 1e-9);
        // Neutral move (50% nodes) -> (1.52 - 0.50) * 1.08 = 1.1016
        assert!((node_time_scale(4, 50, 100) - 1.1016).abs() < 1e-9);
        // Contested position (20% nodes) -> (1.52 - 0.20) * 1.08 = 1.4256
        assert!((node_time_scale(4, 20, 100) - 1.4256).abs() < 1e-9);
        // Extreme clamps
        assert!((node_time_scale(4, 100, 100) - 0.5616).abs() < 1e-9);
        assert!((node_time_scale(4, 0, 100) - 1.50).abs() < 1e-9);
    }

    #[test]
    fn test_search_decays_history_once_and_clears_killers_only() {
        use crate::common::helpers::STARTING_FEN;
        use crate::common::move_type::MoveType;
        use crate::common::piece::Piece;
        use crate::common::side::Side;
        use crate::common::square::Square;

        let mut board = BoardState::parse_fen(STARTING_FEN);
        let cancel = AtomicBool::new(false);
        let mut search_state = SearchState::new();

        let counter_mv = Move::new(Square::G1, Square::F3, MoveType::Quiet);
        let stale_killer = Move::new(Square::H2, Square::H4, MoveType::Quiet);
        // White pawn history on A1 cannot be touched during legal search.
        search_state.move_ordering.history_moves[0][Square::A1 as usize] = 1024;
        search_state.move_ordering.add_killer_move(stale_killer, 0);
        search_state.move_ordering.add_counter_move(
            Side::Black,
            Piece::Pawn,
            Square::A1,
            counter_mv,
        );

        search(&mut board, 3, &cancel, false, &mut search_state);

        assert_eq!(
            search_state.move_ordering.history_moves[0][Square::A1 as usize],
            512
        );
        assert_eq!(
            search_state.move_ordering.counter_moves[Side::Black as usize][Piece::Pawn as usize]
                [Square::A1 as usize],
            counter_mv
        );
        assert_ne!(search_state.move_ordering.killer_moves[0][0], stale_killer);
    }
}
