//! The crate as a dependent sees it: only what the root exports, built with `new` and the `with_*` setters.
//! If this file compiles, a caller can write the same code. `src/surface.rs` holds the doctests for what a caller
//! cannot write.

#![expect(
    clippy::expect_used,
    reason = "helpers outside `#[test]` fns, where `allow-expect-in-tests` does not reach"
)]

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use ocx_sdk::env::{self, EnvName, EnvPattern};
use ocx_sdk::{
    CancelToken, CiChoice, EnvArgs, Error, GlobalOptions, LazyModeChoice, Limits, Ocx, PackagePullArgs, VersionArgs,
    contract,
};

#[test]
fn required_arguments_go_into_new_and_optional_ones_into_setters() {
    let args = PackagePullArgs::new(["cmake:3.28", "ninja:1.12"])
        .with_platform("linux/amd64")
        .with_verify(false);
    let same = PackagePullArgs::new(vec!["cmake:3.28".to_owned(), "ninja:1.12".to_owned()])
        .with_verify(false)
        .with_platform("linux/amd64");
    // Setters commute and the value compares: argument structs derive `PartialEq`.
    assert_eq!(args, same);
    assert_ne!(args, PackagePullArgs::new(["cmake:3.28"]));
}

#[test]
fn a_command_without_required_arguments_starts_from_new() {
    assert_eq!(VersionArgs::new(), VersionArgs::default());
    assert_ne!(VersionArgs::new(), VersionArgs::new().with_verbose(true));
}

#[test]
fn a_list_argument_takes_any_iterator_of_strings() {
    let from_array = EnvArgs::new().with_groups(["lint", "test"]).with_env(["CI=1"]);
    let from_vec = EnvArgs::new()
        .with_groups(vec!["lint".to_owned(), "test".to_owned()])
        .with_env(vec!["CI=1".to_owned()]);
    assert_eq!(from_array, from_vec);
    assert_ne!(from_array, EnvArgs::new().with_groups(["lint"]));
}

#[test]
fn a_flag_pair_a_choice_and_a_bare_flag_are_typed_setters() {
    // A pair is one optional boolean: unset, `--verify` and `--no-verify` are three different values.
    let unset = PackagePullArgs::new(["cmake:3.28"]);
    let on = unset.clone().with_verify(true);
    let off = unset.clone().with_verify(false);
    assert_ne!(unset, on);
    assert_ne!(unset, off);
    assert_ne!(on, off);

    let lazy = EnvArgs::new().with_lazy_mode(LazyModeChoice::Never);
    assert_ne!(lazy, EnvArgs::new().with_lazy_mode(LazyModeChoice::Always));

    // `--ci` alone differs from no `--ci`, and the last call wins.
    let bare = EnvArgs::new().with_ci_bare();
    let github = EnvArgs::new().with_ci(CiChoice::Github);
    assert_ne!(bare, EnvArgs::new());
    assert_ne!(bare, github);
    assert_eq!(bare.clone().with_ci(CiChoice::Github), github);
    assert_eq!(github.with_ci_bare(), bare);
}

#[test]
fn global_options_build_the_same_way() {
    let options = GlobalOptions::default().with_offline(true).with_jobs(2);
    assert_ne!(options, GlobalOptions::default());
}

#[test]
fn limits_carry_a_timeout_that_is_set_by_assignment() {
    let mut limits = Limits::default();
    assert_eq!(limits.timeout, None, "no deadline unless the caller sets one");
    limits.timeout = Some(Duration::from_secs(30));
    let ocx = Ocx::new(std::env::current_exe().expect("the test binary path"));
    // A binary that is not `ocx` is still accepted: the handshake runs on the first call, not here.
    assert!(ocx.is_ok_and(|ocx| format!("{:?}", ocx.with_limits(limits)).contains("30")));
}

#[test]
fn environment_names_come_from_constants_and_patterns() {
    let offline: EnvName = env::OCX_OFFLINE;
    assert_eq!(offline.as_str(), "OCX_OFFLINE");
    assert_eq!(offline.to_string(), "OCX_OFFLINE");
    let token: EnvName = env::OCX_AUTH_REGISTRY_TOKEN.fill("docker_io");
    assert_eq!(token.as_str(), "OCX_AUTH_docker_io_TOKEN");
    let pattern: EnvPattern = env::OCX_AUTH_REGISTRY_TOKEN;
    assert_eq!(pattern.pattern(), "OCX_AUTH_{REGISTRY}_TOKEN");
    assert!(env::PUBLIC.iter().any(|variable| variable.name == pattern.pattern()));
}

#[test]
fn the_command_traits_are_readable_constants() {
    assert!(contract::PASSTHROUGH.contains(&"exec"));
    assert!(contract::MUTATING.contains(&"package push"));
    for command in contract::PASSTHROUGH.iter().chain(contract::MUTATING) {
        assert!(
            contract::COMMANDS.iter().any(|(known, _)| known == command),
            "`{command}` is a command of the contract"
        );
    }
}

/// Every `pub enum` of `file` below `src/`, with whether the line above it is `#[non_exhaustive]`.
fn enums(file: &str) -> Vec<(String, bool)> {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(file)).expect(file);
    let lines: Vec<_> = text.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let name = line.strip_prefix("pub enum ")?.split(['<', ' ']).next()?;
            let open = index.checked_sub(1).and_then(|above| lines.get(above)) == Some(&"#[non_exhaustive]");
            Some((name.to_owned(), open))
        })
        .collect()
}

#[test]
fn every_public_enum_is_non_exhaustive() {
    let mut all = Vec::new();
    for file in [
        "generated/commands.rs",
        "generated/types.rs",
        "generated/runtime.rs",
        "bootstrap/error.rs",
        "bootstrap/found.rs",
        "bootstrap/options.rs",
    ] {
        all.extend(
            enums(file)
                .into_iter()
                .map(|(name, open)| (format!("{file}: {name}"), open)),
        );
    }
    assert!(all.len() > 50, "the scan found only {} enums", all.len());
    let closed: Vec<_> = all.iter().filter(|(_, open)| !open).map(|(name, _)| name).collect();
    assert!(closed.is_empty(), "closed public enums: {closed:?}");
}

#[test]
fn the_root_has_one_public_path_per_item() {
    let names = root_names();
    for private in ["commands", "runtime", "spawn", "wire", "exit"] {
        assert!(!names.contains(private), "`{private}` is a public name of the root");
    }
    for namespace in ["contract", "env", "types"] {
        assert!(
            names.contains(namespace),
            "`{namespace}` is not a public module of the root"
        );
    }
    for item in [
        "Ocx",
        "Error",
        "Outcome",
        "Limits",
        "CancelToken",
        "Handshake",
        "Raw",
        "Secret",
        "Unknowns",
    ] {
        assert!(names.contains(item), "`{item}` is not at the root");
    }
}

/// Every name the generated root declares: its modules, its `pub use` lists and the public items of each glob
/// re-exported module.
fn root_names() -> BTreeSet<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/generated");
    let root = std::fs::read_to_string(dir.join("lib.rs")).expect("src/generated/lib.rs");
    let mut names = BTreeSet::new();
    for line in root.lines().map(str::trim) {
        if let Some(module) = line.strip_prefix("pub mod ") {
            names.insert(module.trim_end_matches(';').to_owned());
        } else if let Some(uses) = line.strip_prefix("pub use ").and_then(|rest| rest.strip_suffix(';')) {
            let (module, tail) = uses.split_once("::").expect("a `pub use` path");
            if tail == "*" {
                let source =
                    std::fs::read_to_string(dir.join(format!("{module}.rs"))).expect("a glob re-exported module");
                for item in source.lines().filter_map(|line| line.strip_prefix("pub ")) {
                    let mut words = item.split_whitespace();
                    if matches!(
                        words.next(),
                        Some("struct" | "enum" | "fn" | "const" | "static" | "type" | "trait")
                    ) && let Some(name) = words.next()
                    {
                        names.insert(name.split(['<', '(', ':', ';']).next().unwrap_or(name).to_owned());
                    }
                }
            } else {
                for name in tail.trim_matches(['{', '}']).split(',') {
                    names.insert(name.trim().rsplit(" as ").next().unwrap_or("").to_owned());
                }
            }
        }
    }
    names.remove("");
    names
}

#[test]
fn root_names_are_disjoint_from_hand_modules() {
    let names = root_names();
    assert!(
        names.contains("Ocx") && names.contains("PackagePullArgs") && names.contains("contract"),
        "the scan read the generated root: {names:?}"
    );
    for hand in ["session", "retry", "bootstrap"] {
        assert!(
            !names.contains(hand),
            "the generated root declares `{hand}`, a hand-written module"
        );
    }
}

#[cfg(unix)]
mod child_tree {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::process::Command;
    use std::time::Instant;

    /// Whether `pid` is still a live process; a zombie awaiting its reaper counts as gone.
    fn alive(pid: &str) -> bool {
        let out = Command::new("ps")
            .args(["-o", "stat=", "-p", pid])
            .output()
            .expect("ps runs");
        let state = String::from_utf8_lossy(&out.stdout);
        let state = state.trim();
        !state.is_empty() && !state.starts_with('Z')
    }

    /// An executable `ocx` stand-in in `dir` running `body`.
    fn shim(dir: &Path, body: &str) -> PathBuf {
        let path = dir.join("ocx");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write the shim");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod the shim");
        path
    }

    /// A shim that starts a sleeping grandchild holding its stdout, records the pid, then runs `after`.
    fn grandchild_shim(dir: &Path, after: &str) -> (PathBuf, PathBuf) {
        let pidfile = dir.join("grandchild.pid");
        let path = shim(dir, &format!("sleep 60 &\necho $! > '{}'\n{after}", pidfile.display()));
        (path, pidfile)
    }

    fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done() && Instant::now() < deadline {
            std::thread::park_timeout(Duration::from_millis(50));
        }
        assert!(done(), "{what}");
    }

    fn assert_gone(pidfile: &Path) {
        let pid = std::fs::read_to_string(pidfile).expect("the shim recorded its grandchild");
        let pid = pid.trim();
        wait_until(&format!("grandchild {pid} outlived the call"), || !alive(pid));
    }

    fn limits(grace_ms: u64) -> Limits {
        let mut limits = Limits::default();
        limits.cancel_grace = Duration::from_millis(grace_ms);
        limits
    }

    #[test]
    fn timeout_kills_the_process_tree() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let (shim, pidfile) = grandchild_shim(dir.path(), "wait");

        // A loaded machine can delay the shell past a short deadline before it records the pid: widen the deadline
        // and retry until a call that timed out also left a pid behind.
        let mut recorded = false;
        for timeout in [
            Duration::from_millis(100),
            Duration::from_millis(500),
            Duration::from_millis(2000),
        ] {
            let mut limits = limits(200);
            limits.timeout = Some(timeout);
            let ocx = Ocx::new(&shim).expect("the shim is a file").with_limits(limits);
            let started = Instant::now();
            let result = ocx.version(&VersionArgs::new());
            assert!(
                matches!(result, Err(Error::TimedOut { timeout: reported, .. }) if reported == timeout),
                "expected TimedOut({timeout:?}), got {result:?}"
            );
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "the call outlived its deadline by far"
            );
            if pidfile.exists() {
                recorded = true;
                break;
            }
        }
        assert!(recorded, "the shim never recorded its grandchild");
        assert_gone(&pidfile);
    }

    #[test]
    fn a_grandchild_holding_stdout_after_a_clean_exit_ends_the_call_within_the_bound() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let (shim, pidfile) = grandchild_shim(dir.path(), "exit 0");
        let ocx = Ocx::new(&shim).expect("the shim is a file").with_limits(limits(200));
        let started = Instant::now();
        let result = ocx.version(&VersionArgs::new());
        let elapsed = started.elapsed();
        assert!(
            matches!(&result, Err(Error::Spawn(error)) if error.kind() == std::io::ErrorKind::TimedOut),
            "expected the open output to be reported, got {result:?}"
        );
        assert!(
            elapsed < Duration::from_secs(5),
            "the call waited {elapsed:?} for a pipe the grandchild held"
        );
        assert_gone(&pidfile);
    }

    #[test]
    fn cancel_ends_the_call_and_the_process_tree() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let (shim, pidfile) = grandchild_shim(dir.path(), "wait");
        let token = CancelToken::new();
        let ocx = Ocx::new(&shim)
            .expect("the shim is a file")
            .with_limits(limits(200))
            .with_cancel(token.clone());
        let watcher = std::thread::spawn({
            let pidfile = pidfile.clone();
            move || {
                wait_until("the shim never recorded its grandchild", || pidfile.exists());
                token.cancel();
            }
        });
        let started = Instant::now();
        let result = ocx.version(&VersionArgs::new());
        watcher.join().expect("the watcher finished");
        assert!(
            matches!(result, Err(Error::Cancelled)),
            "expected Cancelled, got {result:?}"
        );
        assert!(started.elapsed() < Duration::from_secs(10), "the cancel was not prompt");
        assert_gone(&pidfile);
    }

    #[test]
    fn an_unbounded_cancel_grace_does_not_overflow_the_deadline_arithmetic() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let shim = shim(dir.path(), "exec sleep 60");
        let mut limits = Limits::default();
        limits.cancel_grace = Duration::MAX;
        limits.timeout = Some(Duration::from_millis(200));
        let ocx = Ocx::new(&shim).expect("the shim is a file").with_limits(limits);
        let started = Instant::now();
        let result = ocx.version(&VersionArgs::new());
        assert!(
            matches!(result, Err(Error::TimedOut { .. })),
            "expected TimedOut, got {result:?}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the call outlived its deadline by far"
        );
    }

    #[test]
    fn output_past_the_limit_is_an_error_naming_the_stream_and_the_limit() {
        for (stream, redirect) in [("stdout", ""), ("stderr", ">&2")] {
            let dir = tempfile::tempdir().expect("a temp dir");
            let shim = shim(dir.path(), &format!("head -c 100000 /dev/zero {redirect}"));
            let mut limits = Limits::default();
            limits.max_stdout = 1000;
            limits.max_stderr = 1000;
            let ocx = Ocx::new(&shim).expect("the shim is a file").with_limits(limits);
            let result = ocx.version(&VersionArgs::new());
            assert!(
                matches!(&result, Err(Error::OutputTooLarge { stream: reported, limit: 1000, .. }) if *reported == stream),
                "expected OutputTooLarge on {stream}, got {result:?}"
            );
            let text = result.expect_err("the call failed").to_string();
            assert!(text.contains(stream) && text.contains("1000"), "{text}");
        }
    }
}

#[cfg(windows)]
#[path = "support/fake.rs"]
mod fake;

/// The process-tree tests on Windows, where the call leads a Job Object. The `ocx` stand-in is the compiled fake of
/// `tests/support/fake_ocx.rs`, since a script cannot be named `ocx.exe`.
#[cfg(windows)]
mod child_tree_windows {
    use super::fake;
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;
    use std::time::Instant;

    /// Whether `pid` is still a live process, from `tasklist`, which prints its image in quotes with the pid.
    fn alive(pid: &str) -> bool {
        let out = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
            .output()
            .expect("tasklist runs");
        String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
    }

    /// A fake `ocx` in `dir` running `mode`, with the pid of its grandchild recorded in the returned file.
    fn shim(dir: &Path, mode: &str) -> (PathBuf, PathBuf) {
        let (path, pidfile) = (dir.join("ocx.exe"), dir.join("grandchild.pid"));
        fake::write(&path, &[("mode", mode), ("pidfile", &pidfile.display().to_string())]);
        (path, pidfile)
    }

    fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done() && Instant::now() < deadline {
            std::thread::park_timeout(Duration::from_millis(50));
        }
        assert!(done(), "{what}");
    }

    fn assert_gone(pidfile: &Path) {
        let pid = std::fs::read_to_string(pidfile).expect("the fake recorded its grandchild");
        let pid = pid.trim();
        wait_until(&format!("grandchild {pid} outlived the call"), || !alive(pid));
    }

    fn limits(grace_ms: u64) -> Limits {
        let mut limits = Limits::default();
        limits.cancel_grace = Duration::from_millis(grace_ms);
        limits
    }

    #[test]
    fn timeout_kills_the_process_tree() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let (shim, pidfile) = shim(dir.path(), "grandchild-wait");

        // Starting a process takes longer here than a short deadline: widen it until a call that timed out also left
        // a pid behind.
        let mut recorded = false;
        for timeout in [
            Duration::from_millis(500),
            Duration::from_millis(2000),
            Duration::from_millis(5000),
        ] {
            let mut limits = limits(200);
            limits.timeout = Some(timeout);
            let ocx = Ocx::new(&shim).expect("the fake is a file").with_limits(limits);
            let started = Instant::now();
            let result = ocx.version(&VersionArgs::new());
            assert!(
                matches!(result, Err(Error::TimedOut { timeout: reported, .. }) if reported == timeout),
                "expected TimedOut({timeout:?}), got {result:?}"
            );
            assert!(
                started.elapsed() < Duration::from_secs(15),
                "the call outlived its deadline by far"
            );
            if pidfile.exists() {
                recorded = true;
                break;
            }
        }
        assert!(recorded, "the fake never recorded its grandchild");
        assert_gone(&pidfile);
    }

    #[test]
    fn a_grandchild_holding_stdout_after_a_clean_exit_ends_the_call_within_the_bound() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let (shim, pidfile) = shim(dir.path(), "grandchild-exit");
        let ocx = Ocx::new(&shim).expect("the fake is a file").with_limits(limits(200));
        let started = Instant::now();
        let result = ocx.version(&VersionArgs::new());
        let elapsed = started.elapsed();
        assert!(
            matches!(&result, Err(Error::Spawn(error)) if error.kind() == std::io::ErrorKind::TimedOut),
            "expected the open output to be reported, got {result:?}"
        );
        assert!(
            elapsed < Duration::from_secs(5),
            "the call waited {elapsed:?} for a pipe the grandchild held"
        );
        assert_gone(&pidfile);
    }

    #[test]
    fn cancel_ends_the_call_and_the_process_tree() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let (shim, pidfile) = shim(dir.path(), "grandchild-wait");
        let token = CancelToken::new();
        let ocx = Ocx::new(&shim)
            .expect("the fake is a file")
            .with_limits(limits(200))
            .with_cancel(token.clone());
        let watcher = std::thread::spawn({
            let pidfile = pidfile.clone();
            move || {
                wait_until("the fake never recorded its grandchild", || pidfile.exists());
                token.cancel();
            }
        });
        let started = Instant::now();
        let result = ocx.version(&VersionArgs::new());
        watcher.join().expect("the watcher finished");
        assert!(
            matches!(result, Err(Error::Cancelled)),
            "expected Cancelled, got {result:?}"
        );
        assert!(started.elapsed() < Duration::from_secs(10), "the cancel was not prompt");
        assert_gone(&pidfile);
    }

    #[test]
    fn output_past_the_limit_is_an_error_naming_the_stream_and_the_limit() {
        for stream in ["stdout", "stderr"] {
            let dir = tempfile::tempdir().expect("a temp dir");
            let (shim, _) = shim(dir.path(), &format!("flood-{stream}"));
            let mut limits = Limits::default();
            limits.max_stdout = 1000;
            limits.max_stderr = 1000;
            let ocx = Ocx::new(&shim).expect("the fake is a file").with_limits(limits);
            let result = ocx.version(&VersionArgs::new());
            assert!(
                matches!(&result, Err(Error::OutputTooLarge { stream: reported, limit: 1000, .. }) if *reported == stream),
                "expected OutputTooLarge on {stream}, got {result:?}"
            );
            let text = result.expect_err("the call failed").to_string();
            assert!(text.contains(stream) && text.contains("1000"), "{text}");
        }
    }
}

#[test]
fn default_limits_set_no_deadline() {
    assert_eq!(Limits::default().timeout, None);
}
