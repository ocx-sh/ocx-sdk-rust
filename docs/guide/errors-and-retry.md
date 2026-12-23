<!-- doc_type: how-to -->
<!-- doc_tier: everyday -->

# Handle errors and retry

Branch on a failed `ocx` call, and retry the calls that are safe to repeat.
You end with code that reacts to the exit code and the error detail.
It retries only when `ocx` marked the failure as retryable.

## Read a failure {#failure}

Every call returns `Result<_, ocx_sdk::Error>`.
`Error` is `#[non_exhaustive]`, so a `match` needs a catch-all arm.
When `ocx` fails and prints an error document, you get `Error::Ocx`.
The document holds everything you branch on.

```rust-run
// doc: errors_branch
use ocx_sdk::types::ErrorDetail;
use ocx_sdk::{Error, GlobalOptions, Ocx, PackagePullArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?.with_globals(GlobalOptions::new().with_offline(true));
    let pull = PackagePullArgs::new(["registry.example.invalid/tool:1"]);
    match ocx.package_pull(&pull) {
        Ok(paths) => println!("pulled {paths:?}"),
        Err(Error::Ocx(document)) => {
            println!("command: {}", document.command);
            println!("exit code: {}", document.exit_code.value());
            println!("category: {}", document.error.kind.as_str());
            match document.error.detail {
                Some(ErrorDetail::IndexResolutionBlocked) => {
                    println!("pin a digest or go online");
                }
                Some(detail) => println!("detail: {}", detail.as_str()),
                None => println!("no detail: {}", document.error.message),
            }
            println!("retryable: {}", document.error.retryable);
        }
        Err(other) => return Err(other),
    }
    Ok(())
}
```

<!-- output: errors_branch -->
```text
command: package pull
exit code: 81
category: permission_denied
pin a digest or go online
retryable: false
```

This call fails on purpose.
An offline `ocx` refuses to resolve a tag that no digest pins.

The document carries four values to branch on:

- `exit_code` is the process exit status as an `ExitCode`.
  `value()` gives the number, such as 75 for `TempFail`.
- `error.kind` is the coarse category, such as `ErrorCategory::NotFound`.
- `error.detail` is the specific cause, an `ErrorDetail`.
  `as_str` gives its slug, such as `index_resolution_blocked`.
- `error.retryable` says whether the same command may succeed when run again.

Match the detail first, then the category, then the exit code.
The detail is the most specific, and several details share one code.
An `Unknown(..)` value in `ExitCode`, `ErrorCategory` or `ErrorDetail` means
`ocx` sent a value this crate was not generated for.
Treat it as the failure it is, and do not guess.

## Know the other errors {#variants}

Not every failure comes with a document:

- `Exited` means `ocx` failed without a document, or a signal ended it.
  It holds the status, the stderr text and the command.
  Its message shows at most 2000 bytes of stderr, and the field keeps all of it.
- `BinaryNotFound` and `Spawn` mean the process never ran.
- `ContractMismatch` and `Unsupported` mean the binary does not fit this crate.
  They happen before any command is spawned.
- `InvalidArgument` means the crate refused an argument before spawning.
- `Decode` and `OutputTooLarge` mean the output was not what the contract
  describes, or passed its limit.
  `OutputTooLarge` names the stream and the limit.
- `Cancelled` and `TimedOut` mean your `CancelToken` fired or the call ran past
  `Limits::timeout`.
  `TimedOut` names the command.
  Every message names the command or the setting to change.

## See the warnings of a call that succeeded {#stderr}

`ocx` writes warnings to stderr, and the report of a successful call does not
carry them.
`Ocx::with_stderr_handler` hands you that text:

```rust-run
// doc: stderr_handler
use ocx_sdk::{Error, Ocx};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?.with_stderr_handler(|command, stderr| {
        eprintln!("ocx {command}: {}", String::from_utf8_lossy(stderr).trim_end());
    });
    println!("ocx {}", ocx.about()?.version);
    Ok(())
}
```

<!-- output: stderr_handler -->
```text
ocx 0.7.0
```

The handler runs once for each `ocx` process that exits after it wrote to
stderr, whatever the exit code.
It runs on the calling thread, before the call returns.
The version check before the first command is such a process too, reported as
`version`.
A call that was cancelled, timed out or passed an output limit reports nothing.

## Retry what is safe {#retry}

`retry::run` calls a closure until it succeeds, fails for good, or spends its
attempts.
It retries a failed attempt only when `RetryPolicy::should_retry` says so.

```rust-run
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
```

<!-- output: retry_transient -->
```text
Ok("pulled") after 3 calls
default: false
mutating: true
```

The example builds its failures from error documents, as a test of your own
code can.
The first two calls fail with a transient error and the third succeeds.

A failure is retried only when all of these hold:

- `ocx` marked it retryable.
  That means an error document with `retryable: true`, or an exit status of 75.
  The message text is never read.
- The command is one the generated contract knows.
  An unknown or empty command is never retried.
- The command is not a passthrough command such as `exec` or `shell`.
  These hand stdio to a child program, which owns the output and the exit.
- The command is not a mutating one, unless you call `with_mutating(true)`.
  `package push` and `clean` are mutating, because a repeat can leave another
  state or a second external effect.

The command used for the decision comes from the error itself, never from your
call site.
`contract::PASSTHROUGH` and `contract::MUTATING` list the two sets.

`Error::TimedOut` is not retried, and neither is `Cancelled`.
Only `Error::Ocx` and `Error::Exited` can qualify.
A permanent failure is called once:

```rust-run
// doc: retry_permanent
use std::cell::Cell;

use ocx_sdk::retry::{self, RetryPolicy};
use ocx_sdk::{Error, GlobalOptions, Ocx, PackagePullArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?.with_globals(GlobalOptions::new().with_offline(true));
    let pull = PackagePullArgs::new(["registry.example.invalid/tool:1"]);
    let calls = Cell::new(0_u32);
    let result = retry::run(&RetryPolicy::default(), || {
        calls.set(calls.get() + 1);
        ocx.package_pull(&pull)
    });
    println!("calls: {}", calls.get());
    if let Err(error) = &result {
        println!("retryable: {}", retry::is_retryable(error));
    }
    Ok(())
}
```

<!-- output: retry_permanent -->
```text
calls: 1
retryable: false
```

## Tune the policy {#policy}

The default policy makes 3 attempts in total, the first call included.
The first wait is 1 second, doubles each time up to 30 seconds, and uses full
jitter.
Each setter changes one value:

- `with_attempts` sets the total attempts. `0` counts as `1`.
- `with_initial_delay` and `with_max_delay` set the first wait and the cap.
- `with_jitter(false)` makes each wait exactly the bound.
- `with_cancel` takes a `CancelToken`.
  Firing it ends a wait early with `Error::Cancelled`.
- `with_sleep` replaces the real wait, so a test runs without delay.

`RetryPolicy::delay` gives the wait before a given retry.
When the policy gives up, `run` returns the error of the last attempt unchanged.

To bound one call, set `Limits::timeout` through `Ocx::with_limits`.
Each attempt of a retried call has its own deadline.

## See also

- [Provide an ocx binary](bootstrap.md): errors of `discover` and `ensure`.
- [Configure a session](session-config.md): variables for the `ocx` child.
- [Reproduce a toolchain in CI](reproducible-ci.md): fail a job on drift.
