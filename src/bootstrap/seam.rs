//! The crate-private data the network half and the install half of bootstrap exchange.

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

use super::error::display_url;

/// The version text that asks the manifest for its newest stable row instead of naming a version.
pub(super) const LATEST: &str = "latest";
/// The version text that asks the manifest for its newest row on the next track.
pub(super) const LATEST_NEXT: &str = "latest-next";

/// Whether `version` names a channel head the manifest resolves, not a version.
pub(super) fn is_sentinel(version: &str) -> bool {
    matches!(version, LATEST | LATEST_NEXT)
}

/// The archive formats the release pipeline publishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ArchiveKind {
    TarGz,
    Zip,
}

/// Every option resolved to its final value: explicit setter, then environment snapshot, then default.
#[derive(Clone)]
pub(super) struct Resolved {
    pub(super) dist_url: String,
    pub(super) mirror_url: Option<String>,
    pub(super) ca_bundle: Option<OsString>,
    /// The exact version to download.
    pub(super) version: String,
    /// The release target triple, msvc standing in for gnullvm.
    pub(super) target: String,
    /// The snapshot proxy variables are read from.
    pub(super) environment: Vec<(OsString, OsString)>,
    pub(super) cache_root: PathBuf,
}

impl fmt::Debug for Resolved {
    /// The environment snapshot is listed by variable name only: its values may be credentials.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Resolved")
            .field("dist_url", &display_url(&self.dist_url))
            .field("mirror_url", &self.mirror_url.as_deref().map(display_url))
            .field("ca_bundle", &self.ca_bundle)
            .field("version", &self.version)
            .field("target", &self.target)
            .field("environment", &super::error::Names(&self.environment))
            .field("cache_root", &self.cache_root)
            .finish()
    }
}

/// One row of the manifest, chosen by version and target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    pub(super) version: String,
    pub(super) tag: String,
    pub(super) filename: String,
    /// The archive URL after the mirror rewrite.
    pub(super) url: String,
    /// Lower-case hex SHA-256 of the archive.
    pub(super) sha256: String,
    pub(super) kind: ArchiveKind,
}
