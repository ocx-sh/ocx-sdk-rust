//! Bootstrap end to end against a local TLS server: no machine network, no installed `ocx` needed.
//!
//! The archives are built around `OCX_SDK_TEST_BINARY` when `task test:integration` or the step's acceptance command
//! sets it, and around a fake `ocx` shell shim otherwise, so `task test:bootstrap` runs without a binary. Every test
//! keeps its cache root and `OCX_HOME` in its own temp directory and talks to `127.0.0.1` only.
#![cfg(feature = "bootstrap")]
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

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Barrier};

use ocx_sdk::Ocx;
use ocx_sdk::bootstrap::{self, Error, Options, Source};
use support::TempDir;
use support::server::{FixtureServer, Route};
use support::{
    ARCHIVE, ARCHIVE_PATH, ContractMap, archive, cache_entry, calls, canonical, dist_for_host, env, pack,
    serve_release, write_fake_ocx,
};

/// The cap `bootstrap` puts on a downloaded archive, and on one archive member after decompression.
const ARCHIVE_CAP: u64 = 256 * 1024 * 1024;
#[cfg(unix)]
const MEMBER_CAP: u64 = 512 * 1024 * 1024;

/// The binary an archive is built around, with the version it reports.
struct Built {
    work: TempDir,
    binary: PathBuf,
    version: String,
}

/// A fake `ocx` that reports the tested version and `contract`.
fn shim_built(contract: &ContractMap) -> Built {
    let work = TempDir::new().unwrap();
    let binary = write_fake_ocx(&work.path().join("shim"), bootstrap::TESTED_OCX, contract);
    Built {
        work,
        binary,
        version: bootstrap::TESTED_OCX.to_owned(),
    }
}

/// `OCX_SDK_TEST_BINARY` and the version it reports, else the matching shim.
fn real_built() -> Built {
    let Some(path) = std::env::var_os("OCX_SDK_TEST_BINARY") else {
        return shim_built(&ContractMap::matching());
    };
    let binary = PathBuf::from(path);
    let version = Ocx::new(&binary)
        .expect("OCX_SDK_TEST_BINARY names an executable")
        .handshake()
        .expect("the tested binary answers the handshake")
        .version;
    Built {
        work: TempDir::new().unwrap(),
        binary,
        version,
    }
}

impl Built {
    /// The archive of the binary, held in memory, and its SHA-256.
    fn archive(&self) -> (Vec<u8>, String) {
        let path = pack(&self.binary, &self.work.path().join(ARCHIVE));
        let bytes = std::fs::read(path).unwrap();
        let digest = archive::sha256_hex(&bytes);
        (bytes, digest)
    }
}

struct Fixture {
    built: Built,
    cache: TempDir,
    server: FixtureServer,
}

fn fixture_of(built: Built) -> Fixture {
    let server = serve_release(&built.version, &built.binary, built.work.path());
    Fixture {
        built,
        cache: TempDir::new().unwrap(),
        server,
    }
}

fn fixture(contract: &ContractMap) -> Fixture {
    fixture_of(shim_built(contract))
}

impl Fixture {
    fn work(&self) -> &Path {
        self.built.work.path()
    }

    fn shim_dir(&self) -> PathBuf {
        self.work().join("shim")
    }

    fn version(&self) -> &str {
        &self.built.version
    }
}

/// Options for `server`'s manifest with the cache and `OCX_HOME` below the test's own temp directories.
fn options_for(cache: &Path, server: &FixtureServer, built: &Built, extra: &[(&str, &str)]) -> Options {
    let home = built.work.path().join("ocx-home");
    let mut pairs = vec![("PATH", ""), ("OCX_HOME", home.to_str().unwrap())];
    pairs.extend_from_slice(extra);
    Options::new()
        .with_cache_dir(cache)
        .with_version(&built.version)
        .with_dist_url(server.url("/dist.json"))
        .with_ca_bundle(server.ca_bundle())
        .with_environment(env(&pairs))
}

fn options(fixture: &Fixture, extra: &[(&str, &str)]) -> Options {
    options_for(fixture.cache.path(), &fixture.server, &fixture.built, extra)
}

/// A plain-http listener that must never be connected to: the proof a refusal came before any request.
struct Plain {
    listener: TcpListener,
}

impl Plain {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        Self { listener }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.listener.local_addr().unwrap().port())
    }

    /// `true` when nobody connected; a finished loopback handshake waits in the backlog until `accept`.
    fn untouched(&self) -> bool {
        matches!(self.listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock)
    }
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        out.push(entry.path());
        if entry.path().is_dir() {
            out.extend(walk(&entry.path()));
        }
    }
    out.sort();
    out
}

/// No file, and no staging or trash directory, below the cache root.
fn assert_nothing_installed(cache: &Path) {
    let all = walk(cache);
    let files: Vec<_> = all.iter().filter(|path| path.is_file()).collect();
    assert!(files.is_empty(), "files left in the cache: {files:?}");
    let leftovers: Vec<_> = all
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(".tmp-") || name.starts_with(".trash-"))
        })
        .collect();
    assert!(
        leftovers.is_empty(),
        "staging directories left in the cache: {leftovers:?}"
    );
}

/// A server whose `dist.json` names `archive_url` for the host row with `digest`, plus `routes`.
fn server_with_row(built: &Built, archive_url: &str, digest: &str, routes: Vec<Route>) -> FixtureServer {
    let manifest = dist_for_host(&built.version, ARCHIVE, archive_url, digest);
    FixtureServer::start(
        std::iter::once(Route::ok("/dist.json", manifest))
            .chain(routes)
            .collect(),
    )
}

#[test]
fn ensure_downloads_and_caches() {
    let fixture = fixture_of(real_built());
    let first = bootstrap::ensure(&options(&fixture, &[])).unwrap();
    assert_eq!(first.source(), Source::Download);
    assert_eq!(first.version(), fixture.version());
    assert!(
        first
            .path()
            .starts_with(canonical(&cache_entry(fixture.cache.path(), fixture.version())))
    );
    assert!(first.path().is_absolute());
    assert_eq!(
        std::fs::read(first.path()).unwrap(),
        std::fs::read(&fixture.built.binary).unwrap(),
        "the installed file is the packed binary"
    );

    let second = bootstrap::ensure(&options(&fixture, &[])).unwrap();
    assert_eq!(
        second.source(),
        Source::Cache,
        "the second call adopts the cached install"
    );
    assert_eq!(
        fixture.server.requests(ARCHIVE_PATH),
        1,
        "the archive is downloaded once"
    );
    second.into_ocx().handshake().unwrap();
}

#[test]
fn ensure_downloads_through_a_mirror() {
    let built = real_built();
    let (bytes, digest) = built.archive();
    let server = server_with_row(
        &built,
        &format!("https://downloads.invalid{ARCHIVE_PATH}"),
        &digest,
        vec![Route::ok(&format!("/mirror/v{}/{ARCHIVE}", built.version), bytes)],
    );
    let cache = TempDir::new().unwrap();
    let mirror = server.url("/mirror");
    let found = bootstrap::ensure(&options_for(cache.path(), &server, &built, &[]).with_mirror_url(&mirror)).unwrap();
    assert_eq!(found.source(), Source::Download);
    let recorded = std::fs::read_to_string(cache_entry(cache.path(), &built.version).join("source.json")).unwrap();
    let recorded: serde_json::Value = serde_json::from_str(&recorded).unwrap();
    assert_eq!(
        recorded["url"],
        format!("{mirror}/v{}/{ARCHIVE}", built.version),
        "source.json records the mirror URL the archive came from"
    );
}

#[test]
fn ensure_reads_a_digest_pinned_manifest_snapshot() {
    let built = real_built();
    let (bytes, digest) = built.archive();
    let mut snapshot = String::new();
    let server = FixtureServer::start_with(|base| {
        let manifest = dist_for_host(&built.version, ARCHIVE, &format!("{base}{ARCHIVE_PATH}"), &digest);
        snapshot = format!("/{}.json", archive::sha256_hex(manifest.as_bytes()));
        vec![Route::ok(&snapshot, manifest), Route::ok(ARCHIVE_PATH, bytes)]
    });
    let cache = TempDir::new().unwrap();
    let options = options_for(cache.path(), &server, &built, &[]).with_dist_url(server.url(&snapshot));
    assert_eq!(bootstrap::ensure(&options).unwrap().source(), Source::Download);
}

#[test]
fn a_digest_pinned_snapshot_whose_body_differs_is_refused() {
    let built = shim_built(&ContractMap::matching());
    let (bytes, digest) = built.archive();
    let named_for = "a".repeat(64);
    let server = FixtureServer::start_with(|base| {
        let manifest = dist_for_host(&built.version, ARCHIVE, &format!("{base}{ARCHIVE_PATH}"), &digest);
        vec![
            Route::ok(&format!("/{named_for}.json"), manifest),
            Route::ok(ARCHIVE_PATH, bytes),
        ]
    });
    let cache = TempDir::new().unwrap();
    let options =
        options_for(cache.path(), &server, &built, &[]).with_dist_url(server.url(&format!("/{named_for}.json")));
    let error = bootstrap::ensure(&options).unwrap_err();
    assert!(matches!(error, Error::ChecksumMismatch { .. }), "{error:?}");
    assert_eq!(
        server.requests(ARCHIVE_PATH),
        0,
        "no archive is fetched from an unverified manifest"
    );
    assert_nothing_installed(cache.path());
}

#[test]
fn the_installed_entry_records_its_source() {
    let fixture = fixture(&ContractMap::matching());
    bootstrap::ensure(&options(&fixture, &[])).unwrap();
    let source =
        std::fs::read_to_string(cache_entry(fixture.cache.path(), fixture.version()).join("source.json")).unwrap();
    let document: serde_json::Value = serde_json::from_str(&source).unwrap();
    for key in ["archive_sha256", "binary_sha256", "url"] {
        assert!(document[key].is_string(), "source.json has `{key}`");
    }
}

#[test]
fn ensure_hands_the_ca_bundle_to_the_ocx_it_returns() {
    let fixture = fixture(&ContractMap::matching());
    let found = bootstrap::ensure(&options(&fixture, &[])).unwrap();
    let ocx = format!("{:?}", found.into_ocx());
    assert!(
        ocx.contains("OCX_EXTRA_CA_CERTS"),
        "the bundle bootstrap used reaches the child: {ocx}"
    );

    let caller = fixture.work().join("caller.pem");
    let found = bootstrap::ensure(&options(&fixture, &[("OCX_EXTRA_CA_CERTS", caller.to_str().unwrap())])).unwrap();
    let ocx = format!("{:?}", found.into_ocx());
    assert!(
        !ocx.contains(fixture.server.ca_bundle().to_str().unwrap()),
        "the caller's own value is never replaced"
    );
}

#[test]
fn ensure_only_runs_the_version_command_and_writes_only_below_the_cache() {
    let fixture = fixture(&ContractMap::matching());
    bootstrap::ensure(&options(&fixture, &[])).unwrap();
    assert!(
        calls(&fixture.shim_dir())
            .iter()
            .all(|call| call == "--format=json version")
    );
    let top: Vec<_> = std::fs::read_dir(fixture.cache.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(top, ["ocx-sdk"], "only the cache root's own directory exists");
    assert!(
        !fixture.work().join("ocx-home").exists(),
        "bootstrap never creates the OCX_HOME it was given"
    );
}

#[test]
fn force_installs_a_fresh_binary_beside_the_old_entry() {
    let fixture = fixture(&ContractMap::matching());
    bootstrap::ensure(&options(&fixture, &[])).unwrap();
    let forced = bootstrap::ensure(&options(&fixture, &[]).with_force(true)).unwrap();
    assert_eq!(forced.source(), Source::Download);
    assert_eq!(fixture.server.requests(ARCHIVE_PATH), 2);
    assert!(forced.path().is_file());
    let after = bootstrap::ensure(&options(&fixture, &[])).unwrap();
    assert_eq!(after.source(), Source::Cache);
}

#[test]
fn a_checksum_mismatch_installs_nothing_and_leaves_no_partial_file() {
    let built = real_built();
    let (bytes, _) = built.archive();
    let server = FixtureServer::start_with(|base| {
        vec![
            Route::ok(
                "/dist.json",
                dist_for_host(
                    &built.version,
                    ARCHIVE,
                    &format!("{base}{ARCHIVE_PATH}"),
                    &"0".repeat(64),
                ),
            ),
            Route::ok(ARCHIVE_PATH, bytes),
        ]
    });
    let cache = TempDir::new().unwrap();
    let error = bootstrap::ensure(&options_for(cache.path(), &server, &built, &[])).unwrap_err();
    assert!(matches!(error, Error::ChecksumMismatch { .. }), "{error:?}");
    assert_eq!(server.requests(ARCHIVE_PATH), 1, "a checksum mismatch is not retried");
    assert_nothing_installed(cache.path());

    let discovered = bootstrap::discover(&options_for(cache.path(), &server, &built, &[])).unwrap_err();
    assert!(matches!(discovered, Error::NotFound { .. }), "{discovered:?}");
}

#[test]
fn an_http_dist_url_is_refused_before_any_request() {
    let fixture = fixture(&ContractMap::matching());
    let plain = Plain::start();
    let url = plain.url("/dist.json");
    let error = bootstrap::ensure(&options(&fixture, &[]).with_dist_url(&url)).unwrap_err();
    assert!(
        matches!(&error, Error::NotHttps { url: refused } if *refused == url),
        "{error:?}"
    );
    assert!(plain.untouched(), "nothing connected to the http endpoint");
    assert_eq!(fixture.server.requests("/dist.json"), 0);
    assert_nothing_installed(fixture.cache.path());
}

#[test]
fn an_http_mirror_is_refused_before_any_request() {
    let fixture = fixture(&ContractMap::matching());
    let plain = Plain::start();
    let mirror = plain.url("/mirror");
    let error = bootstrap::ensure(&options(&fixture, &[]).with_mirror_url(&mirror)).unwrap_err();
    assert!(
        matches!(&error, Error::NotHttps { url: refused } if *refused == mirror),
        "{error:?}"
    );
    assert!(plain.untouched(), "nothing connected to the http mirror");
    assert_eq!(
        fixture.server.requests("/dist.json"),
        0,
        "the manifest is not fetched either"
    );
    assert_nothing_installed(fixture.cache.path());
}

#[test]
fn a_manifest_row_with_an_http_archive_url_is_refused() {
    let built = shim_built(&ContractMap::matching());
    let plain = Plain::start();
    let url = plain.url(ARCHIVE_PATH);
    let server = server_with_row(&built, &url, &"0".repeat(64), Vec::new());
    let cache = TempDir::new().unwrap();
    let error = bootstrap::ensure(&options_for(cache.path(), &server, &built, &[])).unwrap_err();
    assert!(
        matches!(&error, Error::NotHttps { url: refused } if *refused == url),
        "{error:?}"
    );
    assert!(plain.untouched(), "the http archive URL was never contacted");
    assert_nothing_installed(cache.path());
}

#[test]
fn a_redirect_from_https_to_http_is_refused() {
    let built = shim_built(&ContractMap::matching());
    let plain = Plain::start();

    // The manifest redirects.
    let manifest_moved = FixtureServer::start(vec![Route::redirect("/dist.json", &plain.url("/dist.json"))]);
    let cache = TempDir::new().unwrap();
    let error = bootstrap::ensure(&options_for(cache.path(), &manifest_moved, &built, &[])).unwrap_err();
    assert!(matches!(error, Error::NotHttps { .. }), "{error:?}");
    assert_eq!(
        manifest_moved.requests("/dist.json"),
        1,
        "a refused redirect is final, not retried"
    );
    assert!(
        plain.untouched(),
        "the manifest redirect was followed to http: {error:?}"
    );
    assert_nothing_installed(cache.path());

    // The archive redirects.
    let (_, digest) = built.archive();
    let archive_moved = FixtureServer::start_with(|base| {
        vec![
            Route::ok(
                "/dist.json",
                dist_for_host(&built.version, ARCHIVE, &format!("{base}{ARCHIVE_PATH}"), &digest),
            ),
            Route::redirect(ARCHIVE_PATH, &plain.url(ARCHIVE_PATH)),
        ]
    });
    let cache = TempDir::new().unwrap();
    let error = bootstrap::ensure(&options_for(cache.path(), &archive_moved, &built, &[])).unwrap_err();
    assert!(matches!(error, Error::NotHttps { .. }), "{error:?}");
    assert_eq!(
        archive_moved.requests(ARCHIVE_PATH),
        1,
        "a refused redirect is final, not retried"
    );
    assert!(
        plain.untouched(),
        "the archive redirect was followed to http: {error:?}"
    );
    assert_nothing_installed(cache.path());
}

#[test]
fn an_archive_over_the_cap_is_refused() {
    let built = shim_built(&ContractMap::matching());
    let oversized = vec![0_u8; usize::try_from(ARCHIVE_CAP).unwrap() + 1];
    let server = FixtureServer::start_with(|base| {
        vec![
            Route::ok(
                "/dist.json",
                dist_for_host(
                    &built.version,
                    ARCHIVE,
                    &format!("{base}{ARCHIVE_PATH}"),
                    &"0".repeat(64),
                ),
            ),
            Route::ok(ARCHIVE_PATH, oversized),
        ]
    });
    let cache = TempDir::new().unwrap();
    let error = bootstrap::ensure(&options_for(cache.path(), &server, &built, &[])).unwrap_err();
    assert!(
        matches!(error, Error::TooLarge { limit, .. } if limit == ARCHIVE_CAP),
        "{error:?}"
    );
    assert_nothing_installed(cache.path());
}

#[cfg(unix)] // the tar reader is the one with a decompression cap to test; zip members are capped in `archive.rs` tests
#[test]
fn an_archive_that_decompresses_past_the_cap_is_refused() {
    let built = shim_built(&ContractMap::matching());
    let bomb = archive::tar_gz_with_zero_member(MEMBER_CAP + 1, &built.work.path().join("bomb.tar.gz"));
    let bytes = std::fs::read(bomb).unwrap();
    assert!(bytes.len() < 4 * 1024 * 1024, "the bomb is small on the wire");
    let digest = archive::sha256_hex(&bytes);
    let server = FixtureServer::start_with(|base| {
        vec![
            Route::ok(
                "/dist.json",
                dist_for_host(&built.version, ARCHIVE, &format!("{base}{ARCHIVE_PATH}"), &digest),
            ),
            Route::ok(ARCHIVE_PATH, bytes),
        ]
    });
    let cache = TempDir::new().unwrap();
    let error = bootstrap::ensure(&options_for(cache.path(), &server, &built, &[])).unwrap_err();
    assert!(
        matches!(error, Error::TooLarge { limit, .. } if limit == MEMBER_CAP),
        "{error:?}"
    );
    assert_nothing_installed(cache.path());
}

#[test]
fn an_install_with_a_wrong_hash_is_replaced_by_a_fresh_download() {
    let fixture = fixture(&ContractMap::matching());
    let found = bootstrap::ensure(&options(&fixture, &[])).unwrap();
    let tampered = b"#!/bin/sh\nexit 1\n";
    std::fs::write(found.path(), tampered).unwrap();
    let again = bootstrap::ensure(&options(&fixture, &[])).unwrap();
    assert_eq!(
        again.source(),
        Source::Download,
        "the tampered cache entry is not adopted"
    );
    assert_ne!(
        std::fs::read(again.path()).unwrap(),
        tampered,
        "the entry holds the verified binary again"
    );
    assert_eq!(fixture.server.requests(ARCHIVE_PATH), 2);
}

#[test]
fn discover_drops_a_tampered_cache_entry() {
    let fixture = fixture(&ContractMap::matching());
    let found = bootstrap::ensure(&options(&fixture, &[])).unwrap();
    std::fs::write(found.path(), b"#!/bin/sh\nexit 1\n").unwrap();
    let error = bootstrap::discover(&options(&fixture, &[])).unwrap_err();
    assert!(matches!(error, Error::NotFound { .. }), "{error:?}");
    assert!(
        !cache_entry(fixture.cache.path(), fixture.version()).exists(),
        "the tampered entry was moved aside"
    );
    assert_nothing_installed(fixture.cache.path());
}

#[test]
fn skewed_path_binary_is_skipped() {
    let fixture = fixture(&ContractMap::matching());
    let skewed_dir = fixture.work().join("skewed");
    write_fake_ocx(&skewed_dir, fixture.version(), &ContractMap::matching().with_errors(99));
    let path = skewed_dir.display().to_string();

    let discovered = bootstrap::discover(&options(&fixture, &[("PATH", &path)])).unwrap_err();
    let Error::NotFound { rejected } = discovered else {
        panic!("expected NotFound")
    };
    assert!(
        rejected
            .iter()
            .any(|(candidate, reason)| candidate.starts_with(&skewed_dir) && reason.contains("errors"))
    );

    let found = bootstrap::ensure(&options(&fixture, &[("PATH", &path)])).unwrap();
    assert_eq!(
        found.source(),
        Source::Download,
        "the skewed binary is skipped, the tested one is downloaded"
    );
    assert!(
        !found.path().starts_with(&skewed_dir),
        "the skewed binary on PATH is never adopted"
    );
}

/// Set in the child processes of `concurrent_ensure_shares_one_install`; names the worker's inputs.
const WORKER_CACHE: &str = "OCX_SDK_TEST_WORKER_CACHE";

/// The body the parent re-runs in two child processes; with no worker variable there is nothing to do.
#[test]
fn bootstrap_worker() {
    let Some(cache) = std::env::var_os(WORKER_CACHE) else {
        return;
    };
    let get = |name: &str| std::env::var(name).unwrap();
    let home = get("OCX_SDK_TEST_WORKER_HOME");
    let options = Options::new()
        .with_cache_dir(PathBuf::from(cache))
        .with_version(get("OCX_SDK_TEST_WORKER_VERSION"))
        .with_dist_url(get("OCX_SDK_TEST_WORKER_DIST"))
        .with_ca_bundle(get("OCX_SDK_TEST_WORKER_CA"))
        .with_environment(env(&[("PATH", ""), ("OCX_HOME", &home)]));
    let found = bootstrap::ensure(&options).unwrap();
    let (source, path) = (found.source(), found.path().to_owned());
    found.into_ocx().handshake().unwrap();
    println!("WORKER_RESULT\t{source:?}\t{}", path.display());
}

#[test]
fn concurrent_ensure_shares_one_install() {
    let fixture = Arc::new(fixture_of(real_built()));
    let exe = std::env::current_exe().unwrap();
    let children: Vec<_> = (0..2)
        .map(|_| {
            let mut worker = Command::new(&exe);
            worker
                .args(["--exact", "bootstrap_worker", "--nocapture", "--test-threads", "1"])
                .env_clear();
            // Clearing the environment also drops `SystemRoot`, which the Windows certificate and socket services read.
            #[cfg(windows)]
            worker.env("SystemRoot", std::env::var_os("SystemRoot").unwrap());
            worker
                .env(WORKER_CACHE, fixture.cache.path())
                .env("OCX_SDK_TEST_WORKER_HOME", fixture.work().join("ocx-home"))
                .env("OCX_SDK_TEST_WORKER_VERSION", fixture.version())
                .env("OCX_SDK_TEST_WORKER_DIST", fixture.server.url("/dist.json"))
                .env("OCX_SDK_TEST_WORKER_CA", fixture.server.ca_bundle())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();

    let start = Arc::new(Barrier::new(8));
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let (fixture, start) = (Arc::clone(&fixture), Arc::clone(&start));
            std::thread::spawn(move || {
                start.wait();
                let found = bootstrap::ensure(&options(&fixture, &[])).unwrap();
                let (source, path) = (found.source(), found.path().to_owned());
                found.into_ocx().handshake().unwrap();
                (source, path)
            })
        })
        .collect();
    let mut results: Vec<(Source, PathBuf)> = handles.into_iter().map(|handle| handle.join().unwrap()).collect();

    for child in children {
        let output = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "a worker process failed:\n{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        // The harness prints `test <name> ... ` on the same line, so the marker is not at the line start.
        let line = stdout
            .lines()
            .find_map(|line| line.split_once("WORKER_RESULT\t").map(|(_, rest)| rest))
            .unwrap_or_else(|| panic!("a worker reported no result:\n{stdout}"));
        let (source, path) = line.split_once('\t').unwrap();
        let source = match source {
            "Download" => Source::Download,
            "Cache" => Source::Cache,
            other => panic!("a worker reported the source `{other}`"),
        };
        results.push((source, PathBuf::from(path)));
    }

    assert_eq!(results.len(), 10);
    assert!(
        results.windows(2).all(|pair| pair[0].1 == pair[1].1),
        "every caller got the same path: {results:?}"
    );
    assert!(results[0].1.is_file());
    assert_eq!(
        results.iter().filter(|(source, _)| *source == Source::Download).count(),
        1,
        "exactly one caller installed, the others adopted its entry: {results:?}"
    );
    let versions = fixture.cache.path().join("ocx-sdk").join("v1");
    let entries: Vec<_> = std::fs::read_dir(&versions)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(
        entries,
        [fixture.version()],
        "no temporary or aside directory is left behind: {entries:?}"
    );
    assert_eq!(std::fs::read_dir(versions.join(fixture.version())).unwrap().count(), 1);
    let installed: Vec<_> = std::fs::read_dir(cache_entry(fixture.cache.path(), fixture.version()))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(
        installed.len(),
        2,
        "the entry holds only `ocx` and `source.json`: {installed:?}"
    );
}

/// Two installers that both force, and a forcer racing a plain `ensure`: each caller ends with a binary that runs.
#[test]
fn concurrent_force_installs_leave_every_caller_a_usable_binary() {
    for _ in 0..3 {
        let fixture = Arc::new(fixture(&ContractMap::matching()));
        // A cache entry both forcers replace, and the plain caller may adopt.
        bootstrap::ensure(&options(&fixture, &[])).unwrap();
        let start = Arc::new(Barrier::new(3));
        let handles: Vec<_> = [true, true, false]
            .into_iter()
            .map(|force| {
                let (fixture, start) = (Arc::clone(&fixture), Arc::clone(&start));
                std::thread::spawn(move || {
                    start.wait();
                    let found = bootstrap::ensure(&options(&fixture, &[]).with_force(force))?;
                    found
                        .into_ocx()
                        .handshake()
                        .map(drop)
                        .map_err(|_| Error::NotFound { rejected: Vec::new() })
                })
            })
            .collect();
        for handle in handles {
            let outcome = handle.join().unwrap();
            assert!(outcome.is_ok(), "every caller ends with a usable binary: {outcome:?}");
        }
        let versions = fixture.cache.path().join("ocx-sdk").join("v1");
        let entries: Vec<_> = std::fs::read_dir(&versions)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(
            entries,
            [fixture.version()],
            "no staging or aside directory is left: {entries:?}"
        );
    }
}
