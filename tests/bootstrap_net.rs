//! How `bootstrap::ensure` reacts to what the manifest, the archive host and the network do.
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

use ocx_sdk::bootstrap::{self, Channel, Error, Options, Source};
use support::TempDir;
use support::server::{ConnectProxy, FixtureServer, Route};
use support::{ARCHIVE, ARCHIVE_PATH, ContractMap, dist_for_host, env, serve_release, write_fake_ocx};

fn base(cache: &TempDir, server: &FixtureServer, extra: &[(&str, &str)]) -> Options {
    let mut pairs = vec![("PATH", "")];
    pairs.extend_from_slice(extra);
    Options::new()
        .with_cache_dir(cache.path())
        .with_dist_url(server.url("/dist.json"))
        .with_ca_bundle(server.ca_bundle())
        .with_environment(env(&pairs))
}

fn release() -> (TempDir, std::path::PathBuf) {
    let work = TempDir::new().unwrap();
    let shim = write_fake_ocx(
        &work.path().join("shim"),
        bootstrap::TESTED_OCX,
        &ContractMap::matching(),
    );
    (work, shim)
}

fn cache_is_empty(cache: &TempDir) -> bool {
    walk(cache.path())
        .iter()
        .all(|path| path.is_dir() || path.file_name().is_some_and(|name| name == "calls.log"))
        && !walk(cache.path()).iter().any(|path| path.is_file())
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        out.push(entry.path());
        if entry.path().is_dir() {
            out.extend(walk(&entry.path()));
        }
    }
    out
}

#[test]
fn an_http_dist_url_is_refused_before_any_connection() {
    let (work, shim) = release();
    let server = serve_release(bootstrap::TESTED_OCX, &shim, work.path());
    let cache = TempDir::new().unwrap();
    let url = server.url("/dist.json").replacen("https://", "http://", 1);
    let error = bootstrap::ensure(&base(&cache, &server, &[]).with_dist_url(&url)).unwrap_err();
    assert!(
        matches!(&error, Error::NotHttps { url: refused } if *refused == url),
        "{error:?}"
    );
    assert_eq!(server.requests("/dist.json"), 0);
}

#[test]
fn a_wrong_archive_digest_fails_with_checksum_mismatch_and_installs_nothing() {
    let (work, shim) = release();
    let archive = std::fs::read(support::pack(&shim, &work.path().join(ARCHIVE))).unwrap();
    let server = FixtureServer::start_with(|base| {
        vec![
            Route::ok(
                "/dist.json",
                dist_for_host(
                    bootstrap::TESTED_OCX,
                    ARCHIVE,
                    &format!("{base}{ARCHIVE_PATH}"),
                    &"0".repeat(64),
                ),
            ),
            Route::ok(ARCHIVE_PATH, archive),
        ]
    });
    let cache = TempDir::new().unwrap();
    let error = bootstrap::ensure(&base(&cache, &server, &[])).unwrap_err();
    assert!(matches!(error, Error::ChecksumMismatch { .. }), "{error:?}");
    assert_eq!(server.requests(ARCHIVE_PATH), 1, "a checksum mismatch is not retried");
    assert!(cache_is_empty(&cache));
}

#[test]
fn a_version_without_a_row_is_no_release() {
    let (work, shim) = release();
    let server = serve_release(bootstrap::TESTED_OCX, &shim, work.path());
    let cache = TempDir::new().unwrap();
    let error = bootstrap::ensure(&base(&cache, &server, &[]).with_version("9.9.9")).unwrap_err();
    assert!(
        matches!(&error, Error::NoRelease { version, .. } if version == "9.9.9"),
        "{error:?}"
    );
}

#[test]
fn the_install_version_variable_selects_the_version() {
    let (work, shim) = release();
    let server = serve_release(bootstrap::TESTED_OCX, &shim, work.path());
    let cache = TempDir::new().unwrap();
    let error = bootstrap::ensure(&base(&cache, &server, &[("OCX_INSTALL_VERSION", "8.8.8")])).unwrap_err();
    assert!(
        matches!(&error, Error::NoRelease { version, .. } if version == "8.8.8"),
        "{error:?}"
    );
}

#[test]
fn an_explicit_setter_beats_the_environment() {
    let (work, shim) = release();
    let server = serve_release(bootstrap::TESTED_OCX, &shim, work.path());
    let cache = TempDir::new().unwrap();
    let options = base(&cache, &server, &[("OCX_INSTALL_VERSION", "8.8.8")]).with_version(bootstrap::TESTED_OCX);
    assert_eq!(bootstrap::ensure(&options).unwrap().version(), bootstrap::TESTED_OCX);
}

#[test]
fn a_channel_takes_the_latest_row_instead_of_the_tested_version() {
    let work = TempDir::new().unwrap();
    let shim = write_fake_ocx(&work.path().join("shim"), "9.9.9", &ContractMap::matching());
    let archive = std::fs::read(support::pack(&shim, &work.path().join(ARCHIVE))).unwrap();
    let digest = support::archive::sha256_hex(&archive);
    let server = FixtureServer::start_with(|base| {
        vec![
            Route::ok(
                "/dist.json",
                dist_for_host("9.9.9", ARCHIVE, &format!("{base}{ARCHIVE_PATH}"), &digest),
            ),
            Route::ok(ARCHIVE_PATH, archive),
        ]
    });
    let cache = TempDir::new().unwrap();
    let error = bootstrap::ensure(&base(&cache, &server, &[])).unwrap_err();
    assert!(
        matches!(&error, Error::NoRelease { version, .. } if version == bootstrap::TESTED_OCX),
        "{error:?}"
    );
    let found = bootstrap::ensure(&base(&cache, &server, &[]).with_channel(Channel::Stable)).unwrap();
    assert_eq!(found.version(), "9.9.9");
}

#[test]
fn a_mirror_serves_the_archive_at_tag_and_filename() {
    let (work, shim) = release();
    let archive = std::fs::read(support::pack(&shim, &work.path().join(ARCHIVE))).unwrap();
    let digest = support::archive::sha256_hex(&archive);
    let server = FixtureServer::start_with(|_| {
        vec![
            Route::ok(
                "/dist.json",
                dist_for_host(
                    bootstrap::TESTED_OCX,
                    ARCHIVE,
                    &format!("https://downloads.invalid{ARCHIVE_PATH}"),
                    &digest,
                ),
            ),
            Route::ok(&format!("/mirror/v{}/{ARCHIVE}", bootstrap::TESTED_OCX), archive),
        ]
    });
    let cache = TempDir::new().unwrap();
    let found = bootstrap::ensure(&base(&cache, &server, &[]).with_mirror_url(server.url("/mirror"))).unwrap();
    assert_eq!(found.source(), Source::Download);
}

#[test]
fn the_ca_bundle_replaces_the_trust_store() {
    let (work, shim) = release();
    let server = serve_release(bootstrap::TESTED_OCX, &shim, work.path());
    let cache = TempDir::new().unwrap();
    let untrusting = Options::new()
        .with_cache_dir(cache.path())
        .with_dist_url(server.url("/dist.json"))
        .with_environment(env(&[("PATH", "")]));
    assert!(
        matches!(bootstrap::ensure(&untrusting).unwrap_err(), Error::Network { .. }),
        "the test CA is not a system root"
    );
    assert!(bootstrap::ensure(&base(&cache, &server, &[])).is_ok());
}

#[test]
fn the_ca_bundle_variable_in_the_snapshot_is_honoured() {
    let (work, shim) = release();
    let server = serve_release(bootstrap::TESTED_OCX, &shim, work.path());
    let cache = TempDir::new().unwrap();
    let bundle = server.ca_bundle();
    let options = Options::new().with_cache_dir(cache.path()).with_environment(env(&[
        ("PATH", ""),
        ("OCX_INSTALL_CA_BUNDLE", bundle.to_str().unwrap()),
        ("OCX_INSTALL_DIST_URL", &server.url("/dist.json")),
    ]));
    assert!(bootstrap::ensure(&options).is_ok());
}

#[test]
fn a_proxy_variable_in_the_snapshot_routes_the_download() {
    let (work, shim) = release();
    let server = serve_release(bootstrap::TESTED_OCX, &shim, work.path());
    let proxy = ConnectProxy::start();
    let cache = TempDir::new().unwrap();
    bootstrap::ensure(&base(&cache, &server, &[("HTTPS_PROXY", &proxy.url())])).unwrap();
    assert!(!proxy.tunnels().is_empty());
}

#[test]
fn an_unsupported_proxy_scheme_is_refused_naming_the_variable() {
    let (work, shim) = release();
    let server = serve_release(bootstrap::TESTED_OCX, &shim, work.path());
    let cache = TempDir::new().unwrap();
    let error = bootstrap::ensure(&base(&cache, &server, &[("ALL_PROXY", "socks5://127.0.0.1:1")])).unwrap_err();
    assert!(
        matches!(&error, Error::Proxy { variable, .. } if variable == "ALL_PROXY"),
        "{error:?}"
    );
}

#[test]
fn a_manifest_row_with_another_archive_format_is_unsupported() {
    let server = FixtureServer::start_with(|_| {
        vec![Route::ok(
            "/dist.json",
            dist_for_host(
                bootstrap::TESTED_OCX,
                "ocx.tar.xz",
                "https://downloads.invalid/ocx.tar.xz",
                &"1".repeat(64),
            ),
        )]
    });
    let cache = TempDir::new().unwrap();
    let error = bootstrap::ensure(&base(&cache, &server, &[])).unwrap_err();
    assert!(matches!(error, Error::UnsupportedArchive { .. }), "{error:?}");
}
