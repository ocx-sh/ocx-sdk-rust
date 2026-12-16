//! What only Windows does in bootstrap: the zip release, the `LOCALAPPDATA` cache, `ocx.exe` lookup on `Path`, the
//! install rules for a path another process holds, a forced install over a running binary, and junctions in the
//! cache layout. The tests that run everywhere (download, concurrent callers, force) are in `bootstrap.rs`.
#![cfg(all(feature = "bootstrap", windows))]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "helpers outside `#[test]` fns, where `allow-unwrap-in-tests` does not reach"
)]

#[expect(
    dead_code,
    reason = "the helpers are shared; this test binary uses only some of them"
)]
mod support;

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ocx_sdk::bootstrap::{self, Error, Options, Source};
use support::TempDir;
use support::server::FixtureServer;
use support::{
    ARCHIVE_PATH, ContractMap, cache_entry, canonical, env, link_dir, serve_release, write_fake_ocx, write_fake_raw,
};

/// A release of the tested version served over TLS, with a fake `ocx` as its binary.
struct Release {
    work: TempDir,
    binary: PathBuf,
    server: FixtureServer,
}

fn release() -> Release {
    let work = TempDir::new().unwrap();
    let binary = write_fake_ocx(
        &work.path().join("shim"),
        bootstrap::TESTED_OCX,
        &ContractMap::matching(),
    );
    let server = serve_release(bootstrap::TESTED_OCX, &binary, work.path());
    Release { work, binary, server }
}

impl Release {
    /// Options for this release with an empty `PATH` and the given extra variables; no cache directory is set.
    fn options(&self, extra: &[(&str, &str)]) -> Options {
        let home = self.work.path().join("ocx-home");
        let mut pairs = vec![("PATH", ""), ("OCX_HOME", home.to_str().unwrap())];
        pairs.extend_from_slice(extra);
        Options::new()
            .with_version(bootstrap::TESTED_OCX)
            .with_dist_url(self.server.url("/dist.json"))
            .with_ca_bundle(self.server.ca_bundle())
            .with_environment(env(&pairs))
    }
}

#[test]
fn the_zip_release_installs_its_member_as_ocx_exe() {
    let release = release();
    let cache = TempDir::new().unwrap();
    let found = bootstrap::ensure(&release.options(&[]).with_cache_dir(cache.path())).unwrap();
    assert_eq!(found.source(), Source::Download);
    let entry = canonical(&cache_entry(cache.path(), bootstrap::TESTED_OCX));
    assert_eq!(found.path(), entry.join("ocx.exe"));
    assert_eq!(
        std::fs::read(found.path()).unwrap(),
        std::fs::read(&release.binary).unwrap(),
        "the member of the zip is the packed binary"
    );
    let record: serde_json::Value = serde_json::from_slice(&std::fs::read(entry.join("source.json")).unwrap()).unwrap();
    assert!(record["url"].as_str().unwrap().ends_with(".zip"), "{record}");
    assert_eq!(release.server.requests(ARCHIVE_PATH), 1);
    found.into_ocx().handshake().unwrap();
}

#[test]
fn the_cache_root_comes_from_localappdata() {
    let release = release();
    let local = TempDir::new().unwrap();
    let options = release.options(&[("LOCALAPPDATA", local.path().to_str().unwrap())]);
    let found = bootstrap::ensure(&options).unwrap();
    assert!(
        found.path().starts_with(
            canonical(local.path())
                .join("ocx-sdk")
                .join("v1")
                .join(bootstrap::TESTED_OCX)
        ),
        "{:?}",
        found.path()
    );
    let again = bootstrap::discover(&options).unwrap();
    assert_eq!(again.source(), Source::Cache);
    assert_eq!(again.path(), found.path());
}

#[test]
fn a_relative_localappdata_is_no_cache_directory() {
    let release = release();
    let error = bootstrap::ensure(&release.options(&[("LOCALAPPDATA", "cache")])).unwrap_err();
    assert!(matches!(error, Error::Cache { .. }), "{error:?}");
    assert_eq!(release.server.requests("/dist.json"), 0);
}

#[test]
fn ocx_exe_is_found_on_path_under_either_spelling_of_the_variable() {
    let (dir, cache) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    write_fake_ocx(dir.path(), bootstrap::TESTED_OCX, &ContractMap::matching());
    let path = dir.path().to_str().unwrap();
    for name in ["PATH", "Path"] {
        let options = Options::new()
            .with_cache_dir(cache.path())
            .with_environment(env(&[(name, path)]));
        let found = bootstrap::discover(&options).unwrap();
        assert_eq!(found.source(), Source::Path, "{name}");
        assert_eq!(found.path(), dir.path().join("ocx.exe"), "{name}");
    }
}

#[test]
fn only_the_exact_file_name_ocx_exe_is_looked_up_whatever_pathext_says() {
    let (dir, cache) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let document = support::version_document(bootstrap::TESTED_OCX, &ContractMap::matching());
    for name in ["ocx", "ocx.cmd", "ocx.bat", "ocx.com"] {
        write_fake_raw(&dir.path().join(name), &document, None, None);
    }
    let options = Options::new().with_cache_dir(cache.path()).with_environment(env(&[
        ("PATH", dir.path().to_str().unwrap()),
        ("PATHEXT", ".COM;.EXE;.BAT;.CMD"),
    ]));
    let error = bootstrap::discover(&options).unwrap_err();
    assert!(
        matches!(&error, Error::NotFound { rejected } if rejected.is_empty()),
        "{error:?}"
    );
}

/// Opens the staged `ocx.exe` of the install in progress under `versions` for reading, refusing `FILE_SHARE_DELETE`
/// and write, so the directory rename that places the install is blocked. The file is held for `hold`, or until
/// `release` is set. Returns whether it got hold of the file before the install was placed.
fn hold_staged_binary(versions: PathBuf, hold: Option<Duration>, release: Arc<AtomicBool>) -> JoinHandle<bool> {
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            let staged = std::fs::read_dir(&versions)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .find(|path| {
                    let staged = path
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().starts_with(".tmp-"));
                    // `source.json` is written after the binary is closed, so the binary can be opened by now.
                    staged && path.join("source.json").is_file()
                });
            if let Some(directory) = staged {
                // FILE_SHARE_READ only.
                if let Ok(file) = std::fs::OpenOptions::new()
                    .read(true)
                    .share_mode(1)
                    .open(directory.join("ocx.exe"))
                {
                    match hold {
                        Some(hold) => std::thread::park_timeout(hold),
                        None => {
                            while !release.load(Ordering::Relaxed) {
                                std::thread::park_timeout(Duration::from_millis(20));
                            }
                        }
                    }
                    drop(file);
                    return true;
                }
            }
            std::thread::park_timeout(Duration::from_millis(1));
        }
        false
    })
}

#[test]
fn a_sharing_violation_on_the_rename_is_retried_until_the_holder_lets_go() {
    let release = release();
    let cache = TempDir::new().unwrap();
    let versions = cache.path().join("ocx-sdk").join("v1");
    // Held well inside the retry bound of five pauses of 100 ms.
    let holder = hold_staged_binary(versions, Some(Duration::from_millis(250)), Arc::default());
    let found = bootstrap::ensure(&release.options(&[]).with_cache_dir(cache.path()));
    assert!(holder.join().unwrap(), "the test never held the staged binary");
    let found = found.unwrap();
    assert_eq!(found.source(), Source::Download);
    found.into_ocx().handshake().unwrap();
}

#[test]
fn a_rename_that_stays_blocked_is_reported_as_a_cache_error_after_the_retries() {
    let release = release();
    let cache = TempDir::new().unwrap();
    let versions = cache.path().join("ocx-sdk").join("v1");
    let done = Arc::new(AtomicBool::new(false));
    let holder = hold_staged_binary(versions, None, Arc::clone(&done));
    let started = Instant::now();
    let result = bootstrap::ensure(&release.options(&[]).with_cache_dir(cache.path()));
    let elapsed = started.elapsed();
    done.store(true, Ordering::Relaxed);
    assert!(holder.join().unwrap(), "the test never held the staged binary");
    let Err(Error::Cache { reason, .. }) = result else {
        panic!("expected a cache error, got {result:?}")
    };
    assert!(reason.contains("cannot move the new install into place"), "{reason}");
    assert!(
        elapsed >= Duration::from_millis(500),
        "five pauses of 100 ms came first: {elapsed:?}"
    );
}

#[test]
fn force_replaces_an_install_whose_binary_is_running() {
    let release = release();
    let cache = TempDir::new().unwrap();
    let options = release.options(&[]).with_cache_dir(cache.path());
    let first = bootstrap::ensure(&options).unwrap();
    // The installed binary run as a long-lived process, which keeps the file in use.
    let mut running = Command::new(first.path())
        .arg("__hold")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let forced = bootstrap::ensure(&options.with_force(true));
    let _ = running.kill();
    let _ = running.wait();
    let forced = forced.unwrap();
    assert_eq!(forced.source(), Source::Download);
    assert!(forced.path().is_file());
    // Windows cannot rename the directory of a running binary, so the files are replaced in place: the entry
    // holds its record again, and the old binary may stay under a `.trash-` name until a later sweep.
    let entry = forced.path().parent().unwrap().to_path_buf();
    assert!(
        entry.join("source.json").is_file(),
        "the replaced entry has its source record"
    );
    for name in std::fs::read_dir(&entry).unwrap() {
        let name = name.unwrap().file_name().into_string().unwrap();
        assert!(
            ["ocx.exe", "source.json"].contains(&name.as_str()) || name.starts_with(".trash-"),
            "unexpected file in the entry: {name}"
        );
    }
    forced.into_ocx().handshake().unwrap();
    assert_eq!(release.server.requests(ARCHIVE_PATH), 2);
}

/// Whether `path` has no entries.
fn is_empty_dir(path: &Path) -> bool {
    std::fs::read_dir(path).unwrap().next().is_none()
}

#[test]
fn a_junction_in_the_cache_layout_is_refused_and_never_followed() {
    for level in ["ocx-sdk", "ocx-sdk/v1"] {
        let release = release();
        let (cache, elsewhere) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        let link = cache.path().join(level);
        if level == "ocx-sdk/v1" {
            std::fs::create_dir(cache.path().join("ocx-sdk")).unwrap();
        }
        link_dir(&link, elsewhere.path());
        let error = bootstrap::ensure(&release.options(&[]).with_cache_dir(cache.path())).unwrap_err();
        assert!(matches!(error, Error::Cache { .. }), "{level}: {error:?}");
        assert!(
            is_empty_dir(elsewhere.path()),
            "{level}: nothing is written through the junction"
        );
        let discovered = bootstrap::discover(&release.options(&[]).with_cache_dir(cache.path())).unwrap_err();
        assert!(matches!(discovered, Error::NotFound { .. }), "{level}: {discovered:?}");
    }
}
