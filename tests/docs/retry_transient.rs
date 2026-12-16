// doc: retry_transient
// This example needs no `ocx` binary, so the default nextest profile runs it. It builds the failure from an
// error document, the way a test of your own code can.

// doc-begin
use std::cell::Cell;
use std::time::Duration;

use ocx_sdk::Error;
use ocx_sdk::retry::{self, RetryPolicy};
use ocx_sdk::types::ErrorDocument;

fn transient(command: &str) -> Error {
    let document: ErrorDocument = serde_json::from_value(serde_json::json!({
        "command": command,
        "exit_code": 75,
        "error": {
            "kind": "temp_fail",
            "message": "try again",
            "retryable": true,
            "context": {},
        },
    }))
    .expect("an error document");
    Error::Ocx(Box::new(document))
}

fn main() {
    let policy = RetryPolicy::default()
        .with_attempts(4)
        .with_initial_delay(Duration::from_millis(1))
        .with_max_delay(Duration::from_millis(5));
    let calls = Cell::new(0_u32);
    let result = retry::run(&policy, || {
        calls.set(calls.get() + 1);
        if calls.get() < 3 {
            Err(transient("package pull"))
        } else {
            Ok("pulled")
        }
    });
    println!("{result:?} after {} calls", calls.get());

    // `package push` changes state, so a retry needs `with_mutating(true)`.
    let push = transient("package push");
    println!("default: {}", policy.should_retry(&push));
    let mutating = policy.clone().with_mutating(true);
    println!("mutating: {}", mutating.should_retry(&push));
}
// doc-end

#[test]
fn the_example_retries_a_transient_failure_and_gates_a_mutating_one() {
    main();
    let policy = RetryPolicy::default();
    assert!(!policy.should_retry(&transient("package push")));
    assert!(
        policy
            .clone()
            .with_mutating(true)
            .should_retry(&transient("package push"))
    );
    assert!(policy.should_retry(&transient("package pull")));
    assert!(!policy.should_retry(&transient("exec")));
    assert!(!policy.should_retry(&transient("no such command")));
}
