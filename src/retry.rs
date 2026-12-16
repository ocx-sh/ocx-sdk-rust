//! Retry of calls that `ocx` marks retryable.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::{Duration, Instant};

use crate::{CancelToken, Error, contract};

/// The exit status `ocx` uses for a temporary failure.
const TEMP_FAIL: i32 = 75;

/// How long one `park_timeout` call lasts, so a cancel ends a wait well inside its 50 ms contract.
const SLICE: Duration = Duration::from_millis(10);

/// How often, and how long to wait between attempts, a failed call is retried.
///
/// The default is 3 attempts in total, a 1 s first wait that doubles up to a 30 s cap, full jitter, no retry of
/// state-changing commands, no cancel token and real waiting.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct RetryPolicy {
    attempts: u32,
    initial_delay: Duration,
    max_delay: Duration,
    jitter: bool,
    mutating: bool,
    cancel: Option<CancelToken>,
    sleep: Option<fn(Duration)>,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            attempts: 3,
            initial_delay: Duration::from_secs(1),
            max_delay: Duration::from_secs(30),
            jitter: true,
            mutating: false,
            cancel: None,
            sleep: None,
        }
    }
}

impl RetryPolicy {
    /// Total attempts, the first call included. `0` counts as `1`.
    #[must_use]
    pub fn with_attempts(mut self, attempts: u32) -> Self {
        self.attempts = attempts;
        self
    }

    /// The wait before the first retry.
    #[must_use]
    pub fn with_initial_delay(mut self, delay: Duration) -> Self {
        self.initial_delay = delay;
        self
    }

    /// The longest wait between two attempts.
    #[must_use]
    pub fn with_max_delay(mut self, delay: Duration) -> Self {
        self.max_delay = delay;
        self
    }

    /// Whether each wait is drawn from `[0, bound]` instead of being exactly the bound.
    #[must_use]
    pub fn with_jitter(mut self, jitter: bool) -> Self {
        self.jitter = jitter;
        self
    }

    /// Whether commands that change state outside the local cache are retried.
    #[must_use]
    pub fn with_mutating(mut self, mutating: bool) -> Self {
        self.mutating = mutating;
        self
    }

    /// A token that ends a wait early with [`Error::Cancelled`].
    #[must_use]
    pub fn with_cancel(mut self, cancel: CancelToken) -> Self {
        self.cancel = Some(cancel);
        self
    }

    /// Replaces the real wait, so a test runs without delay.
    #[must_use]
    pub fn with_sleep(mut self, sleep: fn(Duration)) -> Self {
        self.sleep = Some(sleep);
        self
    }

    /// The exact decision [`run`] makes after a failed attempt.
    ///
    /// True only when [`is_retryable`] holds and the command the error itself names may be retried: a command
    /// unknown to the generated `contract::COMMANDS`, or an empty one, never is; one in `contract::PASSTHROUGH`
    /// never is; one in `contract::MUTATING` only after [`RetryPolicy::with_mutating`].
    #[must_use]
    pub fn should_retry(&self, error: &Error) -> bool {
        let command = match error {
            Error::Ocx(document) => document.command.as_str(),
            Error::Exited { command, .. } => command,
            _ => return false,
        };
        is_retryable(error) && self.allows(command)
    }

    /// The wait before retry number `retry`, counted from 1.
    ///
    /// The bound is `min(max_delay, initial_delay * 2^(retry - 1))`, saturating. With jitter the wait is drawn from
    /// `[0, bound]`; without, it is the bound.
    #[must_use]
    pub fn delay(&self, retry: u32) -> Duration {
        let mut bound = self.initial_delay.min(self.max_delay);
        for _ in 1..retry {
            if bound.is_zero() || bound >= self.max_delay {
                break;
            }
            bound = bound.saturating_mul(2).min(self.max_delay);
        }
        if self.jitter { jittered(bound) } else { bound }
    }

    fn allows(&self, command: &str) -> bool {
        let known = contract::COMMANDS.iter().any(|(name, _)| *name == command);
        known && !contract::PASSTHROUGH.contains(&command) && (self.mutating || !contract::MUTATING.contains(&command))
    }

    fn is_cancelled(&self) -> bool {
        self.cancel.as_ref().is_some_and(CancelToken::is_cancelled)
    }

    /// Waits `delay` in slices; [`Error::Cancelled`] as soon as the token fires.
    fn wait(&self, delay: Duration) -> Result<(), Error> {
        if let Some(sleep) = self.sleep {
            if self.is_cancelled() {
                return Err(Error::Cancelled);
            }
            sleep(delay);
        } else {
            let mut remaining = delay;
            while !remaining.is_zero() && !self.is_cancelled() {
                let started = Instant::now();
                std::thread::park_timeout(remaining.min(SLICE));
                remaining = remaining.saturating_sub(started.elapsed());
            }
        }
        if self.is_cancelled() {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }
}

/// A point in `[0, bound)`, from a fraction the standard library's per-process random hasher keys supply.
///
/// This is jitter to spread retries, not a random source for anything else: it is not cryptographic, and its
/// distribution is not promised to be uniform.
fn jittered(bound: Duration) -> Duration {
    // No input is hashed; the finished empty hasher still carries the random keys.
    let bits = RandomState::new().build_hasher().finish();
    // The top 53 bits convert to `f64` exactly, and dividing by 2^53 leaves a fraction below 1.
    let fraction = (bits >> 11) as f64 / (1_u64 << 53) as f64;
    Duration::try_from_secs_f64(bound.as_secs_f64() * fraction).unwrap_or(bound)
}

/// Whether `ocx` marked the failure retryable, whatever the command.
///
/// True for [`Error::Ocx`] whose document says `retryable`, and for [`Error::Exited`] with status 75. False for
/// every other variant, and the message text is never read. It does not look at the command; use
/// [`RetryPolicy::should_retry`] for the decision [`run`] makes.
#[must_use]
pub fn is_retryable(error: &Error) -> bool {
    match error {
        Error::Ocx(document) => document.error.retryable,
        Error::Exited { status, .. } => *status == Some(TEMP_FAIL),
        _ => false,
    }
}

/// Calls `call` until it succeeds, fails for good, or the policy's attempts are spent.
///
/// A failed attempt is retried exactly when [`RetryPolicy::should_retry`] says so, after [`RetryPolicy::delay`].
///
/// # Errors
///
/// The error of the last attempt, unchanged; [`Error::Cancelled`] when the policy's cancel token fires during a
/// wait, before another call is made.
pub fn run<T>(policy: &RetryPolicy, mut call: impl FnMut() -> Result<T, Error>) -> Result<T, Error> {
    let attempts = policy.attempts.max(1);
    let mut attempt = 1_u32;
    loop {
        match call() {
            Ok(value) => return Ok(value),
            Err(error) if attempt < attempts && policy.should_retry(&error) => {
                policy.wait(policy.delay(attempt))?;
                attempt += 1;
            }
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests;
