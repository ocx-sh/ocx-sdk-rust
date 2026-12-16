//! The retry policy and `retry::run`. Every command comes from the error, never from the caller.

use std::cell::{Cell, RefCell};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::retry::{self, RetryPolicy, is_retryable};
use crate::types::ErrorDocument;
use crate::{CancelToken, Error, contract};

const PULL: &str = "package pull";
const PUSH: &str = "package push";

fn document(command: &str, exit_code: i64, kind: &str, retryable: bool, message: &str) -> Error {
    let document: ErrorDocument = serde_json::from_value(serde_json::json!({
        "command": command,
        "exit_code": exit_code,
        "error": { "kind": kind, "message": message, "retryable": retryable, "context": {} },
    }))
    .expect("an error document");
    Error::Ocx(Box::new(document))
}

fn transient(command: &str) -> Error {
    document(command, 75, "temp_fail", true, "try again")
}

fn permanent(command: &str) -> Error {
    document(command, 69, "unavailable", false, "gone")
}

fn exited(status: Option<i32>, command: &'static str) -> Error {
    Error::Exited {
        status,
        stderr: String::new(),
        command,
    }
}

thread_local! {
    static WAITS: RefCell<Vec<Duration>> = const { RefCell::new(Vec::new()) };
}

/// A replacement wait that records instead of waiting. Each test runs on its own thread.
fn record(delay: Duration) {
    WAITS.with(|waits| waits.borrow_mut().push(delay));
}

fn waits() -> Vec<Duration> {
    WAITS.with(|waits| waits.borrow().clone())
}

fn fast() -> RetryPolicy {
    RetryPolicy::default().with_jitter(false).with_sleep(record)
}

/// Runs `policy` over a call that fails with `fail()` `failures` times, then succeeds; returns the calls made.
fn calls_until(policy: &RetryPolicy, failures: u32, fail: impl Fn() -> Error) -> (Result<u32, Error>, u32) {
    let calls = Cell::new(0);
    let result = retry::run(policy, || {
        calls.set(calls.get() + 1);
        if calls.get() <= failures {
            Err(fail())
        } else {
            Ok(calls.get())
        }
    });
    (result, calls.get())
}

#[test]
fn retry_retries_retryable_until_success() {
    let (result, calls) = calls_until(&fast(), 2, || transient(PULL));
    assert_eq!(result.expect("the third attempt succeeds"), 3);
    assert_eq!(calls, 3);
    assert_eq!(waits().len(), 2);
}

#[test]
fn retry_returns_a_non_retryable_error_at_once() {
    let (result, calls) = calls_until(&fast(), 5, || permanent(PULL));
    assert!(matches!(result, Err(Error::Ocx(ref doc)) if doc.command == PULL));
    assert_eq!(calls, 1);
    assert!(waits().is_empty());
}

#[test]
fn retry_returns_the_last_error_unchanged_when_attempts_run_out() {
    let counter = Cell::new(0);
    let result: Result<(), Error> = retry::run(&fast(), || {
        counter.set(counter.get() + 1);
        Err(document(
            PULL,
            75,
            "temp_fail",
            true,
            &format!("attempt {}", counter.get()),
        ))
    });
    assert_eq!(counter.get(), 3);
    assert!(matches!(result, Err(Error::Ocx(ref doc)) if doc.error.message == "attempt 3"));
}

#[test]
fn retry_attempts_are_the_total_and_zero_counts_as_one() {
    for (attempts, expected) in [(0, 1), (1, 1), (2, 2), (5, 5)] {
        let (result, calls) = calls_until(&fast().with_attempts(attempts), 99, || transient(PULL));
        assert!(result.is_err());
        assert_eq!(calls, expected, "attempts = {attempts}");
    }
}

#[test]
fn retry_ok_returns_at_once() {
    let (result, calls) = calls_until(&fast(), 0, || transient(PULL));
    assert_eq!(result.expect("ok"), 1);
    assert_eq!(calls, 1);
}

#[test]
fn retry_mutating_needs_opt_in() {
    let (_, default_calls) = calls_until(&fast(), 99, || transient(PUSH));
    assert_eq!(default_calls, 1);
    let (_, exited_calls) = calls_until(&fast(), 99, || exited(Some(75), PUSH));
    assert_eq!(exited_calls, 1);

    let opted_in = fast().with_mutating(true);
    let (result, calls) = calls_until(&opted_in, 2, || transient(PUSH));
    assert_eq!(result.expect("third attempt"), 3);
    assert_eq!(calls, 3);
    let (_, exited_calls) = calls_until(&opted_in, 99, || exited(Some(75), PUSH));
    assert_eq!(exited_calls, 3);
}

#[test]
fn retry_never_retries_passthrough() {
    let opted_in = fast().with_mutating(true);
    for command in contract::PASSTHROUGH {
        assert!(!opted_in.should_retry(&transient(command)), "{command}");
        assert!(!fast().should_retry(&transient(command)), "{command}");
        assert!(!opted_in.should_retry(&exited(Some(75), command)), "{command}");
    }
    let (_, calls) = calls_until(&opted_in, 99, || transient("exec"));
    assert_eq!(calls, 1);
    let (_, calls) = calls_until(&opted_in, 99, || exited(Some(75), "launcher exec"));
    assert_eq!(calls, 1);
}

#[test]
fn retry_never_retries_an_unknown_or_empty_command() {
    let opted_in = fast().with_mutating(true);
    for command in ["", "package frobnicate", "PACKAGE PULL", "package"] {
        assert!(!opted_in.should_retry(&transient(command)), "{command:?}");
    }
    assert!(!opted_in.should_retry(&exited(Some(75), "")));
    assert!(!opted_in.should_retry(&exited(Some(75), "package frobnicate")));
}

#[test]
fn retry_command_sets_are_inside_the_command_list() {
    let known: Vec<_> = contract::COMMANDS.iter().map(|(name, _)| *name).collect();
    for command in contract::MUTATING.iter().chain(contract::PASSTHROUGH) {
        assert!(known.contains(command), "{command} is not in contract::COMMANDS");
    }
    assert!(contract::PASSTHROUGH.contains(&"exec") && contract::PASSTHROUGH.contains(&"launcher exec"));
    assert!(contract::MUTATING.contains(&PUSH));
    assert!(
        !contract::MUTATING
            .iter()
            .any(|command| contract::PASSTHROUGH.contains(command))
    );
}

#[test]
fn retry_every_command_follows_its_set() {
    let mutating_on = fast().with_mutating(true);
    for (command, _) in contract::COMMANDS {
        let passthrough = contract::PASSTHROUGH.contains(command);
        let mutating = contract::MUTATING.contains(command);
        assert_eq!(
            fast().should_retry(&transient(command)),
            !passthrough && !mutating,
            "{command}"
        );
        assert_eq!(mutating_on.should_retry(&transient(command)), !passthrough, "{command}");
        assert_eq!(
            fast().should_retry(&exited(Some(75), command)),
            !passthrough && !mutating,
            "{command}"
        );
    }
}

#[test]
fn retry_should_retry_is_the_decision_run_makes() {
    let policy = fast();
    let cases: Vec<fn() -> Error> = vec![
        || transient(PULL),
        || permanent(PULL),
        || transient(PUSH),
        || exited(Some(75), PULL),
        || exited(Some(69), PULL),
        || exited(None, PULL),
        || Error::Cancelled,
        || Error::TimedOut {
            timeout: Duration::from_secs(1),
            command: PULL,
        },
    ];
    for case in cases {
        let (_, calls) = calls_until(&policy, 99, case);
        assert_eq!(calls, if policy.should_retry(&case()) { 3 } else { 1 });
    }
}

#[test]
fn retry_classification_is_true_for_a_retryable_document_and_exit_75() {
    assert!(is_retryable(&transient(PULL)));
    assert!(is_retryable(&transient("")));
    assert!(is_retryable(&exited(Some(75), PULL)));
    assert!(is_retryable(&exited(Some(75), "exec")));
}

#[test]
fn retry_classification_is_false_for_everything_else() {
    assert!(!is_retryable(&permanent(PULL)));
    assert!(!is_retryable(&exited(Some(69), PULL)));
    assert!(!is_retryable(&exited(Some(1), PULL)));
    assert!(!is_retryable(&exited(None, PULL)));
    assert!(!is_retryable(&Error::BinaryNotFound));
    assert!(!is_retryable(&Error::Spawn(std::io::Error::other("spawn"))));
    assert!(!is_retryable(&Error::Decode(
        serde_json::from_str::<u8>("x").expect_err("bad json")
    )));
    assert!(!is_retryable(&Error::OutputTooLarge {
        stream: "stdout",
        limit: 1,
    }));
    assert!(!is_retryable(&Error::Cancelled));
}

#[test]
fn retry_classification_never_reads_the_message() {
    assert!(!is_retryable(&document(
        PULL,
        69,
        "unavailable",
        false,
        "temporary failure, retry later"
    )));
    assert!(is_retryable(&document(
        PULL,
        75,
        "temp_fail",
        true,
        "permanent, never retry"
    )));
    let noisy = Error::Exited {
        status: Some(1),
        stderr: "retryable temporary failure".into(),
        command: PULL,
    };
    assert!(!is_retryable(&noisy));
}

#[test]
fn retry_timed_out_is_not_retryable() {
    let timed_out = || Error::TimedOut {
        timeout: Duration::from_millis(10),
        command: PULL,
    };
    assert!(!is_retryable(&timed_out()));
    assert!(!fast().with_mutating(true).should_retry(&timed_out()));
    let (result, calls) = calls_until(&fast(), 99, timed_out);
    assert!(matches!(result, Err(Error::TimedOut { .. })));
    assert_eq!(calls, 1);
}

#[test]
fn retry_policy_defaults_match_the_contract() {
    let policy = RetryPolicy::default().with_jitter(false);
    let schedule: Vec<_> = [1, 2, 3, 5, 6, 7].map(|retry| policy.delay(retry)).to_vec();
    let seconds = [1, 2, 4, 16, 30, 30].map(Duration::from_secs);
    assert_eq!(schedule, seconds);

    let defaults = RetryPolicy::default().with_sleep(record);
    let (_, calls) = calls_until(&defaults, 99, || transient(PULL));
    assert_eq!(calls, 3);
    let (_, calls) = calls_until(&defaults, 99, || transient(PUSH));
    assert_eq!(calls, 1);
    let _cloned = defaults.clone();
    assert!(!format!("{defaults:?}").is_empty());
}

#[test]
fn retry_default_policy_has_the_documented_values() {
    let policy = RetryPolicy::default();
    assert_eq!(policy.attempts, 3);
    assert_eq!(policy.initial_delay, Duration::from_secs(1));
    assert_eq!(policy.max_delay, Duration::from_secs(30));
    assert!(policy.jitter, "jitter is on by default");
    assert!(!policy.mutating, "state-changing commands are not retried by default");
    assert!(policy.cancel.is_none(), "no cancel token by default");
    assert!(policy.sleep.is_none(), "the default waits for real");
}

#[test]
fn retry_default_delays_vary_inside_the_documented_bound() {
    let policy = RetryPolicy::default();
    // The bound doubles from 1 s and stops at the 30 s cap.
    for (retry, bound_secs) in [(1, 1), (2, 2), (3, 4), (6, 30), (9, 30)] {
        let bound = Duration::from_secs(bound_secs);
        let samples: Vec<_> = (0..300).map(|_| policy.delay(retry)).collect();
        assert!(
            samples.iter().all(|sample| *sample <= bound),
            "retry {retry} passed {bound:?}"
        );
        assert!(
            samples.iter().any(|sample| *sample != samples[0]),
            "retry {retry} never varied: the default has no jitter"
        );
    }
}

#[test]
fn retry_delay_without_jitter_is_the_exact_bound() {
    let policy = RetryPolicy::default()
        .with_jitter(false)
        .with_initial_delay(Duration::from_millis(100))
        .with_max_delay(Duration::from_millis(500));
    let schedule: Vec<_> = (1..=5).map(|retry| policy.delay(retry)).collect();
    assert_eq!(schedule, [100, 200, 400, 500, 500].map(Duration::from_millis));
    assert_eq!(policy.delay(u32::MAX), Duration::from_millis(500));
}

#[test]
fn retry_delay_with_jitter_stays_inside_the_bound() {
    let policy = RetryPolicy::default()
        .with_jitter(true)
        .with_initial_delay(Duration::from_millis(100))
        .with_max_delay(Duration::from_millis(500));
    let exact = policy.clone().with_jitter(false);
    for retry in 1..=6 {
        let bound = exact.delay(retry);
        let samples: Vec<_> = (0..200).map(|_| policy.delay(retry)).collect();
        assert!(samples.iter().all(|sample| *sample <= bound), "retry {retry}");
        assert!(
            samples.iter().any(|sample| *sample != samples[0]),
            "retry {retry} never varied"
        );
    }
}

#[test]
fn retry_run_waits_the_policy_delay_between_attempts_only() {
    let policy = fast().with_attempts(4).with_initial_delay(Duration::from_millis(10));
    let (_, calls) = calls_until(&policy, 99, || transient(PULL));
    assert_eq!(calls, 4);
    assert_eq!(waits(), [10, 20, 40].map(Duration::from_millis));
}

#[test]
fn retry_cancel_during_the_wait_ends_it_within_the_bound() {
    let token = CancelToken::new();
    let policy = RetryPolicy::default()
        .with_jitter(false)
        .with_initial_delay(Duration::from_secs(30))
        .with_max_delay(Duration::from_secs(30))
        .with_cancel(token.clone());
    let (fired_tx, fired_rx) = mpsc::channel();
    let canceller = std::thread::spawn(move || {
        std::thread::park_timeout(Duration::from_millis(300));
        let _ = fired_tx.send(Instant::now());
        token.cancel();
    });
    let calls = Cell::new(0);
    let result: Result<(), Error> = retry::run(&policy, || {
        calls.set(calls.get() + 1);
        Err(transient(PULL))
    });
    let returned = Instant::now();
    canceller.join().expect("the canceller thread");
    let fired = fired_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("the cancel instant");
    assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
    assert_eq!(calls.get(), 1, "no call after the cancel");
    // The contract is 50 ms; the test allows 250 ms so a loaded machine does not flake it.
    assert!(returned.duration_since(fired) < Duration::from_millis(250));
}

#[test]
fn retry_other_failures_are_not_retried_even_when_opted_in() {
    let opted_in = fast().with_mutating(true);
    let others: Vec<fn() -> Error> = vec![
        || Error::BinaryNotFound,
        || Error::Spawn(std::io::Error::other("spawn")),
        || Error::ContractMismatch {
            subject: "package pull".into(),
            expected: 1,
            found: 2,
        },
        || Error::Unsupported {
            found: "0.1.0".into(),
            minimum: "0.2.0",
        },
        || Error::InvalidArgument {
            arg: "name",
            reason: "empty",
        },
        || Error::Decode(serde_json::from_str::<u8>("x").expect_err("bad json")),
        || Error::OutputTooLarge {
            stream: "stderr",
            limit: 1,
        },
        || Error::Cancelled,
    ];
    for case in others {
        assert!(!opted_in.should_retry(&case()));
        let (_, calls) = calls_until(&opted_in, 99, case);
        assert_eq!(calls, 1);
    }
}

#[test]
fn retry_extreme_policy_values_saturate_without_panic() {
    let huge = Duration::MAX;
    for jitter in [false, true] {
        for (initial, max) in [
            (huge, huge),
            (Duration::ZERO, huge),
            (huge, Duration::ZERO),
            (Duration::ZERO, Duration::ZERO),
        ] {
            let policy = RetryPolicy::default()
                .with_jitter(jitter)
                .with_initial_delay(initial)
                .with_max_delay(max);
            for retry in [0, 1, 2, 63, 64, 65, u32::MAX - 1, u32::MAX] {
                assert!(policy.delay(retry) <= max, "jitter {jitter} retry {retry}");
            }
        }
    }
    let exact = RetryPolicy::default()
        .with_jitter(false)
        .with_initial_delay(huge)
        .with_max_delay(huge);
    assert_eq!(exact.delay(u32::MAX), huge);
    let zero = RetryPolicy::default()
        .with_jitter(false)
        .with_initial_delay(Duration::ZERO);
    assert_eq!(zero.delay(u32::MAX), Duration::ZERO);

    let policy = fast()
        .with_attempts(u32::MAX)
        .with_initial_delay(huge)
        .with_max_delay(huge);
    let (result, calls) = calls_until(&policy, 3, || transient(PULL));
    assert_eq!(result.expect("the fourth attempt succeeds"), 4);
    assert_eq!(calls, 4);
    assert_eq!(waits(), [huge; 3]);
    let (_, calls) = calls_until(&policy, 99, || permanent(PULL));
    assert_eq!(calls, 1);
}
