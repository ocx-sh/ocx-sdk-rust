use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

/// `url` as it may appear in an error, a log or `source.json`: no userinfo, no query, no fragment.
pub(super) fn display_url(url: &str) -> String {
    let (scheme, rest) = url.split_once("://").map_or(("", url), |(scheme, rest)| (scheme, rest));
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (authority, path) = rest
        .split_at_checked(rest.find('/').unwrap_or(rest.len()))
        .unwrap_or((rest, ""));
    let host = authority.rsplit('@').next().unwrap_or_default();
    let separator = if scheme.is_empty() { "" } else { "://" };
    format!("{scheme}{separator}{host}{path}")
}

/// Whether the authority of `url` carries userinfo (`user:password@host`).
pub(super) fn has_userinfo(url: &str) -> bool {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#'])
        .next()
        .is_some_and(|authority| authority.contains('@'))
}

/// `Debug` for an environment snapshot: the variable names, every value a fixed placeholder.
pub(super) struct Names<'a>(pub(super) &'a [(OsString, OsString)]);

impl fmt::Debug for Names<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_map()
            .entries(self.0.iter().map(|(name, _)| (name, "<redacted>")))
            .finish()
    }
}

/// Why bootstrap could not provide an `ocx` binary.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// No acceptable binary exists; each rejected candidate comes with its reason.
    NotFound { rejected: Vec<(PathBuf, String)> },
    /// `OCX_BINARY_PIN` names a binary that cannot be used.
    PinRejected {
        path: PathBuf,
        reason: String,
        source: Option<crate::Error>,
    },
    /// A binary was found but its handshake failed or its contract differs.
    Incompatible {
        path: PathBuf,
        reason: String,
        source: Option<crate::Error>,
    },
    /// A URL does not use `https`.
    NotHttps { url: String },
    /// A dist or mirror URL carries a user name or password; the URL shown here has none.
    UrlCredentials { url: String },
    /// The connection failed.
    Network {
        url: String,
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A proxy variable holds an unusable value.
    Proxy { variable: String, reason: String },
    /// The CA bundle cannot be read or holds no certificate.
    CaBundle { path: PathBuf, reason: String },
    /// The server answered with an error status.
    Http { url: String, status: u16 },
    /// The manifest is not the document the installer reads.
    Manifest { url: String, reason: String },
    /// The manifest has no row for the version and target.
    NoRelease { version: String, target: String },
    /// A download does not hash to the expected digest.
    ChecksumMismatch {
        url: String,
        expected: String,
        found: String,
    },
    /// A download or an archive entry passed its size cap.
    TooLarge { what: String, limit: u64 },
    /// No release archive exists for this operating system and architecture.
    UnsupportedPlatform { os: String, arch: String },
    /// The archive is neither `.tar.gz` nor `.zip`.
    UnsupportedArchive { filename: String },
    /// The archive does not hold exactly one `ocx` file.
    Archive {
        reason: String,
        source: Option<std::io::Error>,
    },
    /// The cache root or an install step is unusable.
    Cache { path: PathBuf, reason: String },
    /// A file operation failed.
    Io { path: PathBuf, source: std::io::Error },
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { rejected } if rejected.is_empty() => write!(
                formatter,
                "no ocx binary was found through OCX_BINARY_PIN, PATH or the bootstrap cache; install ocx, or call \
                 `bootstrap::ensure` to download one"
            ),
            Self::NotFound { rejected } => {
                write!(formatter, "no usable ocx binary was found; rejected: ")?;
                for (index, (path, reason)) in rejected.iter().enumerate() {
                    let separator = if index == 0 { "" } else { "; " };
                    write!(formatter, "{separator}`{}`: {reason}", path.display())?;
                }
                write!(
                    formatter,
                    "; install a fitting ocx, or call `bootstrap::ensure` to download one"
                )
            }
            Self::PinRejected { path, reason, .. } => write!(
                formatter,
                "OCX_BINARY_PIN names `{}`, which cannot be used: {reason}; fix the path or unset OCX_BINARY_PIN",
                path.display()
            ),
            Self::Incompatible { path, reason, .. } => write!(
                formatter,
                "`{}` cannot be used: {reason}; install an ocx release this SDK supports",
                path.display()
            ),
            Self::NotHttps { url } => write!(
                formatter,
                "`{url}` is not an https URL; bootstrap downloads over https only, so use an https URL"
            ),
            Self::UrlCredentials { url } => write!(
                formatter,
                "`{url}` carries a user name or password; bootstrap does not send credentials in a URL, so remove them \
                 from the URL"
            ),
            Self::Network { url, source } => write!(
                formatter,
                "cannot reach `{url}`: {source}; check the network, the HTTPS_PROXY and NO_PROXY variables and the CA \
                 bundle (`with_ca_bundle`)"
            ),
            Self::Proxy { variable, reason } => {
                write!(
                    formatter,
                    "{variable} is not a usable proxy: {reason}; fix or unset {variable}"
                )
            }
            Self::CaBundle { path, reason } => write!(
                formatter,
                "the CA bundle `{}` cannot be used: {reason}; fix the file named by `with_ca_bundle` or \
                 OCX_INSTALL_CA_BUNDLE",
                path.display()
            ),
            Self::Http { url, status } => write!(
                formatter,
                "`{url}` answered with HTTP status {status}; check the URL (`with_dist_url` or `with_mirror_url`)"
            ),
            Self::Manifest { url, reason } => write!(
                formatter,
                "the manifest at `{url}` is not usable: {reason}; check the dist URL (`with_dist_url`)"
            ),
            Self::NoRelease { version, target } => write!(
                formatter,
                "the manifest has no release `{version}` for `{target}`; name another version (`with_version`) or a \
                 channel (`with_channel`)"
            ),
            Self::ChecksumMismatch { url, expected, found } => write!(
                formatter,
                "the download from `{url}` hashes to {found}, expected {expected}; nothing was installed, so retry or \
                 check the mirror (`with_mirror_url`)"
            ),
            Self::TooLarge { what, limit } => write!(
                formatter,
                "{what} is larger than the limit of {limit} bytes and was not used; check that the URL names an ocx \
                 release"
            ),
            Self::UnsupportedPlatform { os, arch } => write!(
                formatter,
                "no ocx release exists for {os} on {arch}; install ocx yourself and set OCX_BINARY_PIN to it"
            ),
            Self::UnsupportedArchive { filename } => write!(
                formatter,
                "the release archive `{filename}` is neither .tar.gz nor .zip; check the dist URL (`with_dist_url`)"
            ),
            Self::Archive { reason, source } => {
                write!(formatter, "the release archive is not usable: {reason}")?;
                if let Some(source) = source {
                    write!(formatter, ": {source}")?;
                }
                write!(formatter, "; check the download source")
            }
            Self::Cache { path, reason } if path.as_os_str().is_empty() => write!(formatter, "{reason}"),
            Self::Cache { path, reason } => write!(
                formatter,
                "the bootstrap cache at `{}` cannot be used: {reason}; fix it, or name another directory with \
                 `with_cache_dir`",
                path.display()
            ),
            Self::Io { path, source } => write!(
                formatter,
                "cannot access `{}`: {source}; check that the path exists and that you may write there",
                path.display()
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::PinRejected { source, .. } | Self::Incompatible { source, .. } => {
                source.as_ref().map(|error| error as &(dyn std::error::Error + 'static))
            }
            Self::Network { source, .. } => Some(source.as_ref()),
            Self::Archive { source, .. } => source.as_ref().map(|error| error as &(dyn std::error::Error + 'static)),
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}
