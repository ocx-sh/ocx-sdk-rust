//! The bootstrap cache: `<root>/ocx-sdk/v1/<version>/<target>/` holding `ocx[.exe]` and `source.json`.
//!
//! Installs stage in a `.tmp-<random>` sibling, fsync, smoke-test, then place the staging directory with one rename.
//! No lock: concurrent installers race on the rename and the loser reuses the winner's entry.
//! Spawn and rename arrive as [`Hooks`] so tests can inject `ETXTBSY` and access-denied errors.

use std::collections::hash_map::RandomState;
use std::ffi::OsString;
use std::hash::{BuildHasher as _, Hasher as _};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use sha2::{Digest as _, Sha256};

use crate::bootstrap::error::display_url;
use crate::bootstrap::{Error, Options};

/// How often a spawn failing with `ETXTBSY` is retried, and the pause between tries.
const BUSY_RETRIES: u32 = 5;
const BUSY_PAUSE: Duration = Duration::from_millis(50);
/// How often a rename or, on Windows, a delete that another process blocks is retried, and the pause between tries.
const DENIED_RETRIES: u32 = 5;
const DENIED_PAUSE: Duration = Duration::from_millis(100);
/// A `.tmp-` or `.trash-` directory this old belongs to a run that died.
const LEFTOVER_AGE: Duration = Duration::from_secs(60 * 60);

fn executable() -> &'static str {
    if cfg!(windows) { "ocx.exe" } else { "ocx" }
}

/// The per-OS cache directory, from the variables `variable` returns: `LOCALAPPDATA` on Windows,
/// `$HOME/Library/Caches` on macOS, `$XDG_CACHE_HOME` or `$HOME/.cache` elsewhere. A relative value is unset.
pub(in crate::bootstrap) fn default_root(os: &str, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |name: &str| variable(name).map(PathBuf::from).filter(|path| path.is_absolute());
    match os {
        "windows" => absolute("LOCALAPPDATA"),
        "macos" => absolute("HOME").map(|home| home.join("Library").join("Caches")),
        _ => absolute("XDG_CACHE_HOME").or_else(|| absolute("HOME").map(|home| home.join(".cache"))),
    }
}

/// What the install needs to know about the binary it places.
pub(in crate::bootstrap) struct Install<'a> {
    pub(in crate::bootstrap) version: &'a str,
    pub(in crate::bootstrap) target: &'a str,
    /// Lower-case hex SHA-256 of the archive, recorded in `source.json`.
    pub(in crate::bootstrap) archive_sha256: &'a str,
    /// The archive URL, recorded in `source.json`.
    pub(in crate::bootstrap) url: &'a str,
    /// Replace an existing entry; the old one is renamed aside, never written into.
    pub(in crate::bootstrap) force: bool,
    /// Under `force`, replace the files of the entry in place when its directory cannot be renamed aside. Set on
    /// Windows, where a running binary blocks the rename; elsewhere the failure is returned.
    pub(in crate::bootstrap) in_place_when_blocked: bool,
}

/// The two operations tests replace to inject failures.
pub(in crate::bootstrap) struct Hooks<'a> {
    /// Runs the handshake on a binary; the install treats an `ETXTBSY` spawn failure as retryable.
    pub(in crate::bootstrap) spawn: &'a dyn Fn(&Path) -> Result<(), crate::Error>,
    pub(in crate::bootstrap) rename: &'a dyn Fn(&Path, &Path) -> io::Result<()>,
}

/// [`Hooks::rename`] outside tests.
pub(in crate::bootstrap) fn real_rename(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::rename(from, to)
}

/// An entry that is in place and passed the smoke test.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::bootstrap) struct Installed {
    pub(in crate::bootstrap) entry: PathBuf,
    pub(in crate::bootstrap) binary: PathBuf,
    /// `true` when another installer's entry was adopted and nothing of this call's staging is in place.
    pub(in crate::bootstrap) reused: bool,
    /// The checks the entry's directories passed; run [`Trusted::recheck`] right before the binary is run.
    pub(in crate::bootstrap) trusted: Trusted,
    /// The identity of the entry directory when it was placed or adopted.
    identity: Identity,
    /// The identity of the source record then, read in the same step as the directory.
    record: Record,
}

impl Installed {
    /// Whether the entry is no longer the one this call placed or adopted: its binary or its source record is gone,
    /// or another installer renamed it aside and put a new directory at its path. A concurrent forcing installer does
    /// this between the install and the run. A freed inode can name a later directory, so the source record's inode
    /// and modification time must match too. Where files have no identity, only the first two show.
    pub(in crate::bootstrap) fn changed(&self) -> bool {
        let now = std::fs::symlink_metadata(&self.entry)
            .ok()
            .and_then(|metadata| identity_of(&metadata));
        !exists(&self.binary)
            || !exists(&self.entry.join("source.json"))
            || now != self.identity
            || record_of(&self.entry) != self.record
    }
}

/// A device and inode number: what names one directory for as long as it exists.
type Identity = Option<(u64, u64)>;

/// The inode and the modification time, in nanoseconds, of an entry's `source.json`.
type Record = Option<(u64, i128)>;

#[cfg(unix)]
fn record_of(entry: &Path) -> Record {
    use std::os::unix::fs::MetadataExt as _;
    let metadata = std::fs::symlink_metadata(entry.join("source.json")).ok()?;
    Some((
        metadata.ino(),
        i128::from(metadata.mtime()) * 1_000_000_000 + i128::from(metadata.mtime_nsec()),
    ))
}

#[cfg(not(unix))]
fn record_of(_: &Path) -> Record {
    None
}

/// `<root>/ocx-sdk/v1` as it stood when it passed every check, with the identity of `<root>/ocx-sdk` then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::bootstrap) struct Trusted {
    pub(in crate::bootstrap) versions: PathBuf,
    sdk: PathBuf,
    identity: Identity,
}

impl Trusted {
    /// Fails when `<root>/ocx-sdk` is no longer the directory that was checked. Run it right before a binary below
    /// it is run or returned: a user with write access to the root could swap the directory in between.
    pub(in crate::bootstrap) fn recheck(&self) -> Result<(), Error> {
        let now = std::fs::symlink_metadata(&self.sdk).map_err(|source| io_error(&self.sdk, source))?;
        if now.is_symlink() || !now.is_dir() || identity_of(&now) != self.identity {
            return Err(Error::Cache {
                path: self.sdk.clone(),
                reason: "the cache directory was replaced after it was checked; retry".to_owned(),
            });
        }
        Ok(())
    }
}

#[cfg(unix)]
fn identity_of(metadata: &std::fs::Metadata) -> Identity {
    use std::os::unix::fs::MetadataExt as _;
    Some((metadata.dev(), metadata.ino()))
}

#[cfg(not(unix))]
fn identity_of(_: &std::fs::Metadata) -> Identity {
    None
}

/// What [`check_directory`] learned about a directory it accepted.
#[derive(Debug, Clone, Copy)]
pub(in crate::bootstrap) struct Verified {
    /// The uid of the caller; `0` where the platform has no check.
    pub(in crate::bootstrap) uid: u32,
    identity: Identity,
}

/// A cache root that may not exist yet. Resolving reads the options only; [`Cache::install`] writes.
#[derive(Debug)]
pub(in crate::bootstrap) struct Cache {
    root: PathBuf,
}

impl Cache {
    /// `with_cache_dir`, else the per-OS directory. No filesystem access.
    pub(in crate::bootstrap) fn resolve(options: &Options) -> Result<Self, Error> {
        let root = options
            .cache_dir()
            .map(Path::to_path_buf)
            .or_else(|| default_root(std::env::consts::OS, |name| options.variable(name)))
            .ok_or_else(|| Error::Cache {
                path: PathBuf::new(),
                reason: "no cache directory is known for this user; set one with `with_cache_dir`".to_owned(),
            })?;
        Ok(Self {
            root: std::path::absolute(&root).unwrap_or(root),
        })
    }

    /// `<root>/ocx-sdk/v1`.
    pub(in crate::bootstrap) fn versions_dir(&self) -> PathBuf {
        self.root.join("ocx-sdk").join("v1")
    }

    /// `<root>/ocx-sdk/v1/<version>/<target>`. A version outside `[0-9A-Za-z.+-]`, or one that does not start
    /// with an alphanumeric (`..` and `.tmp-x` would escape or collide with the staging names), is refused.
    pub(in crate::bootstrap) fn entry(&self, version: &str, target: &str) -> Result<PathBuf, Error> {
        let clean = version.starts_with(|first: char| first.is_ascii_alphanumeric())
            && version
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-'));
        if !clean {
            return Err(Error::Cache {
                path: self.root.clone(),
                reason: format!(
                    "the version `{version}` is not a version name: use only 0-9, A-Z, a-z, `.`, `+` and `-`"
                ),
            });
        }
        Ok(self.versions_dir().join(version).join(target))
    }

    /// Creates the root and the layout directories as needed. The root may be a symlink to a directory (it is
    /// resolved once). On Unix it is refused when another user could rename entries in it, as [`check_root`] says.
    /// `<root>/ocx-sdk` and below must not be a symlink
    /// and, on Unix, must be owned by the caller and free of group and world write.
    /// Returns `<resolved root>/ocx-sdk/v1`; every later operation of the call uses that resolved path.
    pub(in crate::bootstrap) fn prepare(&self) -> Result<Trusted, Error> {
        self.prepare_as(&|uid| uid)
    }

    /// [`Cache::prepare`], with the owner test of the root run against `believed(uid)` where `uid` is the caller
    /// the probe found, so a test can stand in for a root another user owns.
    ///
    /// The caller's uid is learned from a probe file in `<root>/ocx-sdk`, so the owner test of the root comes last.
    /// A root it refuses is left as this call found it: the directories this call created are removed again.
    pub(in crate::bootstrap) fn prepare_as(&self, believed: &dyn Fn(u32) -> u32) -> Result<Trusted, Error> {
        if !exists(&self.root) {
            create_private(&self.root).map_err(|source| io_error(&self.root, source))?;
        }
        let unusable = |reason: String| Error::Cache {
            path: self.root.clone(),
            reason,
        };
        let root = std::fs::canonicalize(&self.root).map_err(|error| {
            unusable(format!(
                "the cache root cannot be resolved ({error}); a symbolic link there must point at a directory"
            ))
        })?;
        if !root.is_dir() {
            return Err(unusable("the cache root is not a directory".to_owned()));
        }
        let sdk = root.join("ocx-sdk");
        let versions = sdk.join("v1");
        check_root(&root, None)?;
        let (mut caller, mut identity, mut created) = (None, None, Vec::new());
        for directory in [&sdk, &versions] {
            if !exists(directory) {
                create_private(directory).map_err(|source| io_error(directory, source))?;
                created.push(directory);
            }
            let verified = check_directory(directory, caller)?;
            caller = Some(verified.uid);
            identity = identity.or(Some(verified.identity));
        }
        if let Err(error) = check_root(&root, caller.map(believed)) {
            for directory in created.into_iter().rev() {
                // Only an empty directory this call made; anything else stays.
                let _ = std::fs::remove_dir(directory);
            }
            return Err(error);
        }
        Ok(Trusted {
            versions,
            sdk,
            identity: identity.flatten(),
        })
    }

    /// The counterpart of [`Cache::prepare`] that creates nothing: `<resolved root>/ocx-sdk/v1` when it exists and
    /// passes the same checks, `None` when the cache is not there yet. A directory that fails a check is an error, so
    /// a caller never reads or runs anything from it. It makes no request; the owner check creates a probe file in
    /// `<root>/ocx-sdk` and removes it again.
    pub(in crate::bootstrap) fn trusted_versions(&self) -> Result<Option<Trusted>, Error> {
        let Ok(root) = std::fs::canonicalize(&self.root) else {
            return Ok(None);
        };
        let sdk = root.join("ocx-sdk");
        let versions = sdk.join("v1");
        if !root.is_dir() || !exists(&sdk) || !exists(&versions) {
            return Ok(None);
        }
        check_root(&root, None)?;
        let first = check_directory(&sdk, None)?;
        check_directory(&versions, Some(first.uid))?;
        check_root(&root, Some(first.uid))?;
        Ok(Some(Trusted {
            versions,
            sdk,
            identity: first.identity,
        }))
    }

    /// Deletes `.tmp-` and `.trash-` entries older than an hour that earlier killed runs left in the verified
    /// cache. Best effort: errors are ignored and a symlink is removed, never followed. Each delete pass first checks
    /// that `<root>/ocx-sdk` is still the directory that was verified, and the sweep stops silently when it is not.
    pub(in crate::bootstrap) fn sweep_leftovers(&self) {
        self.sweep_leftovers_with(&|| {});
    }

    /// [`Cache::sweep_leftovers`], calling `before_pass` just before each re-check, where tests swap the directory.
    pub(in crate::bootstrap) fn sweep_leftovers_with(&self, before_pass: &dyn Fn()) {
        let Ok(Some(trusted)) = self.trusted_versions() else {
            return;
        };
        let versions = &trusted.versions;
        before_pass();
        if trusted.recheck().is_err() {
            return;
        }
        let Ok(entries) = std::fs::read_dir(versions) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !(name.starts_with(".tmp-") || name.starts_with(".trash-")) {
                continue;
            }
            let Ok(metadata) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if !is_old(&metadata) {
                continue;
            }
            let _ = if metadata.is_dir() {
                std::fs::remove_dir_all(entry.path())
            } else {
                std::fs::remove_file(entry.path())
            };
        }
        before_pass();
        if trusted.recheck().is_ok() {
            sweep_trash_files(versions);
        }
    }

    /// Installs a binary: `write` puts it at the path it is given, then fsync, hash, smoke test and rename.
    ///
    /// An existing usable entry is reused without calling `write`, unless `force` is set. An entry whose binary no
    /// longer matches its `source.json`, or fails the smoke test, is renamed aside first.
    pub(in crate::bootstrap) fn install(
        &self,
        request: &Install<'_>,
        write: impl FnOnce(&Path) -> Result<(), Error>,
        hooks: &Hooks<'_>,
    ) -> Result<Installed, Error> {
        self.entry(request.version, request.target)?;
        let trusted = self.prepare()?;
        let entry = trusted.versions.join(request.version).join(request.target);
        let ready = |reused| Installed {
            binary: entry.join(executable()),
            entry: entry.clone(),
            reused,
            trusted: trusted.clone(),
            identity: std::fs::symlink_metadata(&entry)
                .ok()
                .and_then(|metadata| identity_of(&metadata)),
            record: record_of(&entry),
        };
        if exists(&entry) && !request.force {
            trusted.recheck()?;
            if self.usable(&entry, hooks) {
                trusted.recheck()?;
                return Ok(ready(true));
            }
            self.move_aside(&entry, hooks)?;
        }
        let staging = trusted.versions.join(format!(".tmp-{}", token()));
        let mut old = None;
        let result = self.stage_and_place(&trusted, &staging, &entry, request, write, hooks, &mut old);
        // Not before the new entry is in place: a slow delete there leaves callers without a binary at the path.
        if let Some(old) = old {
            discard(&old);
        }
        // After a successful rename `staging` is gone, so this only cleans up after a failure or a lost race.
        let _ = std::fs::remove_dir_all(&staging);
        let reused = result?;
        trusted.recheck()?;
        Ok(ready(reused))
    }

    /// Whether the entry's binary hashes to its `source.json` and still runs. A missing `source.json` is a mismatch.
    pub(in crate::bootstrap) fn usable(&self, entry: &Path, hooks: &Hooks<'_>) -> bool {
        matches_source(entry) && smoke(&entry.join(executable()), hooks).is_ok()
    }

    /// [`Cache::rename_aside`], then [`discard`].
    pub(in crate::bootstrap) fn move_aside(&self, entry: &Path, hooks: &Hooks<'_>) -> Result<(), Error> {
        discard(&self.rename_aside(entry, hooks)?);
        Ok(())
    }

    /// Renames `entry` to `.trash-<random>` beside its version directory and returns that path. An entry that is
    /// already gone is no error.
    fn rename_aside(&self, entry: &Path, hooks: &Hooks<'_>) -> Result<PathBuf, Error> {
        let versions = entry
            .ancestors()
            .nth(2)
            .map_or_else(|| self.versions_dir(), Path::to_path_buf);
        let trash = versions.join(format!(".trash-{}", token()));
        // Not found means another installer moved it first; what is at the path now can already be its new entry.
        if let Err(error) = (hooks.rename)(entry, &trash)
            && error.kind() != io::ErrorKind::NotFound
            && exists(entry)
        {
            return Err(Error::Cache {
                path: entry.to_path_buf(),
                reason: format!("cannot move the unusable install aside: {error}"),
            });
        }
        Ok(trash)
    }

    /// Stages into `staging`, then places it at `entry`. `Ok(true)` when a concurrent winner was adopted instead.
    /// `old` receives the path a replaced entry was renamed to, also when placing the new one fails.
    #[expect(
        clippy::too_many_arguments,
        reason = "one call site; the arguments are the parts of one install"
    )]
    fn stage_and_place(
        &self,
        trusted: &Trusted,
        staging: &Path,
        entry: &Path,
        request: &Install<'_>,
        write: impl FnOnce(&Path) -> Result<(), Error>,
        hooks: &Hooks<'_>,
        old: &mut Option<PathBuf>,
    ) -> Result<bool, Error> {
        create_private(staging).map_err(|source| io_error(staging, source))?;
        let binary = staging.join(executable());
        write(&binary)?;
        let binary_sha256 = sync_and_hash(&binary).map_err(|source| io_error(&binary, source))?;
        let source_json = staging.join("source.json");
        let document = serde_json::json!({
            "archive_sha256": request.archive_sha256,
            "binary_sha256": binary_sha256,
            "url": display_url(request.url),
        });
        write_synced(&source_json, document.to_string().as_bytes()).map_err(|source| io_error(&source_json, source))?;
        trusted.recheck()?;
        smoke(&binary, hooks)?;
        if let Some(parent) = entry.parent() {
            create_private(parent).map_err(|source| io_error(parent, source))?;
        }
        if request.force && exists(entry) {
            match self.rename_aside(entry, hooks) {
                Ok(trash) => *old = Some(trash),
                Err(_) if request.in_place_when_blocked => {
                    self.replace_in_place(staging, entry, hooks)?;
                    return Ok(false);
                }
                Err(error) => return Err(error),
            }
        }
        self.place(trusted, staging, entry, hooks)
    }

    /// Replaces the files of `entry` with those of `staging` without renaming `entry`, for a directory that cannot be
    /// renamed because its binary is running. The order keeps the entry invalid for every reader until the end:
    /// the source record goes first (an entry without one is never adopted), the old binary is renamed to
    /// `.trash-<unique>-<name>` (a running executable can be renamed, not deleted), the new binary takes its name,
    /// and the source record is written last. A failure returns [`Error::Cache`] naming the step and leaves the entry
    /// without a source record; the next call drops it as it drops any unusable entry.
    pub(in crate::bootstrap) fn replace_in_place(
        &self,
        staging: &Path,
        entry: &Path,
        hooks: &Hooks<'_>,
    ) -> Result<(), Error> {
        let fail = |step: &str, error: &io::Error| Error::Cache {
            path: entry.to_path_buf(),
            reason: format!("cannot replace the install in place: failed to {step}: {error}"),
        };
        let unique = token();
        let (record, binary) = (entry.join("source.json"), entry.join(executable()));
        let (new_record, new_binary) = (staging.join("source.json"), staging.join(executable()));
        // Step 1: the entry stops being valid. A record that is already gone needs nothing.
        if exists(&record) {
            let trash = entry.join(format!(".trash-{unique}-source.json"));
            (hooks.rename)(&record, &trash).map_err(|error| fail("remove the source record", &error))?;
            let _ = std::fs::remove_file(&trash);
        }
        // Step 2: free the binary's name. The trash file may stay until a later sweep when it is still running.
        if exists(&binary) {
            let trash = entry.join(format!(".trash-{unique}-{}", executable()));
            (hooks.rename)(&binary, &trash).map_err(|error| fail("move the old binary aside", &error))?;
            let _ = std::fs::remove_file(&trash);
        }
        // Step 3: the new binary, retrying while another process holds the path.
        let mut denied = 0;
        loop {
            match (hooks.rename)(&new_binary, &binary) {
                Ok(()) => break,
                Err(error) if is_denied(&error) && denied < DENIED_RETRIES => {
                    denied += 1;
                    pause(DENIED_PAUSE);
                }
                Err(error) => return Err(fail("move the new binary into place", &error)),
            }
        }
        // Step 4: the entry becomes valid.
        (hooks.rename)(&new_record, &record).map_err(|error| fail("write the source record", &error))
    }

    /// The one rename that publishes an entry; a lost race adopts the winner, access denied is retried.
    fn place(&self, trusted: &Trusted, staging: &Path, entry: &Path, hooks: &Hooks<'_>) -> Result<bool, Error> {
        let (mut denied, mut dropped_winner) = (0, false);
        loop {
            let error = match (hooks.rename)(staging, entry) {
                Ok(()) => return Ok(false),
                Err(error) => error,
            };
            if exists(entry) {
                // Lost the race: adopt the winner when it checks out, else clear it away once and try again.
                trusted.recheck()?;
                if self.usable(entry, hooks) {
                    return Ok(true);
                }
                if dropped_winner {
                    return Err(unplaceable(entry, &error));
                }
                self.move_aside(entry, hooks)?;
                dropped_winner = true;
            } else if is_denied(&error) && denied < DENIED_RETRIES {
                denied += 1;
                pause(DENIED_PAUSE);
            } else {
                return Err(unplaceable(entry, &error));
            }
        }
    }
}

fn is_old(metadata: &std::fs::Metadata) -> bool {
    metadata
        .modified()
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_some_and(|age| age >= LEFTOVER_AGE)
}

/// Deletes the `.trash-*` files a replacement in place left inside the entries below `versions`. A file that is
/// still in use cannot be deleted and stays for a later sweep. Only real directories and regular files are touched.
fn sweep_trash_files(versions: &Path) {
    let directories = |parent: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(parent)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir()))
            .collect()
    };
    for version in directories(versions) {
        for entry in directories(&version) {
            for file in std::fs::read_dir(&entry).into_iter().flatten().flatten() {
                let trash = file.file_name().to_string_lossy().starts_with(".trash-");
                let Ok(metadata) = std::fs::symlink_metadata(file.path()) else {
                    continue;
                };
                if trash && metadata.is_file() && is_old(&metadata) {
                    let _ = std::fs::remove_file(file.path());
                }
            }
        }
    }
}

/// Deletes a directory that was renamed aside. Windows refuses while a binary in it runs, and for a moment after it
/// has stopped, so the delete is retried there. What still cannot be deleted stays for [`Cache::sweep_leftovers`].
pub(in crate::bootstrap) fn discard(trash: &Path) {
    let mut denied = 0;
    while let Err(error) = std::fs::remove_dir_all(trash) {
        if !cfg!(windows) || error.kind() == io::ErrorKind::NotFound || denied == DENIED_RETRIES {
            return;
        }
        denied += 1;
        pause(DENIED_PAUSE);
    }
}

fn unplaceable(entry: &Path, error: &io::Error) -> Error {
    Error::Cache {
        path: entry.to_path_buf(),
        reason: format!("cannot move the new install into place: {error}"),
    }
}

fn io_error(path: &Path, source: io::Error) -> Error {
    Error::Io {
        path: path.to_path_buf(),
        source,
    }
}

fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// Access denied, or on Windows a sharing violation (`ERROR_SHARING_VIOLATION`, 32): another process holds the path.
fn is_denied(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::PermissionDenied || (cfg!(windows) && error.raw_os_error() == Some(32))
}

/// Runs the handshake on `binary`, retrying `ETXTBSY` a file a concurrent writer has just closed can
/// still refuse to start for a few milliseconds.
fn smoke(binary: &Path, hooks: &Hooks<'_>) -> Result<(), Error> {
    let mut retries = 0;
    loop {
        match (hooks.spawn)(binary) {
            Ok(()) => return Ok(()),
            Err(crate::Error::Spawn(error))
                if error.kind() == io::ErrorKind::ExecutableFileBusy && retries < BUSY_RETRIES =>
            {
                retries += 1;
                pause(BUSY_PAUSE);
            }
            Err(error) => {
                return Err(Error::Incompatible {
                    path: binary.to_path_buf(),
                    reason: format!("the installed binary does not run: {error}"),
                    source: Some(error),
                });
            }
        }
    }
}

/// Waits the full `duration`; `park_timeout` may return early.
fn pause(duration: Duration) {
    let end = Instant::now() + duration;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        std::thread::park_timeout(left);
    }
}

/// A name no other installer picks: the process id, a counter and the per-process random hasher keys.
fn token() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u32(std::process::id());
    hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    format!("{:016x}", hasher.finish())
}

/// Refuses a symlink, a non-directory and, on Unix, a group- or world-writable directory or one another user owns.
/// Returns the uid of the caller, so the next directory of a call needs no second probe, and the identity of the
/// directory as checked. `caller` is that uid when it is already known; `None` derives it.
pub(in crate::bootstrap) fn check_directory(directory: &Path, caller: Option<u32>) -> Result<Verified, Error> {
    let refuse = |reason: &str| Error::Cache {
        path: directory.to_path_buf(),
        reason: reason.to_owned(),
    };
    let metadata = std::fs::symlink_metadata(directory).map_err(|source| io_error(directory, source))?;
    if metadata.is_symlink() {
        return Err(refuse("the cache directory is a symbolic link; use a real directory"));
    }
    if !metadata.is_dir() {
        return Err(refuse("the cache path is not a directory"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        if metadata.permissions().mode() & 0o022 != 0 {
            return Err(refuse(
                "the cache directory is writable by its group or by everyone; run `chmod go-w` on it",
            ));
        }
        let caller = match caller {
            Some(uid) => uid,
            None => probe_uid(directory, &metadata, &|| {})?,
        };
        if metadata.uid() != caller {
            return Err(refuse(
                "the cache directory belongs to another user; remove it or choose another cache directory",
            ));
        }
        Ok(Verified {
            uid: caller,
            identity: identity_of(&metadata),
        })
    }
    #[cfg(not(unix))]
    {
        // shortcut: Windows checks a reparse point and nothing else (no owner, no ACL), because reading an ACL needs
        // a Windows API crate the dependency rule forbids; upgrade when that rule allows one.
        let _ = caller;
        Ok(Verified {
            uid: 0,
            identity: identity_of(&metadata),
        })
    }
}

/// Refuses a cache root that another local user could rename entries in. Refused: a root owned by a uid that is
/// neither the caller nor root; a world-writable root without the sticky bit, whoever owns it; a group-writable root
/// without the sticky bit that the caller does not own (root's, for one). Accepted: the rest, such as a caller- or
/// root-owned `0755` root, a sticky `/tmp`, and a caller-owned `0775` root such as `~/.cache` with user-private
/// groups. Inside a caller-owned group-writable root only the checks of `<root>/ocx-sdk` protect the cache. The
/// world-writable test needs no uid, so `caller` is `None` before it is known and the owner tests wait for the
/// second call. `root` is canonical.
#[cfg(unix)]
pub(in crate::bootstrap) fn check_root(root: &Path, caller: Option<u32>) -> Result<(), Error> {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let metadata = std::fs::metadata(root).map_err(|source| io_error(root, source))?;
    match root_problem(metadata.uid(), metadata.permissions().mode(), caller) {
        None => Ok(()),
        Some(why) => Err(Error::Cache {
            path: root.to_path_buf(),
            reason: format!("{why}; choose a private directory with `with_cache_dir`"),
        }),
    }
}

/// What [`check_root`] holds against a root with this `owner` and `mode`, if anything.
#[cfg(unix)]
pub(in crate::bootstrap) fn root_problem(owner: u32, mode: u32, caller: Option<u32>) -> Option<&'static str> {
    let sticky = mode & 0o1000 != 0;
    if mode & 0o002 != 0 && !sticky {
        return Some(
            "the cache root is writable by everyone and has no sticky bit, so another user could replace the cache \
             inside it",
        );
    }
    let caller = caller?;
    if owner != caller && owner != 0 {
        return Some("the cache root belongs to another user, who could replace the cache inside it");
    }
    if owner != caller && mode & 0o020 != 0 && !sticky {
        return Some(
            "the cache root belongs to root and is writable by its group, so another user could replace the cache \
             inside it",
        );
    }
    None
}

/// Windows checks nothing about the root; see [`check_directory`].
#[cfg(not(unix))]
pub(in crate::bootstrap) fn check_root(_: &Path, _: Option<u32>) -> Result<(), Error> {
    Ok(())
}

/// The uid this process creates files as. `std` has no `geteuid` and the crate carries no `unsafe`, so the uid is
/// read off a file created now in `directory`: a new file always belongs to the creating process, whoever owns the
/// directory. A creation refused with access denied means the directory is not the caller's to write, so it is
/// refused like a foreign owner. `before` is the metadata the checks ran on: the directory is looked at again
/// after the probe, and a different device or inode means it was swapped meanwhile. The probe is removed on every
/// path. `after_probe` runs once the probe exists, so a test can swap the directory there.
#[cfg(unix)]
pub(in crate::bootstrap) fn probe_uid(
    directory: &Path,
    before: &std::fs::Metadata,
    after_probe: &dyn Fn(),
) -> Result<u32, Error> {
    use std::os::unix::fs::MetadataExt as _;
    let probe = directory.join(format!(".owner-probe-{}", token()));
    let created = std::fs::OpenOptions::new().write(true).create_new(true).open(&probe);
    let file = match created {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            return Err(Error::Cache {
                path: directory.to_path_buf(),
                reason: "the cache directory is not writable by you; it belongs to another user or has no owner write \
                         bit"
                .to_owned(),
            });
        }
        Err(source) => return Err(io_error(&probe, source)),
    };
    after_probe();
    let uid = file.metadata().map(|metadata| metadata.uid());
    drop(file);
    let after = std::fs::symlink_metadata(directory);
    // A probe left behind is an empty dotfile in the SDK's own directory; a failed delete changes no answer.
    let _ = std::fs::remove_file(&probe);
    let after = after.map_err(|source| io_error(directory, source))?;
    if (after.dev(), after.ino()) != (before.dev(), before.ino()) {
        return Err(Error::Cache {
            path: directory.to_path_buf(),
            reason: "the cache directory was replaced while it was checked; retry".to_owned(),
        });
    }
    uid.map_err(|source| io_error(&probe, source))
}

fn create_private(directory: &Path) -> io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    builder.create(directory)
}

/// fsyncs and closes the file, then returns the lower-case hex SHA-256 of its content.
fn sync_and_hash(path: &Path) -> io::Result<String> {
    std::fs::OpenOptions::new().write(true).open(path)?.sync_all()?;
    hash_file(path)
}

fn hash_file(path: &Path) -> io::Result<String> {
    let mut hasher = Sha256::new();
    let mut file = std::fs::File::open(path)?;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = io::Read::read(&mut file, &mut buffer)?;
        let Some(chunk) = buffer.get(..read).filter(|chunk| !chunk.is_empty()) else {
            break;
        };
        hasher.update(chunk);
    }
    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

fn write_synced(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    file.write_all(content)?;
    file.sync_all()
}

/// `true` when `source.json` names the hash the binary has. Absent, unreadable or malformed counts as a mismatch, so
/// deleting the record never switches the hash check off.
fn matches_source(entry: &Path) -> bool {
    let Ok(document) = std::fs::read(entry.join("source.json")) else {
        return false;
    };
    let recorded = serde_json::from_slice::<serde_json::Value>(&document)
        .ok()
        .and_then(|value| value.get("binary_sha256")?.as_str().map(str::to_ascii_lowercase));
    recorded.is_some() && hash_file(&entry.join(executable())).ok() == recorded
}
