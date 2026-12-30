use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn run_rudim(input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rudim"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn rudim");

    child
        .stdin
        .take()
        .expect("failed to open stdin")
        .write_all(input.as_bytes())
        .expect("failed to write stdin");

    let timeout = Duration::from_secs(10);
    let start = Instant::now();
    let status = loop {
        match child.try_wait().expect("failed to poll child process") {
            Some(status) => break status,
            None if start.elapsed() >= timeout => {
                let _ = child.kill();
                panic!("rudim did not exit within {timeout:?} after stdin EOF");
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    };

    let mut stdout = String::new();
    child
        .stdout
        .take()
        .expect("failed to open stdout")
        .read_to_string(&mut stdout)
        .expect("failed to read stdout");

    assert!(status.success(), "rudim exited with status {status}");
    stdout
}

#[test]
fn uci_sent_twice_resends_identification_and_exits_on_eof() {
    let output = run_rudim("uci\nuci\n");

    let uciok_count = output.lines().filter(|l| *l == "uciok").count();
    let id_name_count = output.lines().filter(|l| l.starts_with("id name ")).count();
    let id_author_count = output
        .lines()
        .filter(|l| l.starts_with("id author "))
        .count();
    let hash_option_count = output
        .lines()
        .filter(|l| l.starts_with("option name Hash "))
        .count();
    let clear_hash_option_count = output
        .lines()
        .filter(|l| *l == "option name Clear Hash type button")
        .count();
    let threads_option_count = output
        .lines()
        .filter(|l| l.starts_with("option name Threads "))
        .count();
    let move_overhead_option_count = output
        .lines()
        .filter(|l| l.starts_with("option name Move Overhead "))
        .count();

    assert_eq!(uciok_count, 2, "expected two uciok lines, got:\n{output}");
    assert_eq!(
        id_name_count, 2,
        "expected two id name lines, got:\n{output}"
    );
    assert_eq!(
        id_author_count, 2,
        "expected two id author lines, got:\n{output}"
    );
    assert_eq!(
        hash_option_count, 2,
        "expected two Hash option lines, got:\n{output}"
    );
    assert_eq!(
        clear_hash_option_count, 2,
        "expected two Clear Hash option lines, got:\n{output}"
    );
    assert_eq!(
        threads_option_count, 2,
        "expected two Threads option lines, got:\n{output}"
    );
    assert_eq!(
        move_overhead_option_count, 2,
        "expected two Move Overhead option lines, got:\n{output}"
    );
    assert!(
        !output.contains("Unknown command"),
        "unexpected Unknown command output:\n{output}"
    );
}

#[test]
fn unknown_commands_are_silently_ignored_in_cli_and_uci() {
    let output = run_rudim("boguscli\nuci\nbogusuci arg1 arg2\nisready\n");

    assert!(
        output.trim().starts_with("id name "),
        "expected unknown CLI command to produce no output, got:\n{output}"
    );
    assert!(
        !output.contains("Unknown command"),
        "unexpected Unknown command output:\n{output}"
    );
    assert_eq!(
        output.lines().filter(|l| *l == "uciok").count(),
        1,
        "expected one uciok line, got:\n{output}"
    );
    assert_eq!(
        output.lines().filter(|l| *l == "readyok").count(),
        1,
        "expected one readyok line, got:\n{output}"
    );
}

#[test]
fn go_returns_bestmove_0000_when_no_legal_move_exists() {
    use std::io::{BufRead, BufReader};
    use std::sync::mpsc;

    let mut child = Command::new(env!("CARGO_BIN_EXE_rudim"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn rudim");

    let mut stdin = child.stdin.take().expect("failed to open stdin");
    let stdout = child.stdout.take().expect("failed to open stdout");

    let (tx, rx) = mpsc::channel();
    let reader_handle = std::thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            let line = line.expect("failed to read line from stdout");
            if tx.send(line).is_err() {
                break;
            }
        }
    });

    // Stalemate position: Black to move, no legal moves.
    stdin
        .write_all(b"uci\nposition fen 7k/5Q2/6K1/8/8/8/8/8 b - - 0 1\ngo depth 1\n")
        .expect("failed to write stalemate scenario");
    stdin.flush().expect("failed to flush stdin");

    let stalemate_bestmove = wait_for_bestmove(&rx, Duration::from_secs(10));
    assert_eq!(stalemate_bestmove, "bestmove 0000");

    // Checkmate position: Black to move, no legal moves.
    stdin
        .write_all(b"position fen 7k/6Q1/6K1/8/8/8/8/8 b - - 0 1\ngo depth 1\n")
        .expect("failed to write checkmate scenario");
    stdin.flush().expect("failed to flush stdin");

    let checkmate_bestmove = wait_for_bestmove(&rx, Duration::from_secs(10));
    assert_eq!(checkmate_bestmove, "bestmove 0000");

    drop(stdin);
    let _ = reader_handle.join();
    let status = child.wait().expect("failed to wait for child");
    assert!(status.success(), "rudim exited with status {status}");
}

fn wait_for_bestmove(rx: &std::sync::mpsc::Receiver<String>, timeout: Duration) -> String {
    let deadline = Instant::now() + timeout;
    let mut output = Vec::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            panic!(
                "timed out waiting for bestmove; received output:\n{}",
                output.join("\n")
            );
        }
        match rx.recv_timeout(remaining) {
            Ok(line) => {
                if line.starts_with("bestmove ") {
                    return line;
                }
                output.push(line);
            }
            Err(err) => {
                panic!(
                    "stopped waiting for bestmove ({err}); received output:\n{}",
                    output.join("\n")
                );
            }
        }
    }
}
