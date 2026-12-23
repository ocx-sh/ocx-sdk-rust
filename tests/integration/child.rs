//! A test-time shim stands in for `ocx`: it logs each invocation, its environment and its stdin, then runs the
//! real binary. The log shows what the SDK really handed to the child.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use ocx_sdk::env;
use ocx_sdk::session::Session;
use ocx_sdk::{LoginArgs, Ocx, Secret};

use crate::{Expect, binary, expectation, registry};

struct Shim {
    _dir: tempfile::TempDir,
    path: PathBuf,
    log: PathBuf,
    home: PathBuf,
}

impl Shim {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a temp dir");
        let log = dir.path().join("log");
        let home = dir.path().join("ocx-home");
        std::fs::create_dir(&home).expect("the isolated OCX_HOME");
        let path = dir.path().join("ocx");
        let script = format!(
            "#!/bin/sh\n\
             stdin=\"{dir}/stdin.$$\"\n\
             cat > \"$stdin\"\n\
             {{\n\
             printf 'ARGV'; for a in \"$@\"; do printf ' [%s]' \"$a\"; done; printf '\\n'\n\
             printf 'ENV OCX_OFFLINE=%s OCX_FROZEN=%s\\n' \"${{OCX_OFFLINE-unset}}\" \"${{OCX_FROZEN-unset}}\"\n\
             printf 'STDIN %s\\n' \"$(cat \"$stdin\")\"\n\
             }} >> \"{log}\"\n\
             exec \"{real}\" \"$@\" < \"$stdin\"\n",
            dir = dir.path().display(),
            log = log.display(),
            real = binary().display(),
        );
        std::fs::write(&path, script).expect("the shim script");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("the shim is executable");
        Self {
            _dir: dir,
            path,
            log,
            home,
        }
    }

    fn ocx(&self) -> Ocx {
        Session::new()
            .var(env::OCX_HOME, &self.home)
            .var(env::OCX_INSECURE_REGISTRIES, registry())
            .apply(Ocx::new(&self.path).expect("the shim exists"))
            // The login test stores credentials: keep them out of the caller's `~/.docker/config.json`.
            .with_env("DOCKER_CONFIG", &self.home)
    }

    fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }
}

fn accept_only() -> bool {
    let accept = expectation() == Expect::Accept;
    if !accept {
        eprintln!("skipped: this binding is expected to be refused");
    }
    accept
}

fn lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
    log.lines().filter(|line| line.starts_with(prefix)).collect()
}

#[test]
fn session_apply_sets_offline_and_frozen() {
    if !accept_only() {
        return;
    }
    let shim = Shim::new();
    let ocx = Session::new()
        .var(env::OCX_OFFLINE, "1")
        .var(env::OCX_FROZEN, "1")
        .apply(shim.ocx());
    ocx.about().expect("a command runs through the shim");
    let log = shim.log();
    let environments = lines(&log, "ENV");
    assert!(!environments.is_empty(), "{log}");
    for line in environments {
        assert_eq!(line, "ENV OCX_OFFLINE=1 OCX_FROZEN=1", "{log}");
    }
}

#[test]
fn a_session_secret_reaches_the_child_and_stays_out_of_debug() {
    if !accept_only() {
        return;
    }
    let shim = Shim::new();
    let ocx = Session::new().secret(env::OCX_OFFLINE, "1").apply(shim.ocx());
    let shown = format!("{ocx:?}");
    assert!(!shown.contains(r#""OCX_OFFLINE", "1""#), "{shown}");
    ocx.about().expect("a command runs through the shim");
    let log = shim.log();
    let environments = lines(&log, "ENV");
    assert!(!environments.is_empty(), "{log}");
    assert!(
        environments.iter().all(|line| line.starts_with("ENV OCX_OFFLINE=1 ")),
        "{log}"
    );
}

#[test]
fn one_version_call_serves_every_clone() {
    if !accept_only() {
        return;
    }
    let shim = Shim::new();
    let ocx = shim.ocx();
    ocx.handshake().expect("the handshake succeeds");
    let clone = ocx.clone();
    ocx.about().expect("a command runs on the original");
    clone.about().expect("a command runs on a clone");
    clone.clone().handshake().expect("a clone of a clone reuses the answer");
    let log = shim.log();
    let versions = lines(&log, "ARGV")
        .into_iter()
        .filter(|line| line.contains("[version]"))
        .count();
    assert_eq!(versions, 1, "{log}");
    assert_eq!(lines(&log, "ARGV").len(), 3, "{log}");
}

#[test]
fn a_clone_made_before_the_first_call_runs_its_own_handshake_once() {
    if !accept_only() {
        return;
    }
    let shim = Shim::new();
    let ocx = shim.ocx();
    let clone = ocx.clone();
    ocx.about().expect("a command runs on the original");
    ocx.about().expect("a second command reuses the original's answer");
    clone.about().expect("a command runs on the clone");
    clone.about().expect("a second command reuses the clone's answer");
    let log = shim.log();
    let versions = lines(&log, "ARGV")
        .into_iter()
        .filter(|line| line.contains("[version]"))
        .count();
    assert_eq!(versions, 2, "one handshake per clone, none repeated: {log}");
    assert_eq!(lines(&log, "ARGV").len(), 6, "{log}");
}

#[test]
fn a_stdin_secret_never_reaches_argv() {
    if !accept_only() {
        return;
    }
    const PASSWORD: &str = "fake-password-for-tests-only";
    let shim = Shim::new();
    shim.ocx()
        .login(
            &LoginArgs::new()
                .with_username("sdk-test")
                .with_password_stdin(Secret::new(PASSWORD))
                .with_allow_insecure_store(true)
                .with_probe(false)
                .with_registry(registry()),
        )
        .expect("the login stores the credentials");
    let log = shim.log();
    let invocation = lines(&log, "ARGV")
        .into_iter()
        .find(|line| line.contains("[login]"))
        .expect(&log);
    assert!(invocation.contains("[--password-stdin]"), "{invocation}");
    assert!(invocation.contains("[--no-probe]"), "{invocation}");
    assert!(!invocation.contains(PASSWORD), "{invocation}");
    assert!(lines(&log, "STDIN").iter().any(|line| line.contains(PASSWORD)), "{log}");
}
