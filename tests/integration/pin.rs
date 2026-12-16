//! `Ocx::discover` reads the process environment, so each case re-runs this test binary with its own `PATH` and
//! `OCX_BINARY_PIN`; the `probe_*` tests only do their work inside such a child.

use std::process::Command;

use ocx_sdk::{Error, Ocx};

use crate::{Expect, binary, expectation};

const MARKER: &str = "SDK_PIN_PROBE";

fn probe(name: &str, pin: Option<std::path::PathBuf>) -> std::process::Output {
    let mut command = Command::new(std::env::current_exe().expect("the test binary"));
    command
        .args(["--exact", name, "--ignored", "--nocapture"])
        .env_clear()
        .env("PATH", "")
        .env(MARKER, "1");
    if let Some(pin) = pin {
        command.env("OCX_BINARY_PIN", pin);
    }
    command.output().expect("the probe runs")
}

#[test]
#[ignore = "runs only as a child of the pin tests"]
fn probe_discover() {
    assert!(std::env::var_os(MARKER).is_some(), "run through the pin tests");
    match Ocx::discover() {
        Ok(ocx) => println!("PROBE found {}", ocx.binary().display()),
        Err(Error::BinaryNotFound) => println!("PROBE binary-not-found"),
        Err(other) => panic!("{other:?}"),
    }
}

#[test]
fn an_empty_path_and_no_pin_is_binary_not_found() {
    let output = probe("pin::probe_discover", None);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("PROBE binary-not-found"),
        "{stdout}"
    );
}

#[test]
fn the_pin_wins_over_an_empty_path() {
    if expectation() != Expect::Accept {
        eprintln!("skipped: this binding is expected to be refused");
        return;
    }
    let output = probe("pin::probe_discover", Some(binary()));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success() && stdout.contains("PROBE found"), "{stdout}");
}
