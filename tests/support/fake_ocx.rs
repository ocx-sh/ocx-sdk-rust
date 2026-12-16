//! The Windows stand-in for `ocx`: a real executable, because a script cannot be named `ocx.exe` and a running
//! `.cmd` would be interpreted by `cmd.exe`. The tests compile this file once per run with `rustc` and append a
//! configuration to a copy of the result: `key=value` lines, then the length of that text as eight little-endian
//! bytes, then the magic `OCXFAKE1`. The program reads the configuration off its own file, so a copy placed
//! anywhere, such as the cache, still knows what to say.
//!
//! Keys: `doc` the one-line JSON answer to `--format=json version`, `log` a file every call appends its arguments
//! to, `marker` a file every run creates, `mode` what to do (`handshake`, `grandchild-wait`, `grandchild-exit`, `flood-stdout`, `flood-stderr`),
//! `pidfile` where `grandchild-*` records the pid of the process it starts.

use std::io::Write as _;
use std::time::{Duration, Instant};

const MAGIC: &[u8; 8] = b"OCXFAKE1";

fn config() -> Vec<(String, String)> {
    let Ok(bytes) = std::env::current_exe().and_then(std::fs::read) else {
        return Vec::new();
    };
    let Some(split) = bytes.len().checked_sub(MAGIC.len()).filter(|&at| &bytes[at..] == MAGIC) else {
        return Vec::new();
    };
    let Some(start) = split.checked_sub(8) else {
        return Vec::new();
    };
    let length = u64::from_le_bytes(bytes[start..split].try_into().expect("eight bytes")) as usize;
    let Some(text) = start
        .checked_sub(length)
        .and_then(|from| std::str::from_utf8(&bytes[from..start]).ok())
    else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect()
}

fn hold(seconds: u64) {
    let end = Instant::now() + Duration::from_secs(seconds);
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        std::thread::park_timeout(left);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("__hold") {
        hold(60);
        return;
    }
    let config = config();
    let get = |key: &str| {
        config
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    };
    if let Some(log) = get("log") {
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(file, "{}", args.join(" "));
        }
    }
    if let Some(marker) = get("marker") {
        let _ = std::fs::write(marker, "");
    }
    match get("mode").unwrap_or("handshake") {
        mode @ ("grandchild-wait" | "grandchild-exit") => {
            // The grandchild inherits this process's output pipes, so it holds them open as a real child would.
            let exe = std::env::current_exe().expect("the fake's own path");
            let child = std::process::Command::new(exe)
                .arg("__hold")
                .spawn()
                .expect("start the grandchild");
            if let Some(pidfile) = get("pidfile") {
                std::fs::write(pidfile, child.id().to_string()).expect("record the grandchild");
            }
            if mode == "grandchild-wait" {
                hold(60);
            }
        }
        "flood-stdout" => {
            let _ = std::io::stdout().write_all(&[0; 100_000]);
        }
        "flood-stderr" => {
            let _ = std::io::stderr().write_all(&[0; 100_000]);
        }
        _ => {
            if args == ["--format=json", "version"] {
                println!("{}", get("doc").unwrap_or_default());
            } else {
                eprintln!("unexpected call: {}", args.join(" "));
                std::process::exit(64);
            }
        }
    }
}
