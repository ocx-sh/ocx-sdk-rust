use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::Ocx;

/// Where an accepted binary came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Source {
    /// `OCX_BINARY_PIN`.
    Pin,
    /// The first `ocx` on `PATH`.
    Path,
    /// The bootstrap cache.
    Cache,
    /// A download made by this call.
    Download,
}

/// An `ocx` binary that passed the acceptance checks.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Found {
    /// Holds the absolute path and the handshake the acceptance run already made.
    ocx: Ocx,
    version: String,
    source: Source,
    /// The CA bundle a download used; handed to the child as `OCX_EXTRA_CA_CERTS` unless the caller set that.
    extra_ca_certs: Option<OsString>,
}

impl Found {
    pub(super) fn new(ocx: Ocx, version: String, source: Source) -> Self {
        Self {
            ocx,
            version,
            source,
            extra_ca_certs: None,
        }
    }

    /// The same binary, reported as coming from `source`.
    pub(super) fn with_source(mut self, source: Source) -> Self {
        self.source = source;
        self
    }

    /// Records the bundle bootstrap trusted, as an absolute path because the child may run elsewhere.
    pub(super) fn with_extra_ca_certs(mut self, bundle: OsString) -> Self {
        self.extra_ca_certs = Some(std::path::absolute(&bundle).map_or(bundle, PathBuf::into_os_string));
        self
    }

    /// The absolute path of the binary.
    #[must_use]
    pub fn path(&self) -> &Path {
        self.ocx.binary()
    }

    /// The version the binary reported.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Where the binary came from.
    #[must_use]
    pub fn source(&self) -> Source {
        self.source
    }

    /// An [`Ocx`] for the binary that reuses the handshake already run.
    ///
    /// When bootstrap trusted a CA bundle to download it, the child gets that bundle as `OCX_EXTRA_CA_CERTS`,
    /// unless the environment snapshot already set that variable.
    #[must_use]
    pub fn into_ocx(self) -> Ocx {
        match self.extra_ca_certs {
            Some(bundle) => self.ocx.with_env("OCX_EXTRA_CA_CERTS", bundle),
            None => self.ocx,
        }
    }
}
