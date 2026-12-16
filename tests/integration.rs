//! Runs the SDK against a real `ocx` binary named by `task test:integration`.
//!
//! The task resolves one binary per `ocx.sh/ocx/cli` binding of `ocx.toml` and sets three variables:
//! `OCX_SDK_TEST_BINARY`, `OCX_SDK_TEST_EXPECT` and `OCX_SDK_TEST_CORE` (the tested core version of `Cargo.toml`).
//! The default nextest profile excludes this binary; running it without the variables panics on purpose.

#![expect(
    clippy::expect_used,
    reason = "helpers outside `#[test]` fns, where `allow-expect-in-tests` does not reach"
)]

use std::path::PathBuf;

use ocx_sdk::{Error, IndexListArgs, Ocx, PackageInspectArgs, PackagePullArgs};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expect {
    Accept,
    Refuse,
}

fn required(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set; run this suite through `task test:integration`"))
}

fn binary() -> PathBuf {
    PathBuf::from(required("OCX_SDK_TEST_BINARY"))
}

/// The core version the accepted binding must report: `tested-ocx` of `Cargo.toml`, passed by the task.
fn tested_core() -> String {
    required("OCX_SDK_TEST_CORE")
}

fn expectation() -> Expect {
    match required("OCX_SDK_TEST_EXPECT").as_str() {
        "accept" => Expect::Accept,
        "refuse" => Expect::Refuse,
        other => panic!("OCX_SDK_TEST_EXPECT is `{other}`; `task test:integration` sets `accept` or `refuse`"),
    }
}

#[test]
fn a_missing_variable_panics_naming_the_task() {
    let message = std::panic::catch_unwind(|| required("OCX_SDK_TEST_NO_SUCH_VARIABLE")).unwrap_err();
    let message = message.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains("task test:integration"), "{message}");
}

#[test]
fn discover_runs_a_command() {
    if expectation() != Expect::Accept {
        eprintln!("skipped: this binding is expected to be refused");
        return;
    }
    let ocx = Ocx::new(binary()).expect("the binding's binary exists");
    let about = ocx.about().expect("a command runs against the tested binary");
    assert!(!format!("{about:?}").is_empty());
    let version = ocx.handshake().expect("the handshake succeeds").version;
    assert!(
        version.starts_with(&tested_core()),
        "{version} is not {}",
        tested_core()
    );
}

#[test]
fn older_binding_is_refused() {
    if expectation() != Expect::Refuse {
        eprintln!("skipped: this binding is expected to be accepted");
        return;
    }
    let ocx = Ocx::new(binary()).expect("the binding's binary exists");
    // Every probe goes through the handshake gate, so none reaches the registry or the disk.
    let errors = [
        ("handshake", ocx.handshake().err()),
        ("about", ocx.about().err()),
        (
            "index_list",
            ocx.index_list(&IndexListArgs::new(["localhost:1/never:1"])).err(),
        ),
        (
            "package_pull",
            ocx.package_pull(&PackagePullArgs::new(["localhost:1/never:1"])).err(),
        ),
        (
            "package_inspect",
            ocx.package_inspect(&PackageInspectArgs::new(["localhost:1/never:1"]))
                .err(),
        ),
    ];
    for (probe, error) in errors {
        let error = error.unwrap_or_else(|| panic!("`{probe}` ran against an older binary"));
        assert!(
            matches!(error, Error::ContractMismatch { .. } | Error::Unsupported { .. }),
            "`{probe}` was not refused: {error:?}"
        );
    }
}

#[test]
fn a_binary_that_does_not_exist_is_a_spawn_error_not_a_panic() {
    let ocx = Ocx::new("/nonexistent/ocx").and_then(|ocx| ocx.about().map(|_| ()));
    assert!(ocx.is_err());
}

#[cfg(feature = "bootstrap")]
#[path = "integration/discover.rs"]
mod discover;

fn registry() -> String {
    required("OCX_SDK_TEST_REGISTRY")
}

#[path = "integration/roundtrip.rs"]
mod roundtrip;

#[cfg(unix)]
#[path = "integration/child.rs"]
mod child;

#[path = "integration/pin.rs"]
mod pin;
