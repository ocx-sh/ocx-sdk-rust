use std::ffi::OsString;

use ocx_sdk::bootstrap::{self, Options, Source};

use crate::{Expect, binary, expectation, tested_core};

fn snapshot(entries: &[(&str, OsString)]) -> Vec<(OsString, OsString)> {
    entries
        .iter()
        .map(|(name, value)| (OsString::from(*name), value.clone()))
        .collect()
}

#[test]
fn discover_runs_a_command() {
    if expectation() != Expect::Accept {
        eprintln!("skipped: this binding is expected to be refused");
        return;
    }
    let home = tempfile::tempdir().expect("a temp dir");
    let options = Options::new().with_cache_dir(home.path()).with_environment(snapshot(&[
        ("OCX_BINARY_PIN", binary().into_os_string()),
        ("OCX_HOME", home.path().into()),
    ]));
    let found = bootstrap::discover(&options).expect("the pinned binary is discovered");
    assert_eq!(found.source(), Source::Pin);
    assert!(
        found.version().starts_with(&tested_core()),
        "{} is not {}",
        found.version(),
        tested_core()
    );
    let ocx = found.into_ocx();
    ocx.about().expect("a command runs against the discovered binary");
}

#[test]
fn discover_without_a_pin_or_path_is_binary_not_found() {
    let home = tempfile::tempdir().expect("a temp dir");
    let options = Options::new()
        .with_cache_dir(home.path())
        .with_environment(snapshot(&[("PATH", OsString::new()), ("OCX_HOME", home.path().into())]));
    let error = bootstrap::discover(&options).expect_err("nothing can be found");
    assert!(matches!(error, bootstrap::Error::NotFound { .. }), "{error:?}");
}
