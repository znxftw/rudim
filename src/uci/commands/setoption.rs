use crate::search::params;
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
        } else if let Ok(param_value) = value.parse::<i32>() {
            params::set_by_name(&name, param_value);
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
    fn should_update_tunable_search_params() {
        let _guard = params::lock_for_test();
        let mut uci_client = UciClient::new();

        uci_client.run_setoption(&["name", "LmrBase", "value", "80"]);
        uci_client.run_setoption(&["name", "LmrDiv", "value", "240"]);
        uci_client.run_setoption(&["name", "RfpMargin", "value", "120"]);
        uci_client.run_setoption(&["name", "FpMargin", "value", "180"]);
        uci_client.run_setoption(&["name", "LmpBase", "value", "5"]);

        assert_eq!(params::LMR_BASE.get(), 80);
        assert_eq!(params::LMR_DIV.get(), 240);
        assert_eq!(params::RFP_MARGIN.get(), 120);
        assert_eq!(params::FP_MARGIN.get(), 180);
        assert_eq!(params::LMP_BASE.get(), 5);
    }

    #[test]
    fn should_handle_case_insensitive_tunable_search_params() {
        let _guard = params::lock_for_test();
        let mut uci_client = UciClient::new();

        uci_client.run_setoption(&["name", "lmrbase", "value", "65"]);
        uci_client.run_setoption(&["name", "LMRDIV", "value", "210"]);
        uci_client.run_setoption(&["name", "rfpMargin", "value", "95"]);
        uci_client.run_setoption(&["name", "FPMARGIN", "value", "200"]);
        uci_client.run_setoption(&["name", "lMpBaSe", "value", "6"]);

        assert_eq!(params::LMR_BASE.get(), 65);
        assert_eq!(params::LMR_DIV.get(), 210);
        assert_eq!(params::RFP_MARGIN.get(), 95);
        assert_eq!(params::FP_MARGIN.get(), 200);
        assert_eq!(params::LMP_BASE.get(), 6);
    }

    #[test]
    fn should_clamp_out_of_range_tunable_search_params() {
        let _guard = params::lock_for_test();
        let mut uci_client = UciClient::new();

        uci_client.run_setoption(&["name", "LmrBase", "value", "-10"]);
        assert_eq!(params::LMR_BASE.get(), 0);
        uci_client.run_setoption(&["name", "LmrBase", "value", "999"]);
        assert_eq!(params::LMR_BASE.get(), 150);

        uci_client.run_setoption(&["name", "LmrDiv", "value", "50"]);
        assert_eq!(params::LMR_DIV.get(), 100);
        uci_client.run_setoption(&["name", "LmrDiv", "value", "500"]);
        assert_eq!(params::LMR_DIV.get(), 350);

        uci_client.run_setoption(&["name", "RfpMargin", "value", "0"]);
        assert_eq!(params::RFP_MARGIN.get(), 40);
        uci_client.run_setoption(&["name", "RfpMargin", "value", "400"]);
        assert_eq!(params::RFP_MARGIN.get(), 250);

        uci_client.run_setoption(&["name", "FpMargin", "value", "-5"]);
        assert_eq!(params::FP_MARGIN.get(), 40);
        uci_client.run_setoption(&["name", "FpMargin", "value", "300"]);
        assert_eq!(params::FP_MARGIN.get(), 250);

        uci_client.run_setoption(&["name", "LmpBase", "value", "0"]);
        assert_eq!(params::LMP_BASE.get(), 1);
        uci_client.run_setoption(&["name", "LmpBase", "value", "20"]);
        assert_eq!(params::LMP_BASE.get(), 8);
    }

    #[test]
    fn should_ignore_invalid_and_unknown_tunable_search_params() {
        let _guard = params::lock_for_test();
        let mut uci_client = UciClient::new();

        uci_client.run_setoption(&["name", "LmrBase", "value", "abc"]);
        uci_client.run_setoption(&["name", "LmrDiv", "value", "195.5"]);
        uci_client.run_setoption(&["name", "RfpMargin", "value"]);
        uci_client.run_setoption(&["name", "FpMargin"]);
        uci_client.run_setoption(&["name", "LmpBase", "value", "99999999999999"]);
        uci_client.run_setoption(&["name", "UnknownParam", "value", "42"]);

        assert_eq!(params::LMR_BASE.get(), 50);
        assert_eq!(params::LMR_DIV.get(), 195);
        assert_eq!(params::RFP_MARGIN.get(), 150);
        assert_eq!(params::FP_MARGIN.get(), 150);
        assert_eq!(params::LMP_BASE.get(), 3);
    }
}
