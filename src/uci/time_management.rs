const BASE_DIVISOR: i32 = 18; // SPSA
const SOFT_PCT: i64 = 61; // SPSA
const HARD_PCT: i64 = 308; // SPSA
const HARD_CAP_PCT: i64 = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeAllocation {
    pub soft_ms: i32,
    pub hard_ms: i32,
}

pub fn calculate_move_time(clock: i32, increment: i32, move_overhead: i32, movestogo: i32) -> i32 {
    let max_time = clock.saturating_sub(move_overhead);
    let divisor = if movestogo > 0 {
        movestogo
    } else {
        BASE_DIVISOR
    };
    let move_time = max_time / divisor + increment / 2; // SPSA (unchanged)
    move_time.min(max_time).max(1)
}

pub fn calculate_time_limits(
    clock: i32,
    increment: i32,
    move_overhead: i32,
    movestogo: i32,
) -> TimeAllocation {
    let max_time = clock.saturating_sub(move_overhead);
    let optimum = calculate_move_time(clock, increment, move_overhead, movestogo);

    let hard_cap = if movestogo > 1 {
        ((max_time as i64 * HARD_CAP_PCT) / 100) as i32
    } else {
        max_time
    };
    let hard_ms = ((optimum as i64 * HARD_PCT) / 100)
        .min(hard_cap as i64)
        .max(1) as i32;
    let soft_ms = ((optimum as i64 * SOFT_PCT) / 100)
        .min(hard_ms as i64)
        .max(1) as i32;

    TimeAllocation { soft_ms, hard_ms }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::constants;

    fn assert_manage_time_without_exhausting(starting_time: i32, increment: i32) {
        let max_moves = if increment > 0 { 400 } else { 75 };
        let position_parse_delay = 5;
        let network_delay = 20;
        let engine_cancel_delay = 1;

        let mut remaining_time = starting_time;

        for _move_number in 1..=max_moves {
            let move_time =
                calculate_move_time(remaining_time, increment, constants::BUFFER_TIME as i32, -1);
            assert!(
                move_time >= 1,
                "Allocated time {move_time}ms is less than minimum 1ms"
            );

            remaining_time -=
                move_time + position_parse_delay + network_delay + engine_cancel_delay;
            remaining_time += increment;
            assert!(
                remaining_time > 0,
                "Ran out of time. Remaining: {remaining_time}ms"
            );
        }
    }

    macro_rules! time_case {
        ($name:ident, $starting_time:expr, $increment:expr) => {
            #[test]
            fn $name() {
                assert_manage_time_without_exhausting($starting_time, $increment);
            }
        };
    }

    time_case!(case_180000_2000, 180000, 2000);
    time_case!(case_300000_0, 300000, 0);
    time_case!(case_600000_5000, 600000, 5000);
    time_case!(case_60000_0, 60000, 0);
    time_case!(case_30000_0, 30000, 0);
    time_case!(case_15000_100, 15000, 100);
    time_case!(case_30000_100, 30000, 100);
    time_case!(case_10000_10000, 10000, 10000);
    time_case!(case_5000_20000, 5000, 20000);
    time_case!(case_60000_60000, 60000, 60000);
    time_case!(case_0_10000, 0, 10000);

    #[test]
    fn respects_custom_move_overhead() {
        assert_eq!(calculate_move_time(1000, 0, 50, -1), 52);
        assert_eq!(calculate_move_time(1000, 0, 500, -1), 27);
        assert_eq!(calculate_move_time(1000, 2000, 100, -1), 900);
        assert_eq!(calculate_move_time(1000, 2000, 0, -1), 1000);
        assert_eq!(calculate_move_time(100, 2000, 500, -1), 1);
    }

    #[test]
    fn respects_movestogo() {
        assert_eq!(calculate_move_time(1000, 0, 50, 10), 95);
        assert_eq!(calculate_move_time(1000, 0, 50, 1), 950);
        assert_eq!(calculate_move_time(1000, 200, 50, 10), 195);
        assert_eq!(calculate_move_time(1000, 2000, 50, 1), 950);
        assert_eq!(calculate_move_time(100, 0, 500, 1), 1);
        // Invalid (<= 0) movestogo falls back to default divisor of 18.
        assert_eq!(calculate_move_time(1000, 0, 50, 0), 52);
        assert_eq!(calculate_move_time(1000, 0, 50, -5), 52);
    }

    #[test]
    fn manages_cyclic_movestogo_without_exhausting() {
        let position_parse_delay = 5;
        let network_delay = 20;
        let engine_cancel_delay = 1;
        let mut remaining_time = 60000;

        for moves_left in (1..=40).rev() {
            let move_time =
                calculate_move_time(remaining_time, 0, constants::BUFFER_TIME as i32, moves_left);
            assert!(move_time >= 1);
            remaining_time -=
                move_time + position_parse_delay + network_delay + engine_cancel_delay;
            assert!(
                remaining_time > 0,
                "Ran out of time with {moves_left} moves left. Remaining: {remaining_time}ms"
            );
        }
    }

    #[test]
    fn splits_soft_and_hard_time_limits() {
        assert_eq!(
            calculate_time_limits(10000, 0, 50, -1),
            TimeAllocation {
                soft_ms: 336,
                hard_ms: 1700,
            }
        );
        assert_eq!(
            calculate_time_limits(1000, 2000, 100, -1),
            TimeAllocation {
                soft_ms: 549,
                hard_ms: 900,
            }
        );
        assert_eq!(
            calculate_time_limits(1000, 0, 50, 1),
            TimeAllocation {
                soft_ms: 579,
                hard_ms: 950,
            }
        );
        assert_eq!(
            calculate_time_limits(2000, 0, 50, 2),
            TimeAllocation {
                soft_ms: 594,
                hard_ms: 1560,
            }
        );
        assert_eq!(
            calculate_time_limits(1000, 0, 50, 10),
            TimeAllocation {
                soft_ms: 57,
                hard_ms: 292,
            }
        );
        assert_eq!(
            calculate_time_limits(100, 2000, 500, -1),
            TimeAllocation {
                soft_ms: 1,
                hard_ms: 1,
            }
        );
    }

    #[test]
    fn soft_limit_is_always_within_hard_limit() {
        let cases = [
            (0, 0, 50, -1),
            (50, 0, 50, -1),
            (51, 0, 50, -1),
            (1000, 0, 50, 1),
            (1000, 0, 50, 2),
            (1000, 0, 50, 40),
            (60000, 1000, 50, -1),
            (60000, 1000, 50, 20),
        ];

        for (clock, inc, overhead, movestogo) in cases {
            let alloc = calculate_time_limits(clock, inc, overhead, movestogo);
            let max_time = clock.saturating_sub(overhead).max(1);
            assert!(alloc.soft_ms >= 1);
            assert!(alloc.soft_ms <= alloc.hard_ms);
            assert!(alloc.hard_ms <= max_time);
        }
    }
}
