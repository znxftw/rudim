use crate::uci::{UciClient, cli};

impl UciClient {
    pub(crate) fn run_setoption(&mut self, parameters: &[&str]) {
        let mut name = String::new();
        let mut value = String::new();

        let mut i = 0;
        while i < parameters.len() {
            if parameters[i].eq_ignore_ascii_case("name") && i + 1 < parameters.len() {
                let mut name_parts = Vec::new();
                i += 1;
                while i < parameters.len() && !parameters[i].eq_ignore_ascii_case("value") {
                    name_parts.push(parameters[i]);
                    i += 1;
                }
                name = name_parts.join(" ");
                continue;
            }
            if parameters[i].eq_ignore_ascii_case("value") && i + 1 < parameters.len() {
                value = parameters[i + 1..].join(" ");
                break;
            }
            i += 1;
        }

        if name.eq_ignore_ascii_case("Hash")
            && let Ok(mb_size) = value.parse::<usize>()
        {
            let mb_size = mb_size.clamp(1, 2048);
            if let Ok(mut state) = self.search_state.try_lock() {
                state.tt.resize(mb_size);
            }
            // else, as per UCI specs, we should just ignore it (e.g. attempt to resize mid-search)
        } else if name.eq_ignore_ascii_case("Clear Hash") {
            if let Ok(mut state) = self.search_state.try_lock() {
                state.tt.clear();
            }
            // else, as per UCI specs, ignore mid-search clears
        } else if name.eq_ignore_ascii_case("Threads")
            && let Ok(threads) = value.parse::<i32>()
            && threads != 1
        {
            cli::write_line(&format!(
                "info string Threads value {threads} is not supported; using 1"
            ));
        } else if name.eq_ignore_ascii_case("Move Overhead")
            && let Ok(overhead) = value.parse::<i32>()
        {
            self.move_overhead = overhead.clamp(0, 5000);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_resize_transposition_table() {
        let mut uci_client = UciClient::new();

        {
            let state = uci_client.search_state.lock().unwrap();
            assert_eq!(state.tt.capacity(), 2097152); // 64MB
        }

        uci_client.run_setoption(&["name", "Hash", "value", "128"]);

        {
            let state = uci_client.search_state.lock().unwrap();
            assert_eq!(state.tt.capacity(), 4194304); // 128MB
        }

        uci_client.run_setoption(&["name", "hash", "value", "1"]);

        {
            let state = uci_client.search_state.lock().unwrap();
            assert_eq!(state.tt.capacity(), 32768); // 1MB
        }
    }

    #[test]
    fn should_accept_threads_option_without_changing_hash() {
        let mut uci_client = UciClient::new();
        let initial_capacity = uci_client.search_state.lock().unwrap().tt.capacity();

        uci_client.run_setoption(&["name", "Threads", "value", "1"]);
        uci_client.run_setoption(&["name", "threads", "value", "4"]);
        uci_client.run_setoption(&["name", "THREADS", "value", "0"]);
        uci_client.run_setoption(&["name", "Threads", "value", "-1"]);
        uci_client.run_setoption(&["name", "Threads", "value", "invalid"]);

        assert_eq!(
            uci_client.search_state.lock().unwrap().tt.capacity(),
            initial_capacity
        );
    }

    #[test]
    fn should_clear_transposition_table() {
        use crate::common::move_type::MoveType;
        use crate::common::moves::Move;
        use crate::common::square::Square;
        use crate::common::tt::TranspositionEntryType;

        let mut uci_client = UciClient::new();
        let hash = 0xDEAD_BEEF_CAFE_BABEu64;
        let best_move = Move::new(Square::E2, Square::E4, MoveType::Quiet);

        {
            let mut state = uci_client.search_state.lock().unwrap();
            state
                .tt
                .submit_entry(hash, 42, 5, best_move, TranspositionEntryType::Exact);
            let (found, score, mv) = state.tt.get_entry(hash, -1000, 1000, 5, 0);
            assert!(found);
            assert_eq!(score, 42);
            assert_eq!(mv, Some(best_move));
        }

        uci_client.run_setoption(&["name", "Clear", "Hash"]);

        {
            let state = uci_client.search_state.lock().unwrap();
            let (found, _, mv) = state.tt.get_entry(hash, -1000, 1000, 1, 0);
            assert!(!found);
            assert_eq!(mv, None);
        }

        // Case-insensitive handling
        uci_client.search_state.lock().unwrap().tt.submit_entry(
            hash,
            99,
            5,
            best_move,
            TranspositionEntryType::Exact,
        );

        uci_client.run_setoption(&["name", "clear", "hash"]);

        let state = uci_client.search_state.lock().unwrap();
        let (found, _, mv) = state.tt.get_entry(hash, -1000, 1000, 1, 0);
        assert!(!found);
        assert_eq!(mv, None);
    }

    #[test]
    fn should_set_and_clamp_move_overhead() {
        let mut uci_client = UciClient::new();
        assert_eq!(uci_client.move_overhead, 50);

        uci_client.run_setoption(&["name", "Move", "Overhead", "value", "120"]);
        assert_eq!(uci_client.move_overhead, 120);

        uci_client.run_setoption(&["name", "move", "overhead", "value", "-10"]);
        assert_eq!(uci_client.move_overhead, 0);

        uci_client.run_setoption(&["name", "Move", "Overhead", "value", "9999"]);
        assert_eq!(uci_client.move_overhead, 5000);

        uci_client.run_setoption(&["name", "Move", "Overhead", "value", "invalid"]);
        assert_eq!(uci_client.move_overhead, 5000);
    }
}
