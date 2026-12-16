//! Finds an acceptable `ocx` without any network access: the pin, then `PATH`, then the cache. It may move a cache
//! entry that is unusable aside, and the cache's owner check briefly creates and removes a probe file in the SDK's
//! own directory.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::cache::{Cache, Hooks, real_rename};
use super::seam::is_sentinel;
use super::version::{Core, parse_core};
use super::{Error, Found, Options, Source};
use crate::{Ocx, contract};

const BUSY_ATTEMPTS: u64 = 5;

fn executable() -> &'static str {
    if cfg!(windows) { "ocx.exe" } else { "ocx" }
}

/// Why a candidate was turned down; the handshake failure, when there was one, is kept as the cause.
pub(super) struct Rejection {
    pub(super) reason: String,
    pub(super) source: Option<crate::Error>,
}

impl From<String> for Rejection {
    fn from(reason: String) -> Self {
        Self { reason, source: None }
    }
}

impl From<crate::Error> for Rejection {
    fn from(error: crate::Error) -> Self {
        Self {
            reason: error.to_string(),
            source: Some(error),
        }
    }
}

/// The points of [`discover_with`] where tests act as another user who swaps the cache directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    /// A cache candidate is about to have its directory checked again, before anything runs.
    BeforeRecheck,
    /// The handshake of a cache candidate is about to run.
    Handshake,
}

/// Runs the candidates in order. The pin decides alone; a rejected `PATH` or cache candidate is skipped.
/// The cache is read only when its directories pass the checks of [`Cache::trusted_versions`]; otherwise it is
/// skipped without an error. Each cache candidate is accepted only while `<root>/ocx-sdk` is still the directory that
/// was checked; a swapped directory ends the cache like an untrusted one.
pub(super) fn discover(options: &Options) -> Result<Found, Error> {
    discover_with(options, &|_| {})
}

/// [`discover`], calling `at` at each [`Stage`] of a cache candidate.
pub(super) fn discover_with(options: &Options, at: &dyn Fn(Stage)) -> Result<Found, Error> {
    if let Some(pin) = options.variable("OCX_BINARY_PIN") {
        let path = std::path::absolute(&pin).unwrap_or_else(|_| PathBuf::from(&pin));
        return accept(&path, Source::Pin, options).map_err(|Rejection { reason, source }| Error::PinRejected {
            path,
            reason,
            source,
        });
    }
    let mut rejected = Vec::new();
    let cache = Cache::resolve(options)
        .ok()
        .and_then(|cache| Some((cache.trusted_versions().ok().flatten()?, cache)));
    let candidates = path_candidate(options)
        .map(|path| (path, Source::Path))
        .into_iter()
        .chain(
            cache
                .iter()
                .flat_map(|(trusted, _)| cache_candidates(&trusted.versions))
                .map(|path| (path, Source::Cache)),
        );
    for (path, source) in candidates {
        let checked = match (&cache, source) {
            (Some((trusted, cache)), Source::Cache) => {
                // A swapped cache directory is skipped silently, like one that failed the checks to begin with.
                at(Stage::BeforeRecheck);
                if trusted.recheck().is_err() {
                    continue;
                }
                let checked = drop_unusable(cache, &path, at)
                    .map_err(Rejection::from)
                    .and_then(|()| accept(&path, source, options));
                if checked.is_ok() && trusted.recheck().is_err() {
                    continue;
                }
                checked
            }
            _ => accept(&path, source, options),
        };
        match checked {
            Ok(found) => return Ok(found),
            Err(rejection) => rejected.push((path, rejection.reason)),
        }
    }
    Err(Error::NotFound { rejected })
}

/// The first absolute `PATH` entry holding an `ocx`; relative and empty entries are skipped by `locate`.
fn path_candidate(options: &Options) -> Option<PathBuf> {
    let path = options
        .variable("PATH")
        .or_else(|| cfg!(windows).then(|| options.variable("Path")).flatten())?;
    let environment: [(OsString, OsString); 1] = [(OsString::from("PATH"), path)];
    crate::runtime::locate(&environment, executable()).ok()
}

/// The installed versions below `versions`, newest core version first. Reads only.
fn cache_candidates(versions: &Path) -> Vec<PathBuf> {
    let Ok(target) = super::target::host() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(versions) else {
        return Vec::new();
    };
    let mut found: Vec<(Core, String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let binary = entry.path().join(target).join(executable());
            Some((parse_core(&name)?, name, binary)).filter(|(.., binary)| binary.is_file())
        })
        .collect();
    found.sort_by(|left, right| (&right.0, &right.1).cmp(&(&left.0, &left.1)));
    found.into_iter().map(|(.., binary)| binary).collect()
}

/// A cache entry that has no `source.json`, no longer matches it, or does not run is renamed aside and skipped.
fn drop_unusable(cache: &Cache, binary: &Path, at: &dyn Fn(Stage)) -> Result<(), String> {
    let Some(entry) = binary.parent() else {
        return Err("the cache entry has no directory".to_owned());
    };
    let spawn = |binary: &Path| {
        at(Stage::Handshake);
        Ocx::new(binary)?.handshake().map(drop)
    };
    let hooks = Hooks {
        spawn: &spawn,
        rename: &real_rename,
    };
    if cache.usable(entry, &hooks) {
        return Ok(());
    }
    cache.move_aside(entry, &hooks).map_err(|error| error.to_string())?;
    Err("the cache entry does not match its source.json or does not run; it was moved aside".to_owned())
}

/// Accepts a binary that runs, reports a fitting version and carries the contract map this SDK was generated for.
/// The error is the reason it was rejected.
fn accept(path: &Path, source: Source, options: &Options) -> Result<Found, Rejection> {
    // `cmd.exe` would interpret the file, so a batch pin is refused before anything runs it.
    if path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| ["bat", "cmd"].iter().any(|batch| extension.eq_ignore_ascii_case(batch)))
    {
        return Err("a batch file is not an ocx binary; name the executable"
            .to_owned()
            .into());
    }
    let ocx = Ocx::new(path)?;
    let handshake = handshake_retrying_busy(&ocx)?;
    check_version(&handshake.version, options)?;
    check_contract(&handshake.contract)?;
    Ok(Found::new(ocx, handshake.version, source))
}

/// A binary a concurrent writer has only just closed can still refuse to start with `ETXTBSY`; that clears in
/// milliseconds, so the handshake is retried a few times before the candidate is rejected.
fn handshake_retrying_busy(ocx: &Ocx) -> Result<crate::Handshake, crate::Error> {
    let mut attempt = 1;
    loop {
        match ocx.handshake() {
            Err(crate::Error::Spawn(error))
                if error.kind() == std::io::ErrorKind::ExecutableFileBusy && attempt < BUSY_ATTEMPTS =>
            {
                std::thread::park_timeout(Duration::from_millis(25 * attempt));
                attempt += 1;
            }
            other => return other,
        }
    }
}

fn core_of(what: &str, version: &str) -> Result<Core, String> {
    parse_core(version).ok_or_else(|| format!("{what} `{version}` is not a version `X.Y.Z`"))
}

fn check_version(found: &str, options: &Options) -> Result<(), String> {
    let core = core_of("the reported version", found)?;
    if let Some(wanted) = options.version() {
        if is_sentinel(&wanted) {
            return Err(format!(
                "the requested version `{wanted}` names a release channel, which only a download can resolve"
            ));
        }
        let wanted_core = core_of("the requested version", &wanted)?;
        if core != wanted_core {
            return Err(format!("version {found} is not the requested {wanted}"));
        }
    }
    if let Some(minimum) = options.min_version()
        && core < core_of("the minimum version", minimum)?
    {
        return Err(format!("version {found} is below the minimum {minimum}"));
    }
    Ok(())
}

/// Every contract version this SDK was generated for must be present and equal; entries it does not know are fine.
fn check_contract(found: &crate::types::ContractVersions) -> Result<(), String> {
    let mut mismatches = Vec::new();
    let mut compare = |subject: String, expected: u32, found: Option<i64>| {
        if found != Some(i64::from(expected)) {
            let found = found.map_or_else(|| "missing".to_owned(), |version| version.to_string());
            mismatches.push(format!("{subject}: expected {expected}, found {found}"));
        }
    };
    compare("errors".to_owned(), contract::ERRORS, Some(found.errors));
    for (name, expected) in contract::COMMANDS {
        compare(
            format!("command `{name}`"),
            *expected,
            found.commands.get(*name).copied(),
        );
    }
    for (name, expected) in contract::REPORTS {
        compare(format!("report `{name}`"), *expected, found.reports.get(*name).copied());
    }
    if mismatches.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "its contract differs from this SDK's: {}",
            mismatches.join("; ")
        ))
    }
}
