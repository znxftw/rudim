use crate::common::constants;
use crate::common::moves::Move;
use crate::common::side::Side;
use crate::search::search_state::TimeLimits;
use crate::uci::time_management::TimeAllocation;
use crate::uci::{
    SEARCH_STATE, SearchHandle, UciClient, get_parameter, has_flag, output_best_move,
    time_management,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

impl UciClient {
    pub(crate) fn run_go(&mut self, parameters: &[&str]) {
        if let Some(search) = &self.current_search {
            search.cancel();
        }

        let cancel_token = Arc::new(AtomicBool::new(false));

        {
            let mut state = SEARCH_STATE.lock().unwrap();
            state.best_move = Move::NO_MOVE;
        }

        let depth = get_parameter("depth", parameters, 8) as u8;
        let winc = get_parameter("winc", parameters, -1);
        let binc = get_parameter("binc", parameters, -1);
        let wtime = get_parameter("wtime", parameters, -1);
        let btime = get_parameter("btime", parameters, -1);
        let movestogo = get_parameter("movestogo", parameters, -1);
        let movetime = get_parameter("movetime", parameters, -1);
        let infinite = has_flag("infinite", parameters);

        let (clock, increment) = {
            let board = self.board.lock().unwrap();
            if board.side_to_move == Side::White {
                (wtime, winc)
            } else {
                (btime, binc)
            }
        };

        let (time_allocation, search_depth) = resolve_search_limits(
            infinite,
            movetime,
            clock,
            increment,
            movestogo,
            depth,
            self.move_overhead,
        );

        let board = Arc::clone(&self.board);
        let cancel_for_search = Arc::clone(&cancel_token);
        let search_state = Arc::clone(&self.search_state);
        let time_limits = time_allocation.map(|alloc| {
            let now = Instant::now();
            if movetime == -1 {
                TimeLimits::new(
                    now,
                    Duration::from_millis(alloc.soft_ms.max(0) as u64),
                    Duration::from_millis(alloc.hard_ms.max(0) as u64),
                )
            } else {
                TimeLimits::new_fixed(now, Duration::from_millis(alloc.hard_ms.max(0) as u64))
            }
        });

        let handle = thread::spawn(move || {
            let best_move = {
                let mut board = board.lock().unwrap();
                let mut search_state_guard = search_state.lock().unwrap();
                search_state_guard.time_limits = time_limits;
                board.find_best_move(
                    search_depth,
                    &cancel_for_search,
                    true,
                    &mut search_state_guard,
                )
            };

            if infinite {
                while !cancel_for_search.load(Ordering::Acquire) {
                    thread::park();
                }
            }

            {
                let mut state = SEARCH_STATE.lock().unwrap();
                state.best_move = best_move;
            }

            output_best_move(best_move);
        });

        self.current_search = Some(SearchHandle::new(cancel_token, handle.thread().clone()));
    }
}

fn resolve_search_limits(
    infinite: bool,
    movetime: i32,
    clock: i32,
    increment: i32,
    movestogo: i32,
    depth: u8,
    move_overhead: i32,
) -> (Option<TimeAllocation>, u8) {
    let time_allocation = if infinite {
        None
    } else if movetime == -1 {
        if clock == -1 {
            None
        } else {
            Some(time_management::calculate_time_limits(
                clock,
                increment,
                move_overhead,
                movestogo,
            ))
        }
    } else {
        Some(TimeAllocation {
            soft_ms: movetime,
            hard_ms: movetime,
        })
    };

    let search_depth = if infinite || time_allocation.is_some() {
        constants::MAX_SEARCH_DEPTH
    } else {
        depth
    };

    (time_allocation, search_depth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::square::Square;

    #[test]
    fn resolve_limits_for_infinite_ignores_time_and_uses_max_depth() {
        assert_eq!(
            resolve_search_limits(true, -1, -1, -1, -1, 8, 50),
            (None, constants::MAX_SEARCH_DEPTH)
        );
        assert_eq!(
            resolve_search_limits(true, 1000, 60000, 1000, 10, 4, 50),
            (None, constants::MAX_SEARCH_DEPTH)
        );
    }

    #[test]
    fn resolve_limits_for_non_infinite_modes() {
        assert_eq!(
            resolve_search_limits(false, -1, -1, -1, -1, 6, 50),
            (None, 6)
        );
        assert_eq!(
            resolve_search_limits(false, -1, -1, -1, 10, 6, 50),
            (None, 6)
        );
        assert_eq!(
            resolve_search_limits(false, 500, -1, -1, 10, 6, 50),
            (
                Some(TimeAllocation {
                    soft_ms: 500,
                    hard_ms: 500,
                }),
                constants::MAX_SEARCH_DEPTH
            )
        );
        assert_eq!(
            resolve_search_limits(false, -1, 60000, 1000, -1, 6, 50),
            (
                Some(time_management::calculate_time_limits(60000, 1000, 50, -1)),
                constants::MAX_SEARCH_DEPTH
            )
        );
        assert_eq!(
            resolve_search_limits(false, -1, 1000, 2000, -1, 6, 200),
            (
                Some(TimeAllocation {
                    soft_ms: 488,
                    hard_ms: 800,
                }),
                constants::MAX_SEARCH_DEPTH
            )
        );
        assert_eq!(
            resolve_search_limits(false, -1, 1000, 0, 10, 6, 50),
            (
                Some(TimeAllocation {
                    soft_ms: 57,
                    hard_ms: 292,
                }),
                constants::MAX_SEARCH_DEPTH
            )
        );
    }

    #[test]
    fn should_search_until_stopped_on_go_infinite() {
        let mut uci_client = UciClient::new();
        uci_client.run_position(&["fen", "7k/5Q2/6K1/8/8/8/8/8", "w", "-", "-", "0", "1"]);

        uci_client.run_go(&["infinite"]);
        let cancel = Arc::clone(&uci_client.current_search.as_ref().unwrap().cancel);
        assert!(!cancel.load(Ordering::Relaxed));

        thread::sleep(Duration::from_millis(100));
        assert_eq!(SEARCH_STATE.lock().unwrap().best_move, Move::NO_MOVE);

        uci_client.run_stop(&[]);
        assert!(cancel.load(Ordering::Relaxed));

        let mut completed = false;
        for _ in 0..500 {
            if SEARCH_STATE.lock().unwrap().best_move != Move::NO_MOVE {
                completed = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }

        assert!(completed, "infinite search did not terminate after stop");
        let best_move = SEARCH_STATE.lock().unwrap().best_move;
        assert_eq!(best_move.source(), Square::F7);
        assert!(
            matches!(
                best_move.target(),
                Square::E8 | Square::F8 | Square::G7 | Square::H7
            ),
            "expected a mate-in-1 move, got {best_move:?}"
        );
    }
}
