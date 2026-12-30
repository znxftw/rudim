use crate::common::constants::{MAX_CENTIPAWN_EVAL, MAX_PLY};
use crate::common::moves::Move;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranspositionEntryType {
    Exact,
    Alpha,
    Beta,
}

#[derive(Debug, Clone, Copy)]
pub struct TranspositionTableEntry {
    pub score: i16,
    pub hash: u64,
    pub depth: u8,
    pub best_move: Move,
    pub entry_type: TranspositionEntryType,
}

#[repr(C, align(32))]
#[derive(Debug, Clone, Copy, Default)]
struct TTBucket {
    depth_replaced: Option<TranspositionTableEntry>,
    always_replaced: Option<TranspositionTableEntry>,
}

const _: () = {
    assert!(size_of::<TTBucket>() == 32);
    assert!(align_of::<TTBucket>() == 32);
};

// TODO: profile, tune
pub struct TranspositionTable {
    buckets: Vec<TTBucket>,
    capacity: usize,
}

impl TranspositionTable {
    // 65536 * 32 * 32 bytes = 64 MB
    pub const DEFAULT_CAPACITY: usize = 65536 * 32;

    pub fn new(capacity: usize) -> Self {
        assert!(
            capacity.is_power_of_two(),
            "Capacity must be a power of two"
        );
        Self {
            buckets: vec![TTBucket::default(); capacity],
            capacity,
        }
    }

    pub fn resize(&mut self, mb_size: usize) {
        let max_bytes = mb_size * 1024 * 1024;
        let bucket_size = size_of::<TTBucket>();
        let max_capacity = max_bytes / bucket_size;

        let capacity = if max_capacity < 1024 {
            1024
        } else {
            1 << max_capacity.ilog2()
        };

        self.capacity = capacity;
        self.buckets = vec![TTBucket::default(); capacity];
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn clear(&mut self) {
        self.buckets.fill(TTBucket::default());
    }


    pub fn hashfull(&self) -> usize {
        let sample_buckets = self.buckets.len().min(1000);
        if sample_buckets == 0 {
            return 0;
        }

        let mut occupied = 0;
        for bucket in &self.buckets[..sample_buckets] {
            occupied += bucket.depth_replaced.is_some() as usize;
            occupied += bucket.always_replaced.is_some() as usize;
        }

        (occupied * 1000) / (sample_buckets * 2)
    }

    pub fn get_entry(
        &self,
        hash: u64,
        alpha: i16,
        beta: i16,
        depth: u8,
        ply: u8,
    ) -> (bool, i16, Option<Move>) {
        let index = (hash as usize) & (self.capacity - 1);
        let bucket = &self.buckets[index];

        let entry = if let Some(e) = bucket.depth_replaced
            && e.hash == hash
        {
            e
        } else if let Some(e) = bucket.always_replaced
            && e.hash == hash
        {
            e
        } else {
            return (false, 0, None);
        };

        if entry.depth < depth {
            return (false, 0, Some(entry.best_move));
        }

        let tt_score = Self::retrieve_score(entry.score, ply as i32);

        match entry.entry_type {
            TranspositionEntryType::Exact => (true, tt_score, Some(entry.best_move)),
            TranspositionEntryType::Alpha => {
                if tt_score <= alpha {
                    (true, tt_score, Some(entry.best_move))
                } else {
                    (false, 0, Some(entry.best_move))
                }
            }
            TranspositionEntryType::Beta => {
                if tt_score >= beta {
                    (true, tt_score, Some(entry.best_move))
                } else {
                    (false, 0, Some(entry.best_move))
                }
            }
        }
    }

    pub fn submit_entry(
        &mut self,
        hash: u64,
        score: i16,
        depth: u8,
        best_move: Move,
        entry_type: TranspositionEntryType,
    ) {
        let index = (hash as usize) & (self.capacity - 1);
        let new_entry = Some(TranspositionTableEntry {
            hash,
            score,
            depth,
            best_move,
            entry_type,
        });

        let bucket = &mut self.buckets[index];
        if let Some(existing) = bucket.depth_replaced {
            if existing.depth >= depth {
                bucket.always_replaced = new_entry;
            } else {
                bucket.always_replaced = bucket.depth_replaced;
                bucket.depth_replaced = new_entry;
            }
        } else {
            bucket.depth_replaced = new_entry;
        }
    }

    pub fn adjust_score(score: i16, ply: i32) -> i16 {
        if !Self::is_close_to_checkmate(score) {
            return score;
        }
        score + if score > 0 { ply as i16 } else { -ply as i16 }
    }

    pub fn retrieve_score(score: i16, ply: i32) -> i16 {
        if !Self::is_close_to_checkmate(score) {
            return score;
        }
        score + if score > 0 { -ply as i16 } else { ply as i16 }
    }

    fn is_close_to_checkmate(score: i16) -> bool {
        (MAX_CENTIPAWN_EVAL as i32 - (score as i32).abs()) <= MAX_PLY as i32
    }
}

#[cfg(test)]
mod tests {
    // TODO: revisit, improve tests for more accurate scenarios
    use super::*;
    use crate::common::move_type::MoveType;
    use crate::common::square::Square;

    #[test]
    fn test_tt_store_retrieve() {
        let mut tt = TranspositionTable::new(1024);
        let hash = 123456789;
        let best_move = Move::new(Square::E2, Square::E4, MoveType::Quiet);

        tt.submit_entry(hash, 100, 5, best_move, TranspositionEntryType::Exact);

        let (found, score, m) = tt.get_entry(hash, -1000, 1000, 5, 0);
        assert!(found);
        assert_eq!(score, 100);
        assert_eq!(m, Some(best_move));
    }

    #[test]
    fn test_tt_depth_priority() {
        let mut tt = TranspositionTable::new(1024);
        let hash = 123456789;
        let m1 = Move::new(Square::E2, Square::E4, MoveType::Quiet);
        let m2 = Move::new(Square::D2, Square::D4, MoveType::Quiet);

        tt.submit_entry(hash, 100, 5, m1, TranspositionEntryType::Exact);
        tt.submit_entry(hash, 200, 3, m2, TranspositionEntryType::Exact); // Should NOT overwrite

        let (_, score, m) = tt.get_entry(hash, -1000, 1000, 1, 0);
        assert_eq!(score, 100);
        assert_eq!(m, Some(m1));

        tt.submit_entry(hash, 300, 10, m2, TranspositionEntryType::Exact); // Should overwrite
        let (_, score, m) = tt.get_entry(hash, -1000, 1000, 1, 0);
        assert_eq!(score, 300);
        assert_eq!(m, Some(m2));
    }

    #[test]
    fn test_tt_score_adjustment() {
        let mate_score = MAX_CENTIPAWN_EVAL - 5;
        let adjusted = TranspositionTable::adjust_score(mate_score, 10);
        assert_eq!(adjusted, mate_score + 10);

        let retrieved = TranspositionTable::retrieve_score(adjusted, 10);
        assert_eq!(retrieved, mate_score);
    }

    #[test]
    fn test_tt_resize() {
        let mut tt = TranspositionTable::new(1024);
        assert_eq!(tt.capacity, 1024);

        tt.resize(1);
        assert_eq!(tt.capacity, 32768);

        tt.resize(64);
        assert_eq!(tt.capacity, 2097152);

        tt.resize(128);
        assert_eq!(tt.capacity, 4194304);
    }

    #[test]
    fn test_tt_hashfull() {
        let mut tt = TranspositionTable::new(1024);
        assert_eq!(tt.hashfull(), 0);

        let mv = Move::new(Square::E2, Square::E4, MoveType::Quiet);
        for i in 0..500u64 {
            tt.submit_entry(i, 10, 5, mv, TranspositionEntryType::Exact);
        }
        // 500 single-slot entries across 1000 sampled buckets (2000 slots) => 250 permille
        assert_eq!(tt.hashfull(), 250);

        // Fill both slots of all 1000 sampled buckets
        for i in 0..1000u64 {
            tt.submit_entry(i, 10, 5, mv, TranspositionEntryType::Exact);
            tt.submit_entry(i, 20, 3, mv, TranspositionEntryType::Exact);
        }
        assert_eq!(tt.hashfull(), 1000);

        tt.clear();
        assert_eq!(tt.hashfull(), 0);
    }
}
