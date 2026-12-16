//! Locates an `ocx` binary, or downloads one, without changing the machine.

mod cache;
mod discover;
mod ensure;
mod error;
mod found;
mod options;

mod seam;

mod target;
mod version;

// The seam modules: `ensure` calls them, and the network pipeline implements them.
mod archive;
mod http;
mod manifest;

// One copy of the shared test helpers per crate target: both unit-test modules use it through `super::support`.
#[cfg(test)]
#[path = "../../tests/support/mod.rs"]
mod support;
#[cfg(test)]
mod tests_local;
#[cfg(test)]
mod tests_net;

pub use error::Error;
pub use found::{Found, Source};
pub use options::{Channel, Options};

/// The `ocx` version `ensure` downloads when the caller names none: the one this release was tested against.
pub const TESTED_OCX: &str = "0.7.0";

/// Finds an acceptable `ocx` from `OCX_BINARY_PIN`, `PATH` or the cache, in that order. Opens no connection.
///
/// # Errors
///
/// [`Error::PinRejected`] when the pin is unusable, [`Error::NotFound`] when no candidate is acceptable.
pub fn discover(options: &Options) -> Result<Found, Error> {
    discover::discover(options)
}

/// Runs [`discover`], then downloads, verifies and installs a binary when none was found or `force` is set.
///
/// # Errors
///
/// Every [`Error`] variant except `NotFound`, which becomes a download.
pub fn ensure(options: &Options) -> Result<Found, Error> {
    ensure::ensure(options)
}
