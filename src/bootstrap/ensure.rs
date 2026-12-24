//! `ensure`: discover first, then download, verify and install when nothing acceptable exists (or `force` is set).

use std::ffi::OsString;
use std::path::Path;

use super::cache::{Cache, Hooks, Install, Installed, default_root, real_rename};
use crate::Ocx;
use crate::bootstrap::discover::discover;
use crate::bootstrap::http::Client;
use crate::bootstrap::seam::{LATEST, LATEST_NEXT, Resolved};
use crate::bootstrap::{Channel, Error, Found, Options, Source, TESTED_OCX, archive, manifest, target};

/// How often a download installs or adopts an entry that another installer keeps changing before it gives up.
const ROUNDS: usize = 3;

/// Which version a download asks the manifest for.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::bootstrap) enum Wanted {
    /// The version named by `with_version` or `OCX_INSTALL_VERSION`.
    Exact(String),
    /// The newest row of the channel set by `with_channel`.
    Latest(Channel),
    /// The version this SDK release was tested against.
    Tested,
}

/// The explicit version, else the channel's latest, else [`TESTED_OCX`].
pub(in crate::bootstrap) fn wanted(options: &Options) -> Wanted {
    match (options.version(), options.channel()) {
        (Some(version), _) => Wanted::Exact(version),
        (None, Some(channel)) => Wanted::Latest(channel),
        (None, None) => Wanted::Tested,
    }
}

impl Wanted {
    /// The text the manifest step receives as the version to select.
    pub(in crate::bootstrap) fn selector(&self) -> String {
        match self {
            Self::Exact(version) => version.clone(),
            Self::Latest(Channel::Next) => LATEST_NEXT.to_owned(),
            Self::Latest(_) => LATEST.to_owned(),
            Self::Tested => TESTED_OCX.to_owned(),
        }
    }
}

/// Runs [`discover`] unless `force`; downloads only when it finds nothing. A rejected pin never reaches the network.
pub(in crate::bootstrap) fn ensure(options: &Options) -> Result<Found, Error> {
    if let Ok(cache) = Cache::resolve(options) {
        cache.sweep_leftovers();
    }
    if !options.force() {
        match discover(options) {
            Err(Error::NotFound { .. }) => {}
            other => return other,
        }
    }
    download(options)
}

fn download(options: &Options) -> Result<Found, Error> {
    download_with(options, &|_| {})
}

/// [`download`], calling `after_install` between the install and the acceptance run, where tests act as a second
/// installer.
pub(in crate::bootstrap) fn download_with(
    options: &Options,
    after_install: &dyn Fn(&Installed),
) -> Result<Found, Error> {
    let cache = Cache::resolve(options)?;
    let wanted = wanted(options);
    let target = target::host()?;
    // Both checks run before the first connection, so a refused version or root costs no request.
    if let Wanted::Exact(version) = &wanted {
        cache.entry(version, target)?;
    }
    cache.prepare()?;

    let resolved = Resolved {
        dist_url: options.dist_url(),
        mirror_url: options.mirror_url(),
        ca_bundle: options.ca_bundle(),
        version: wanted.selector(),
        target: target.to_owned(),
        environment: options.environment(),
        cache_root: cache_root(options),
    };
    let client = Client::new(&resolved)?;
    let row = manifest::fetch_row(&client, &resolved)?;

    let spawn = |binary: &Path| Ocx::new(binary)?.handshake().map(drop);
    let hooks = Hooks {
        spawn: &spawn,
        rename: &real_rename,
    };
    let install = |force: bool| {
        cache.install(
            &Install {
                version: &row.version,
                target,
                archive_sha256: &row.sha256,
                url: &row.url,
                force,
                // Windows refuses to rename a directory while a file in it is open or running.
                in_place_when_blocked: cfg!(windows),
            },
            |binary| {
                // Beside the binary, so it is deleted before the staging directory becomes the entry.
                let archive_file = binary.with_file_name("ocx.download");
                manifest::download(&client, &row, &archive_file)?;
                archive::extract_binary(&archive_file, row.kind, binary)?;
                std::fs::remove_file(&archive_file).map_err(|source| Error::Io {
                    path: archive_file,
                    source,
                })
            },
            &hooks,
        )
    };

    // A concurrent forcing installer can rename this call's entry aside between its install and the run. The call
    // then adopts the entry that is there now, or installs once more; it never forces again, so forcing callers
    // converge instead of replacing each other's entries.
    let mut force = options.force();
    let mut last_handshake = String::new();
    for _ in 0..ROUNDS {
        let installed = install(force)?;
        after_install(&installed);
        installed.trusted.recheck()?;
        match accept(options, &installed.binary, &row.version) {
            Err(Error::Incompatible { reason, source, .. }) if installed.changed() || was_missing(source.as_ref()) => {
                force = false;
                last_handshake = reason;
            }
            accepted => {
                let found = accepted?.with_source(if installed.reused {
                    Source::Cache
                } else {
                    Source::Download
                });
                // The handshake ran a binary below `<root>/ocx-sdk`; it must still be the directory that was checked.
                installed.trusted.recheck()?;
                return Ok(hand_off_ca(found, options, resolved.ca_bundle));
            }
        }
    }
    // The suffix of the cache error's message sends the reader to `with_cache_dir`; this reason is transient, so it
    // says to retry first and names the other process as the cause that is worth fixing.
    Err(Error::Cache {
        path: cache.entry(&row.version, target)?,
        reason: format!(
            "the cache entry kept changing while it was checked (last handshake: {last_handshake}); retry the call. \
             If it keeps happening, another process is rewriting the entry"
        ),
    })
}

/// Whether the binary was not at its path when it was started. It ran before it was placed, so another installer was
/// replacing it. [`Installed::changed`] misses that on Windows once the replacement is complete, because a directory
/// has no identity there.
fn was_missing(source: Option<&crate::Error>) -> bool {
    matches!(source, Some(crate::Error::Spawn(error)) if error.kind() == std::io::ErrorKind::NotFound)
}

/// Gives the child the bundle bootstrap trusted, unless the caller's snapshot already names `OCX_EXTRA_CA_CERTS`.
pub(in crate::bootstrap) fn hand_off_ca(found: Found, options: &Options, bundle: Option<OsString>) -> Found {
    match bundle {
        Some(bundle) if options.variable("OCX_EXTRA_CA_CERTS").is_none() => found.with_extra_ca_certs(bundle),
        _ => found,
    }
}

/// Runs the discovery acceptance checks (version, floor, contract map) on the installed binary by pinning it.
/// The version it must report is `version` of the manifest row that was installed, so a request for the
/// latest release is judged by the release it resolved to.
fn accept(options: &Options, binary: &Path, version: &str) -> Result<Found, Error> {
    let mut environment = options.environment();
    environment.push((OsString::from("OCX_BINARY_PIN"), binary.as_os_str().to_owned()));
    let pinned = options.clone().with_version(version).with_environment(environment);
    discover(&pinned).map_err(|error| match error {
        Error::PinRejected { path, reason, source } => Error::Incompatible { path, reason, source },
        other => other,
    })
}

/// The root [`Cache::resolve`] chose; the manifest step may stage downloads below it.
fn cache_root(options: &Options) -> std::path::PathBuf {
    let root = options
        .cache_dir()
        .map(Path::to_path_buf)
        .or_else(|| default_root(std::env::consts::OS, |name| options.variable(name)))
        .unwrap_or_default();
    std::path::absolute(&root).unwrap_or(root)
}
