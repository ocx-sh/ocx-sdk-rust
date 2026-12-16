use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Path, PathBuf};

use super::error::{Names, display_url};

/// The manifest URL used when neither a setter nor `OCX_INSTALL_DIST_URL` names one.
pub(super) const DEFAULT_DIST_URL: &str = "https://setup.ocx.sh/dist.json";

/// The release stream `ensure` takes the latest version from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Channel {
    /// The latest stable release.
    Stable,
    /// The latest release on the next track.
    Next,
}

/// What `discover` and `ensure` read besides the environment snapshot.
///
/// Every value resolves as the explicit setter, then its `OCX_INSTALL_*` variable from the environment
/// snapshot, then the default. An empty variable counts as unset.
///
/// `Debug` lists the environment snapshot by variable name only, because its values may be credentials.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct Options {
    version: Option<String>,
    channel: Option<Channel>,
    dist_url: Option<String>,
    mirror_url: Option<String>,
    ca_bundle: Option<OsString>,
    min_version: Option<String>,
    cache_dir: Option<PathBuf>,
    force: Option<bool>,
    environment: Option<Vec<(OsString, OsString)>>,
}

impl fmt::Debug for Options {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Options")
            .field("version", &self.version)
            .field("channel", &self.channel)
            .field("dist_url", &self.dist_url.as_deref().map(display_url))
            .field("mirror_url", &self.mirror_url.as_deref().map(display_url))
            .field("ca_bundle", &self.ca_bundle)
            .field("min_version", &self.min_version)
            .field("cache_dir", &self.cache_dir)
            .field("force", &self.force)
            .field("environment", &self.environment.as_deref().map(Names))
            .finish()
    }
}

impl Options {
    /// Options with every value unset, so each resolves from the environment snapshot, then its default.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The exact version to download and to accept.
    #[must_use]
    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// Takes the latest version of a channel when no exact version is set.
    #[must_use]
    pub fn with_channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self
    }

    /// The `dist.json` manifest URL.
    #[must_use]
    pub fn with_dist_url(mut self, url: impl Into<String>) -> Self {
        self.dist_url = Some(url.into());
        self
    }

    /// A mirror that serves the archives as `<mirror>/<tag>/<filename>`.
    #[must_use]
    pub fn with_mirror_url(mut self, url: impl Into<String>) -> Self {
        self.mirror_url = Some(url.into());
        self
    }

    /// A PEM bundle that replaces the trust store for bootstrap downloads.
    #[must_use]
    pub fn with_ca_bundle(mut self, bundle: impl Into<OsString>) -> Self {
        self.ca_bundle = Some(bundle.into());
        self
    }

    /// The lowest acceptable core version `X.Y.Z`.
    #[must_use]
    pub fn with_min_version(mut self, version: impl Into<String>) -> Self {
        self.min_version = Some(version.into());
        self
    }

    /// The cache root, instead of the per-OS cache directory.
    #[must_use]
    pub fn with_cache_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.cache_dir = Some(dir.into());
        self
    }

    /// Installs a fresh binary even when an acceptable one exists.
    #[must_use]
    pub fn with_force(mut self, force: bool) -> Self {
        self.force = Some(force);
        self
    }

    /// The environment snapshot every variable is read from, instead of the process environment.
    #[must_use]
    pub fn with_environment(mut self, environment: Vec<(OsString, OsString)>) -> Self {
        self.environment = Some(environment);
        self
    }
}

impl Options {
    /// The snapshot: the one set by `with_environment`, else the process environment, taken now.
    pub(super) fn environment(&self) -> Vec<(OsString, OsString)> {
        self.environment
            .clone()
            .unwrap_or_else(|| std::env::vars_os().collect())
    }

    /// One variable of the snapshot; the last entry wins, and an empty value is unset.
    pub(super) fn variable(&self, name: &str) -> Option<OsString> {
        let found = match &self.environment {
            Some(snapshot) => snapshot
                .iter()
                .rev()
                .find(|(key, _)| key == OsStr::new(name))
                .map(|(_, value)| value.clone()),
            None => std::env::var_os(name),
        };
        found.filter(|value| !value.is_empty())
    }

    fn text(&self, explicit: &Option<String>, name: &str) -> Option<String> {
        explicit
            .clone()
            .or_else(|| self.variable(name).map(|value| value.to_string_lossy().into_owned()))
    }

    /// The exact version: `with_version`, else `OCX_INSTALL_VERSION`.
    pub(super) fn version(&self) -> Option<String> {
        self.text(&self.version, "OCX_INSTALL_VERSION")
    }

    /// The channel set by `with_channel`; no variable names one.
    pub(super) fn channel(&self) -> Option<Channel> {
        self.channel
    }

    /// The manifest URL: `with_dist_url`, else `OCX_INSTALL_DIST_URL`, else [`DEFAULT_DIST_URL`].
    pub(super) fn dist_url(&self) -> String {
        self.text(&self.dist_url, "OCX_INSTALL_DIST_URL")
            .unwrap_or_else(|| DEFAULT_DIST_URL.to_owned())
    }

    /// The mirror: `with_mirror_url`, else `OCX_INSTALL_MIRROR_URL`.
    pub(super) fn mirror_url(&self) -> Option<String> {
        self.text(&self.mirror_url, "OCX_INSTALL_MIRROR_URL")
    }

    /// The CA bundle: `with_ca_bundle`, else `OCX_INSTALL_CA_BUNDLE`.
    pub(super) fn ca_bundle(&self) -> Option<OsString> {
        self.ca_bundle
            .clone()
            .or_else(|| self.variable("OCX_INSTALL_CA_BUNDLE"))
    }

    /// The version floor; no variable names one.
    pub(super) fn min_version(&self) -> Option<&str> {
        self.min_version.as_deref()
    }

    /// The cache root set by `with_cache_dir`; the per-OS default is the cache's to choose.
    pub(super) fn cache_dir(&self) -> Option<&Path> {
        self.cache_dir.as_deref()
    }

    /// `with_force`, else `OCX_INSTALL_FORCE` read with the installer's truthy set, else off.
    pub(super) fn force(&self) -> bool {
        self.force.unwrap_or_else(|| {
            self.variable("OCX_INSTALL_FORCE").is_some_and(|value| {
                ["1", "true", "yes", "TRUE", "YES", "True", "Yes"]
                    .map(OsStr::new)
                    .contains(&value.as_os_str())
            })
        })
    }
}
