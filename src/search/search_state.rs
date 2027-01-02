use crate::common::constants::MAX_PLY;
use crate::common::move_list::MoveList;
use crate::common::moves::Move;
use crate::common::tt::TranspositionTable;
use crate::eval::move_ordering::MoveOrdering;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const TIME_CHECK_MASK: i32 = 1023;
const ROOT_NODE_TABLE_SIZE: usize = 64 * 64;

#[derive(Debug, Clone, Copy)]
pub struct TimeLimits {
    pub start: Instant,
    pub soft_limit: Duration,
    pub hard_limit: Duration,
    pub allow_scaling: bool,
}

impl TimeLimits {
    pub fn new(start: Instant, soft_limit: Duration, hard_limit: Duration) -> Self {
        Self {
            start,
            soft_limit,
            hard_limit,
            allow_scaling: true,
        }
    }

    pub fn new_fixed(start: Instant, limit: Duration) -> Self {
        Self {
            start,
            soft_limit: limit,
            hard_limit: limit,
            allow_scaling: false,
        }
    }

    #[inline]
    pub fn soft_exceeded(&self) -> bool {
        self.soft_exceeded_scaled(1.0)
    }

    #[inline]
    pub fn soft_exceeded_scaled(&self, scale: f64) -> bool {
        let scaled_soft = if self.allow_scaling {
            self.soft_limit.mul_f64(scale.max(0.0)).min(self.hard_limit)
        } else {
            self.soft_limit
        };
        self.start.elapsed() >= scaled_soft
    }

    #[inline]
    pub fn hard_exceeded(&self) -> bool {
        self.start.elapsed() >= self.hard_limit
    }
}

pub struct SearchState {
    pub best_move: Move,
    pub score: i16,
    pub nodes: i32,
    pub seldepth: u8,
    pub move_ordering: MoveOrdering,
    pub tt: TranspositionTable,
    pub time_limits: Option<TimeLimits>,
    pub enforce_time_limit: bool,
    pub root_nodes: Box<[u64]>,

    pub captures_stack: [MoveList; MAX_PLY],
    pub quiets_stack: [MoveList; MAX_PLY],
}

impl SearchState {
    pub fn new() -> Self {
        Self {
            best_move: Move::NO_MOVE,
            score: 0,
            nodes: 0,
            seldepth: 0,
            move_ordering: MoveOrdering::new(),
            tt: TranspositionTable::new(TranspositionTable::DEFAULT_CAPACITY),
            time_limits: None,
            enforce_time_limit: false,
            root_nodes: vec![0; ROOT_NODE_TABLE_SIZE].into_boxed_slice(),
            captures_stack: [MoveList::new(); MAX_PLY],
            quiets_stack: [MoveList::new(); MAX_PLY],
        }
    }

    pub fn reset_search(&mut self) {
        self.best_move = Move::NO_MOVE;
        self.score = 0;
        self.nodes = 0;
        self.seldepth = 0;
        self.enforce_time_limit = false;
        self.root_nodes.fill(0);
    }

    #[inline(always)]
    pub fn add_root_nodes(&mut self, mv: Move, nodes: u64) {
        let idx = (mv.0 & 0x0FFF) as usize;
        self.root_nodes[idx] += nodes;
    }

    #[inline(always)]
    pub fn root_nodes_for(&self, mv: Move) -> u64 {
        let idx = (mv.0 & 0x0FFF) as usize;
        self.root_nodes[idx]
    }

    pub fn reset_heuristics(&mut self) {
        self.move_ordering.reset();
    }

    #[inline(always)]
    pub fn should_stop(&self, cancellation_token: &AtomicBool) -> bool {
        if cancellation_token.load(Ordering::Relaxed) {
            return true;
        }

        if self.enforce_time_limit
            && (self.nodes & TIME_CHECK_MASK) == 0
            && let Some(limits) = self.time_limits
            && limits.hard_exceeded()
        {
            cancellation_token.store(true, Ordering::Relaxed);
            return true;
        }

        false
    }

    #[inline]
    pub fn soft_time_exceeded(&self) -> bool {
        self.soft_time_exceeded_scaled(1.0)
    }

    #[inline]
    pub fn soft_time_exceeded_scaled(&self, scale: f64) -> bool {
        self.time_limits
            .is_some_and(|limits| limits.soft_exceeded_scaled(scale))
    }
}

impl Default for SearchState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_stop_latches_cancellation_when_hard_limit_exceeded() {
        let mut state = SearchState::new();
        let cancel = AtomicBool::new(false);
        state.time_limits = Some(TimeLimits::new(
            Instant::now(),
            Duration::ZERO,
            Duration::ZERO,
        ));

        // Disabled during depth 1.
        assert!(!state.should_stop(&cancel));
        assert!(!cancel.load(Ordering::Relaxed));

        // Enabled after depth 1 on node check boundary.
        state.enforce_time_limit = true;
        state.nodes = 1;
        assert!(!state.should_stop(&cancel));

        state.nodes = TIME_CHECK_MASK + 1;
        assert!(state.should_stop(&cancel));
        assert!(cancel.load(Ordering::Relaxed));
    }

    #[test]
    fn soft_time_exceeded_respects_time_limits() {
        let mut state = SearchState::new();
        assert!(!state.soft_time_exceeded());

        state.time_limits = Some(TimeLimits::new(
            Instant::now(),
            Duration::from_secs(60),
            Duration::from_secs(60),
        ));
        assert!(!state.soft_time_exceeded());

        state.time_limits = Some(TimeLimits::new(
            Instant::now(),
            Duration::ZERO,
            Duration::from_secs(60),
        ));
        assert!(state.soft_time_exceeded());
    }

    #[test]
    fn soft_time_exceeded_scaled_respects_scaling_and_hard_cap() {
        let now = Instant::now();
        let past_start = now - Duration::from_millis(80);

        // Dynamic soft limit of 100ms scaled by 0.70 => 70ms (exceeded at 80ms).
        let dynamic = TimeLimits::new(
            past_start,
            Duration::from_millis(100),
            Duration::from_millis(300),
        );
        assert!(!dynamic.soft_exceeded_scaled(1.0));
        assert!(dynamic.soft_exceeded_scaled(0.70));

        // Dynamic soft limit scaled up past hard limit is capped at hard limit (90ms > 80ms).
        let capped = TimeLimits::new(
            past_start,
            Duration::from_millis(100),
            Duration::from_millis(90),
        );
        assert!(!capped.soft_exceeded_scaled(1.30));

        // Fixed limit (go movetime) ignores scaling.
        let fixed = TimeLimits::new_fixed(past_start, Duration::from_millis(100));
        assert!(!fixed.soft_exceeded_scaled(0.70));
    }

    #[test]
    fn root_nodes_accumulate_and_reset() {
        use crate::common::move_type::MoveType;
        use crate::common::square::Square;

        let mut state = SearchState::new();
        let e2e4 = Move::new(Square::E2, Square::E4, MoveType::Quiet);
        let d2d4 = Move::new(Square::D2, Square::D4, MoveType::Quiet);

        state.add_root_nodes(e2e4, 120);
        state.add_root_nodes(e2e4, 80);
        state.add_root_nodes(d2d4, 50);

        assert_eq!(state.root_nodes_for(e2e4), 200);
        assert_eq!(state.root_nodes_for(d2d4), 50);

        state.reset_search();
        assert_eq!(state.root_nodes_for(e2e4), 0);
        assert_eq!(state.root_nodes_for(d2d4), 0);
    }

    #[test]
    fn reset_search_preserves_heuristics_until_reset_heuristics() {
        use crate::common::move_type::MoveType;
        use crate::common::piece::Piece;
        use crate::common::side::Side;
        use crate::common::square::Square;

        let mut state = SearchState::new();
        let mv = Move::new(Square::E2, Square::E4, MoveType::Quiet);
        state.move_ordering.add_killer_move(mv, 0);
        state.move_ordering.update_history(0, mv, 1000);
        state
            .move_ordering
            .add_counter_move(Side::White, Piece::Pawn, Square::E4, mv);

        state.reset_search();
        assert!(!state.move_ordering.is_move_heuristic_empty());

        state.reset_heuristics();
        assert!(state.move_ordering.is_move_heuristic_empty());
    }
}
