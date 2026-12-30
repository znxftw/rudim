use crate::common::constants::MAX_PLY;
use crate::common::move_list::MoveList;
use crate::common::moves::Move;
use crate::common::tt::TranspositionTable;
use crate::eval::move_ordering::MoveOrdering;

pub struct SearchState {
    pub best_move: Move,
    pub score: i16,
    pub nodes: i32,
    pub seldepth: u8,
    pub move_ordering: MoveOrdering,
    pub tt: TranspositionTable,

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
            captures_stack: [MoveList::new(); MAX_PLY],
            quiets_stack: [MoveList::new(); MAX_PLY],
        }
    }

    pub fn reset_search(&mut self) {
        self.best_move = Move::NO_MOVE;
        self.score = 0;
        self.nodes = 0;
        self.seldepth = 0;
        self.reset_heuristics();
    }

    pub fn reset_heuristics(&mut self) {
        self.move_ordering.reset();
    }
}

impl Default for SearchState {
    fn default() -> Self {
        Self::new()
    }
}
