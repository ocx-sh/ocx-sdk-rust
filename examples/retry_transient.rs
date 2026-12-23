// doc: retry_transient
use std::cell::Cell;
use std::time::Duration;

use ocx_sdk::Error;
use ocx_sdk::retry::{self, RetryPolicy};
use ocx_sdk::types::ErrorDocument;

fn main() -> Result<(), serde_json::Error> {
    let document: ErrorDocument = serde_json::from_value(serde_json::json!({
        "command": "package pull",
        "exit_code": 75,
        "error": {
            "kind": "temp_fail",
            "message": "try again",
            "retryable": true,
            "context": {},
        },
    }))?;
    let transient = |command: &str| {
        let mut document = document.clone();
        document.command = command.to_owned();
        Error::Ocx(Box::new(document))
    };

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
    Ok(())
}
