pub mod cli;
mod commands;
pub mod time_management;

use crate::board::state::BoardState;
use crate::common::constants;
use crate::common::helpers::STARTING_FEN;
use crate::common::moves::Move;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread::Thread;

pub(crate) struct SearchHandle {
    pub cancel: Arc<AtomicBool>,
    thread: Thread,
}

impl SearchHandle {
    pub(crate) fn new(cancel: Arc<AtomicBool>, thread: Thread) -> Self {
        Self { cancel, thread }
    }

    pub(crate) fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
        self.thread.unpark();
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SearchState {
    pub best_move: Move,
}

pub(crate) static SEARCH_STATE: LazyLock<Mutex<SearchState>> = LazyLock::new(|| {
    Mutex::new(SearchState {
        best_move: Move::NO_MOVE,
    })
});

pub fn run(_parameters: &[&str]) {
    let mut client = UciClient::new();
    client.run();
}

pub(crate) struct UciClient {
    pub board: Arc<Mutex<BoardState>>,
    pub debug_mode: Arc<AtomicBool>,
    pub current_search: Option<SearchHandle>,
    pub search_state: Arc<Mutex<crate::search::search_state::SearchState>>,
    pub move_overhead: i32,
    pub is_ready: bool,
}

impl UciClient {
    pub(crate) fn new() -> Self {
        Self {
            board: Arc::new(Mutex::new(BoardState::parse_fen(STARTING_FEN))),
            debug_mode: Arc::new(AtomicBool::new(false)),
            current_search: None,
            search_state: Arc::new(Mutex::new(crate::search::search_state::SearchState::new())),
            move_overhead: constants::BUFFER_TIME as i32,
            is_ready: false,
        }
    }

    fn run(&mut self) {
        self.write_id();

        let stdin = std::io::stdin();
        loop {
            let mut line = String::new();
            match stdin.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {}
                Err(_) => continue,
            }

            let line = line.trim();
            if line.is_empty() {
                continue;
            }

            let parts: Vec<&str> = line.split_whitespace().collect();
            let command = parts[0];
            let parameters = &parts[1..];

            if command == "quit" {
                std::process::exit(0);
            }

            match command {
                "uci" => self.write_id(),
                "isready" => self.run_isready(parameters),
                "position" => self.run_position(parameters),
                "go" => self.run_go(parameters),
                "stop" => self.run_stop(parameters),
                "ucinewgame" => self.run_ucinewgame(parameters),
                "debug" => self.run_debug(parameters),
                "setoption" => self.run_setoption(parameters),
                _ => {}
            }
        }
    }

    fn write_id(&self) {
        cli::write_line(&format!("id name Rudim {}", env!("CARGO_PKG_VERSION")));
        cli::write_line("id author Vishnu B");
        cli::write_line("option name Hash type spin default 64 min 1 max 2048");
        cli::write_line("option name Clear Hash type button");
        cli::write_line("option name Threads type spin default 1 min 1 max 1");
        cli::write_line(&format!(
            "option name Move Overhead type spin default {} min 0 max 5000",
            constants::BUFFER_TIME
        ));
        cli::write_line("uciok");
    }
}

pub(crate) fn format_best_move(move_obj: Move) -> String {
    if move_obj == Move::NO_MOVE {
        return "bestmove 0000".to_string();
    }

    let promotion = move_obj
        .promotion_char()
        .map(|c| c.to_string())
        .unwrap_or_default();
    format!(
        "bestmove {}{}{}",
        move_obj.source(),
        move_obj.target(),
        promotion
    )
}

pub(crate) fn output_best_move(move_obj: Move) {
    cli::write_line(&format_best_move(move_obj));
}

pub(crate) fn get_parameter(name: &str, parameters: &[&str], fallback: i32) -> i32 {
    for i in 0..parameters.len() {
        if parameters[i] == name
            && i + 1 < parameters.len()
            && let Ok(value) = parameters[i + 1].parse::<i32>()
        {
            return value;
        }
    }
    fallback
}

pub(crate) fn has_flag(name: &str, parameters: &[&str]) -> bool {
    parameters.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::move_type::MoveType;
    use crate::common::square::Square;

    #[test]
    fn format_best_move_returns_0000_when_no_move_found() {
        assert_eq!(format_best_move(Move::NO_MOVE), "bestmove 0000");
    }

    #[test]
    fn format_best_move_formats_regular_and_promotion_moves() {
        let regular = Move::new(Square::E2, Square::E4, MoveType::Quiet);
        assert_eq!(format_best_move(regular), "bestmove e2e4");

        let promotion = Move::new(Square::E7, Square::E8, MoveType::QueenPromotion);
        assert_eq!(format_best_move(promotion), "bestmove e7e8q");
    }
}
