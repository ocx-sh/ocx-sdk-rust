//! A `Session` over the generated `env` names: what it hands to the `Ocx`, in which order, and what `Debug` hides.

use std::ffi::OsString;

use crate::Ocx;
use crate::env;
use crate::session::Session;

fn ocx() -> Ocx {
    Ocx::new(std::env::current_exe().expect("the test binary path")).expect("an ocx over an existing file")
}

/// The pairs `with_env` recorded, as `Ocx`'s own `Debug` prints them.
fn applied(ocx: &Ocx) -> String {
    format!("{ocx:?}")
}

#[test]
fn session_names_are_public_env_vars() {
    let names = [
        env::OCX_OFFLINE,
        env::OCX_FROZEN,
        env::OCX_HOME,
        env::OCX_IDENTITY_TOKEN,
        env::OCX_BINARY_PIN,
    ];
    for name in names {
        assert!(
            env::PUBLIC.iter().any(|var| var.name == name.as_str()),
            "{name} is not a public variable"
        );
        let debug = applied(&Session::new().var(name.clone(), "x").apply(ocx()));
        assert!(debug.contains(name.as_str()), "{name} did not reach the Ocx: {debug}");
    }
    let filled = env::OCX_AUTH_REGISTRY_TOKEN.fill("docker_io");
    assert_eq!(filled.as_str(), "OCX_AUTH_docker_io_TOKEN");
    assert!(
        env::PUBLIC
            .iter()
            .any(|var| var.name == env::OCX_AUTH_REGISTRY_TOKEN.pattern())
    );
}

#[test]
fn session_apply_sets_offline_and_frozen() {
    let debug = applied(
        &Session::new()
            .var(env::OCX_OFFLINE, "1")
            .var(env::OCX_FROZEN, "1")
            .apply(ocx()),
    );
    assert!(
        debug.contains(r#"("OCX_OFFLINE", "1"), ("OCX_FROZEN", "1")"#),
        "{debug}"
    );
}

#[test]
fn session_apply_keeps_insertion_order() {
    let session = Session::new()
        .var(env::OCX_HOME, "/a")
        .var(env::OCX_OFFLINE, "1")
        .var(env::OCX_FROZEN, "1");
    let debug = applied(&session.apply(ocx()));
    let positions: Vec<_> = ["OCX_HOME", "OCX_OFFLINE", "OCX_FROZEN"]
        .iter()
        .map(|name| debug.find(name).unwrap_or(usize::MAX))
        .collect();
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{debug}");
}

#[test]
fn session_later_pair_for_the_same_name_replaces_the_earlier_one() {
    let debug = applied(
        &Session::new()
            .var(env::OCX_OFFLINE, "1")
            .var(env::OCX_OFFLINE, "0")
            .apply(ocx()),
    );
    assert!(debug.contains(r#"("OCX_OFFLINE", "0")"#), "{debug}");
    assert_eq!(debug.matches("OCX_OFFLINE").count(), 1, "{debug}");
}

#[test]
fn session_with_env_after_apply_replaces_the_session_value() {
    let session = Session::new().var(env::OCX_OFFLINE, "1");
    let debug = applied(&session.apply(ocx()).with_env("OCX_OFFLINE", "0"));
    assert!(debug.contains(r#"("OCX_OFFLINE", "0")"#), "{debug}");
    assert_eq!(debug.matches("OCX_OFFLINE").count(), 1, "{debug}");
}

#[test]
fn session_with_env_after_a_secret_pair_shows_the_new_value() {
    let session = Session::new().secret(env::OCX_OFFLINE, "hunter2");
    let debug = applied(&session.apply(ocx()).with_env("OCX_OFFLINE", "0"));
    assert!(debug.contains(r#"("OCX_OFFLINE", "0")"#), "{debug}");
    assert!(!debug.contains("hunter2"), "{debug}");
}

#[test]
fn session_apply_passes_values_unchanged() {
    let text = "  a b=c;d  ";
    let debug = applied(&Session::new().var(env::OCX_HOME, text).apply(ocx()));
    assert!(debug.contains(&format!("{:?}", OsString::from(text))), "{debug}");
}

#[test]
fn session_apply_leaves_the_session_reusable() {
    let session = Session::new().var(env::OCX_OFFLINE, "1");
    let first = applied(&session.apply(ocx()));
    let second = applied(&session.apply(ocx()));
    assert_eq!(first, second);
}

#[test]
fn session_secret_is_hidden_in_the_session_debug() {
    let session = Session::new().secret(env::OCX_OFFLINE, "hunter2");
    let debug = format!("{session:?}");
    assert!(!debug.contains("hunter2"), "{debug}");
    assert!(debug.contains("<redacted>"), "{debug}");
    let pretty = format!("{session:#?}");
    assert!(!pretty.contains("hunter2"), "{pretty}");
    assert!(pretty.contains("OCX_OFFLINE"), "{pretty}");
    assert!(debug.contains("OCX_OFFLINE"), "{debug}");
}

#[test]
fn session_secret_is_hidden_in_the_applied_ocx_debug_under_an_ordinary_name() {
    let ocx = Session::new().secret(env::OCX_OFFLINE, "hunter2").apply(ocx());
    for debug in [format!("{ocx:?}"), format!("{ocx:#?}")] {
        assert!(!debug.contains("hunter2"), "{debug}");
        assert!(debug.contains("OCX_OFFLINE"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
    }
}

#[test]
fn session_secret_is_hidden_in_the_applied_ocx_debug_under_a_registered_secret_name() {
    let ocx = Session::new().secret(env::OCX_IDENTITY_TOKEN, "hunter2").apply(ocx());
    let debug = format!("{ocx:?}");
    assert!(!debug.contains("hunter2"), "{debug}");
    assert!(debug.contains("OCX_IDENTITY_TOKEN"), "{debug}");
}

#[test]
fn session_plain_pair_stays_visible_in_the_applied_ocx_debug() {
    let debug = applied(&Session::new().var(env::OCX_OFFLINE, "visible").apply(ocx()));
    assert!(debug.contains(r#"("OCX_OFFLINE", "visible")"#), "{debug}");
}

#[test]
fn session_debug_redacts_secret_names_written_by_var() {
    let session = Session::new()
        .var(env::OCX_IDENTITY_TOKEN, "tok-1")
        .var(env::OCX_AUTH_REGISTRY_TOKEN.fill("docker_io"), "tok-2")
        .var(env::OCX_OFFLINE, "visible");
    let debug = format!("{session:?}");
    assert!(!debug.contains("tok-1") && !debug.contains("tok-2"), "{debug}");
    assert!(
        debug.contains("OCX_IDENTITY_TOKEN") && debug.contains("OCX_AUTH_docker_io_TOKEN"),
        "{debug}"
    );
    assert!(debug.contains("visible"), "{debug}");
}

#[test]
fn session_clone_adds_a_per_child_secret_without_touching_the_original() {
    let base = Session::new().var(env::OCX_OFFLINE, "1");
    let child = base.clone().secret(env::OCX_HOME, "child-token");
    assert!(!applied(&base.apply(ocx())).contains("OCX_HOME"));
    let with_secret = applied(&child.apply(ocx()));
    assert!(with_secret.contains("OCX_HOME"), "{with_secret}");
    assert!(!with_secret.contains("child-token"), "{with_secret}");
}
