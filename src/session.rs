//! Session configuration: typed environment settings applied to an [`Ocx`](crate::Ocx).

use std::ffi::OsString;

use crate::Ocx;
use crate::env::{self, EnvName};

/// An ordered list of environment pairs for the children of an [`Ocx`].
///
/// `Session` has only a redacting `Debug`; it does not implement `Display`.
// The third field is whether `Debug` hides the value.
#[derive(Clone, Default)]
pub struct Session {
    pairs: Vec<(OsString, OsString, bool)>,
}

impl Session {
    /// An empty session.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends one pair. `Debug` still redacts the value when the name is a secret public variable.
    #[must_use]
    pub fn var(mut self, name: EnvName, value: impl Into<OsString>) -> Self {
        let redact = env::is_secret(name.as_str());
        self.pairs.push((OsString::from(name.as_str()), value.into(), redact));
        self
    }

    /// Appends one pair whose value `Debug` always redacts, in the session and in the [`Ocx`] it is applied to.
    ///
    /// Redaction covers `Debug` only. A secret that the child itself prints on stderr stays in the `stderr` of
    /// [`Error::Exited`](crate::Error::Exited).
    #[must_use]
    pub fn secret(mut self, name: EnvName, value: impl Into<OsString>) -> Self {
        self.pairs.push((OsString::from(name.as_str()), value.into(), true));
        self
    }

    /// Calls [`Ocx::with_secret_env`] for a secret pair and [`Ocx::with_env`] for the others, once per pair, in
    /// insertion order. A name set twice keeps the last write.
    #[must_use]
    pub fn apply(&self, ocx: Ocx) -> Ocx {
        self.pairs.iter().fold(ocx, |ocx, (name, value, redact)| {
            if *redact {
                ocx.with_secret_env(name.clone(), value.clone())
            } else {
                ocx.with_env(name.clone(), value.clone())
            }
        })
    }
}

impl std::fmt::Debug for Session {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut list = formatter.debug_list();
        for (name, value, redact) in &self.pairs {
            if *redact {
                list.entry(&(name, "<redacted>"));
            } else {
                list.entry(&(name, value));
            }
        }
        list.finish()
    }
}

#[cfg(test)]
mod tests;
