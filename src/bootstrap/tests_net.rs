//! The network and archive half of bootstrap, through the crate-private seam, against the fixture server.

use std::ffi::OsString;
#[cfg(unix)]
use std::path::Path;

use super::support::TempDir;
#[cfg(unix)]
use super::support::archive::{Entry, tar_gz_with_binary, tar_gz_with_entries, tar_gz_with_zero_member};
use super::support::server::{ConnectProxy, FixtureServer, Route, Stall};
use super::support::{
    ARCHIVE, ARCHIVE_PATH, ContractMap, env, host_target, pack, serve_release, write_fake_ocx, write_fake_raw,
};

use super::Error;
#[cfg(unix)]
use super::archive::extract_binary;
use super::ensure::{download_with as ensure_download, ensure};
use super::http::{Client, Timeouts};
use super::manifest::{download, download_with, fetch_row, fetch_row_with};
use super::seam::{ArchiveKind, Resolved, Row};
use super::{Channel, Options, Source};

const TARGET: &str = "x86_64-unknown-linux-gnu";

fn resolved(server: &FixtureServer, dist_path: &str, environment: Vec<(OsString, OsString)>) -> Resolved {
    Resolved {
        dist_url: server.url(dist_path),
        mirror_url: None,
        ca_bundle: Some(server.ca_bundle().into_os_string()),
        version: "0.7.0".to_owned(),
        target: TARGET.to_owned(),
        environment,
        cache_root: std::env::temp_dir(),
    }
}

fn dist_json(rows: &[(&str, &str, &str, &str)]) -> String {
    let releases: Vec<String> = rows
        .iter()
        .map(|(version, target, filename, sha256)| {
            format!(
                r#"{{"version":"{version}","channel":"stable","tag":"v{version}","target":"{target}","filename":"{filename}","sha256":"{sha256}","url":"https://downloads.invalid/v{version}/{filename}"}}"#
            )
        })
        .collect();
    format!(
        r#"{{"schema":1,"latest":{{"version":"0.7.0","channel":"stable"}},"latest_next":null,"releases":[{}]}}"#,
        releases.join(",")
    )
}

fn serve(dist: &str) -> FixtureServer {
    FixtureServer::start(vec![Route::ok("/dist.json", dist)])
}

#[test]
fn fetch_row_selects_the_row_of_the_version_and_target() {
    let zero = "0".repeat(64);
    let server = serve(&dist_json(&[
        (
            "0.7.0",
            "aarch64-apple-darwin",
            "ocx-aarch64-apple-darwin.tar.gz",
            &zero,
        ),
        ("0.7.0", TARGET, "ocx-x86_64-unknown-linux-gnu.tar.gz", &"a".repeat(64)),
        ("0.6.9", TARGET, "old.tar.gz", &zero),
    ]));
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let row = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap();
    assert_eq!(
        (row.version.as_str(), row.sha256.as_str(), row.kind),
        ("0.7.0", "a".repeat(64).as_str(), ArchiveKind::TarGz)
    );
}

#[test]
fn fetch_row_uses_msvc_when_the_target_is_gnullvm() {
    let server = serve(&dist_json(&[(
        "0.7.0",
        "x86_64-pc-windows-msvc",
        "ocx.zip",
        &"b".repeat(64),
    )]));
    let mut resolved = resolved(&server, "/dist.json", Vec::new());
    resolved.target = "x86_64-pc-windows-gnullvm".to_owned();
    let row = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap();
    assert_eq!(row.kind, ArchiveKind::Zip);
}

#[test]
fn fetch_row_without_a_matching_row_is_no_release() {
    let server = serve(&dist_json(&[("0.6.0", TARGET, "x.tar.gz", &"c".repeat(64))]));
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let error = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap_err();
    assert!(matches!(error, Error::NoRelease { .. }), "{error:?}");
}

#[test]
fn fetch_row_rewrites_the_url_to_the_mirror() {
    let server = serve(&dist_json(&[("0.7.0", TARGET, "ocx.tar.gz", &"d".repeat(64))]));
    let mut resolved = resolved(&server, "/dist.json", Vec::new());
    resolved.mirror_url = Some("https://mirror.invalid/base/".to_owned());
    let row = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap();
    assert_eq!(row.url, "https://mirror.invalid/base/v0.7.0/ocx.tar.gz");
}

fn channel_dist() -> String {
    let row = |version: &str, sha: &str| {
        format!(
            r#"{{"version":"{version}","channel":"x","tag":"v{version}","target":"{TARGET}","filename":"ocx.tar.gz","sha256":"{sha}","url":"https://downloads.invalid/v{version}/ocx.tar.gz"}}"#
        )
    };
    format!(
        r#"{{"schema":1,"latest":{{"version":"0.7.0","channel":"stable"}},"latest_next":{{"version":"0.8.0-rc.1","channel":"next"}},"releases":[{},{}]}}"#,
        row("0.8.0-rc.1", &"2".repeat(64)),
        row("0.7.0", &"1".repeat(64))
    )
}

#[test]
fn the_latest_sentinels_select_each_channels_newest_row() {
    let server = serve(&channel_dist());
    for (sentinel, version) in [("latest", "0.7.0"), ("latest-next", "0.8.0-rc.1")] {
        let mut resolved = resolved(&server, "/dist.json", Vec::new());
        resolved.version = sentinel.to_owned();
        let row = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap();
        assert_eq!(row.version, version, "{sentinel}");
    }
}

#[test]
fn an_exact_version_absent_from_the_manifest_is_no_release() {
    let server = serve(&channel_dist());
    let mut resolved = resolved(&server, "/dist.json", Vec::new());
    resolved.version = "0.6.0".to_owned();
    let error = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap_err();
    assert!(matches!(error, Error::NoRelease { .. }), "{error:?}");
}

#[test]
fn a_filename_that_is_neither_tar_gz_nor_zip_is_unsupported() {
    let server = serve(&dist_json(&[("0.7.0", TARGET, "ocx.tar.xz", &"e".repeat(64))]));
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let error = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap_err();
    assert!(matches!(error, Error::UnsupportedArchive { .. }), "{error:?}");
}

#[test]
fn a_manifest_over_one_mebibyte_is_too_large() {
    let server = serve(&"x".repeat(1024 * 1024 + 1));
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let error = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap_err();
    assert!(matches!(error, Error::TooLarge { .. }), "{error:?}");
    assert_eq!(server.requests("/dist.json"), 1);
}

#[test]
fn a_pinned_dist_snapshot_must_hash_to_its_name() {
    let body = dist_json(&[("0.7.0", TARGET, "ocx.tar.gz", &"f".repeat(64))]);
    let name = format!("/dist/{}.json", "0".repeat(64));
    let server = FixtureServer::start(vec![Route::ok(&name, body)]);
    let resolved = resolved(&server, &name, Vec::new());
    let error = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap_err();
    assert!(matches!(error, Error::ChecksumMismatch { .. }), "{error:?}");
    assert_eq!(server.requests(&name), 1);
}

#[test]
fn an_http_url_fails_before_any_connection() {
    let server = serve("{}");
    let mut resolved = resolved(&server, "/dist.json", Vec::new());
    resolved.dist_url = resolved.dist_url.replacen("https://", "http://", 1);
    let outcome = Client::new(&resolved).and_then(|client| fetch_row(&client, &resolved));
    assert!(matches!(outcome.unwrap_err(), Error::NotHttps { .. }));
    assert_eq!(server.requests("/dist.json"), 0);
}

#[test]
fn a_redirect_to_http_is_refused() {
    let server = FixtureServer::start(vec![Route::redirect("/dist.json", "http://example.invalid/dist.json")]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let error = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap_err();
    assert!(matches!(error, Error::NotHttps { .. }), "{error:?}");
    assert_eq!(server.requests("/dist.json"), 1, "a refused redirect is final");
}

#[test]
fn a_malformed_manifest_is_final() {
    for body in [
        "not json",
        r#"{"schema":2,"latest":null,"latest_next":null,"releases":[]}"#,
    ] {
        let server = serve(body);
        let resolved = resolved(&server, "/dist.json", Vec::new());
        let error = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap_err();
        assert!(matches!(error, Error::Manifest { .. }), "{error:?}");
        assert_eq!(server.requests("/dist.json"), 1, "{body}");
    }
}

#[test]
fn an_http_archive_url_fails_before_any_request() {
    let work = TempDir::new().unwrap();
    let server = FixtureServer::start(vec![Route::ok(ARCHIVE_PATH, b"x".to_vec())]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let mut row = row_for(&server, ARCHIVE_PATH, &"0".repeat(64));
    row.url = row.url.replacen("https://", "http://", 1);
    let error = download(&Client::new(&resolved).unwrap(), &row, &work.path().join("out")).unwrap_err();
    assert!(matches!(error, Error::NotHttps { .. }), "{error:?}");
    assert_eq!(server.requests(ARCHIVE_PATH), 0);
}

#[test]
fn a_request_timeout_status_is_retried_three_times() {
    let server = FixtureServer::start(vec![Route::status("/dist.json", 408)]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let error = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap_err();
    assert!(matches!(error, Error::Http { status: 408, .. }), "{error:?}");
    assert_eq!(server.requests("/dist.json"), 3);
}

#[test]
fn server_errors_are_retried_three_times_then_reported() {
    let server = FixtureServer::start(vec![Route::status("/dist.json", 503)]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let error = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap_err();
    assert!(matches!(error, Error::Http { status: 503, .. }), "{error:?}");
    assert_eq!(server.requests("/dist.json"), 3);
}

#[test]
fn a_client_error_other_than_429_is_not_retried() {
    let server = FixtureServer::start(vec![Route::status("/dist.json", 404)]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let error = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap_err();
    assert!(matches!(error, Error::Http { status: 404, .. }), "{error:?}");
    assert_eq!(server.requests("/dist.json"), 1);
}

#[test]
fn too_many_requests_is_retried_three_times() {
    let server = FixtureServer::start(vec![Route::status("/dist.json", 429)]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let error = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap_err();
    assert!(matches!(error, Error::Http { status: 429, .. }), "{error:?}");
    assert_eq!(server.requests("/dist.json"), 3);
}

#[test]
fn a_transport_failure_is_retried_three_times() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    // A listener that drops every connection before the TLS handshake; the thread ends with the test process.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let connections = Arc::new(AtomicUsize::new(0));
    let seen = connections.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            seen.fetch_add(1, Ordering::SeqCst);
            drop(stream);
        }
    });
    let server = serve("{}");
    let mut resolved = resolved(&server, "/dist.json", Vec::new());
    resolved.dist_url = format!("https://127.0.0.1:{port}/dist.json");
    let error = fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap_err();
    assert!(matches!(error, Error::Network { .. }), "{error:?}");
    assert_eq!(connections.load(Ordering::SeqCst), 3);
}

#[test]
fn an_archive_over_the_size_cap_is_too_large_after_one_request() {
    let work = TempDir::new().unwrap();
    let server = FixtureServer::start(vec![Route::ok(ARCHIVE_PATH, vec![0_u8; 256 * 1024 * 1024 + 1])]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let destination = work.path().join("out");
    let error = download(
        &Client::new(&resolved).unwrap(),
        &row_for(&server, ARCHIVE_PATH, &"0".repeat(64)),
        &destination,
    )
    .unwrap_err();
    assert!(matches!(error, Error::TooLarge { .. }), "{error:?}");
    assert_eq!(server.requests(ARCHIVE_PATH), 1);
    assert!(!destination.exists(), "the oversized partial file is removed");
}

fn row_for(server: &FixtureServer, path: &str, sha256: &str) -> Row {
    Row {
        version: "0.7.0".to_owned(),
        tag: "v0.7.0".to_owned(),
        filename: ARCHIVE.to_owned(),
        url: server.url(path),
        sha256: sha256.to_owned(),
        kind: if cfg!(windows) {
            ArchiveKind::Zip
        } else {
            ArchiveKind::TarGz
        },
    }
}

#[test]
fn download_writes_the_archive_when_the_digest_matches() {
    let work = TempDir::new().unwrap();
    let shim = write_fake_ocx(&work.path().join("shim"), "0.7.0", &ContractMap::matching());
    let archive = pack(&shim, &work.path().join(ARCHIVE));
    let bytes = std::fs::read(&archive).unwrap();
    let server = FixtureServer::start(vec![Route::ok(ARCHIVE_PATH, bytes.clone())]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let digest = super::support::archive::sha256_hex(&bytes);
    let destination = work.path().join("downloaded.tar.gz");
    download(
        &Client::new(&resolved).unwrap(),
        &row_for(&server, ARCHIVE_PATH, &digest),
        &destination,
    )
    .unwrap();
    assert_eq!(std::fs::read(destination).unwrap(), bytes);
}

#[test]
fn a_download_with_the_wrong_digest_fails_without_a_retry() {
    let work = TempDir::new().unwrap();
    let server = FixtureServer::start(vec![Route::ok(ARCHIVE_PATH, b"not the archive".to_vec())]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let error = download(
        &Client::new(&resolved).unwrap(),
        &row_for(&server, ARCHIVE_PATH, &"0".repeat(64)),
        &work.path().join("out"),
    )
    .unwrap_err();
    assert!(matches!(error, Error::ChecksumMismatch { .. }), "{error:?}");
    assert_eq!(server.requests(ARCHIVE_PATH), 1);
}

#[test]
fn https_proxy_routes_the_request_through_the_proxy() {
    let server = serve(&dist_json(&[("0.7.0", TARGET, "ocx.tar.gz", &"1".repeat(64))]));
    let proxy = ConnectProxy::start();
    let resolved = resolved(&server, "/dist.json", env(&[("HTTPS_PROXY", &proxy.url())]));
    fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap();
    assert_eq!(proxy.tunnels().len(), 1);
}

#[test]
fn the_lower_case_proxy_variable_wins_and_https_proxy_beats_all_proxy() {
    let server = serve(&dist_json(&[("0.7.0", TARGET, "ocx.tar.gz", &"1".repeat(64))]));
    let (lower, upper, all) = (ConnectProxy::start(), ConnectProxy::start(), ConnectProxy::start());
    let environment = env(&[
        ("https_proxy", &lower.url()),
        ("HTTPS_PROXY", &upper.url()),
        ("ALL_PROXY", &all.url()),
    ]);
    let resolved = resolved(&server, "/dist.json", environment);
    fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap();
    assert_eq!(
        (lower.tunnels().len(), upper.tunnels().len(), all.tunnels().len()),
        (1, 0, 0)
    );
    let resolved = self::resolved(
        &server,
        "/dist.json",
        env(&[("HTTPS_PROXY", &upper.url()), ("ALL_PROXY", &all.url())]),
    );
    fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap();
    assert_eq!((upper.tunnels().len(), all.tunnels().len()), (1, 0));
}

#[test]
fn all_proxy_applies_when_https_proxy_is_unset() {
    let server = serve(&dist_json(&[("0.7.0", TARGET, "ocx.tar.gz", &"1".repeat(64))]));
    let proxy = ConnectProxy::start();
    let resolved = resolved(&server, "/dist.json", env(&[("all_proxy", &proxy.url())]));
    fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap();
    assert_eq!(proxy.tunnels().len(), 1);
}

#[test]
fn http_proxy_is_not_read() {
    let server = serve(&dist_json(&[("0.7.0", TARGET, "ocx.tar.gz", &"1".repeat(64))]));
    let proxy = ConnectProxy::start();
    let resolved = resolved(
        &server,
        "/dist.json",
        env(&[("HTTP_PROXY", &proxy.url()), ("http_proxy", &proxy.url())]),
    );
    fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap();
    assert!(proxy.tunnels().is_empty());
}

#[test]
fn no_proxy_bypasses_listed_host_suffixes_and_star_disables_the_proxy() {
    let server = serve(&dist_json(&[("0.7.0", TARGET, "ocx.tar.gz", &"1".repeat(64))]));
    let proxy = ConnectProxy::start();
    for no_proxy in ["127.0.0.1", "other.invalid,127.0.0.1", "*"] {
        let resolved = resolved(
            &server,
            "/dist.json",
            env(&[("HTTPS_PROXY", &proxy.url()), ("NO_PROXY", no_proxy)]),
        );
        fetch_row(&Client::new(&resolved).unwrap(), &resolved).unwrap();
    }
    assert!(proxy.tunnels().is_empty());
}

#[test]
fn an_unsupported_proxy_scheme_is_a_proxy_error_naming_the_variable() {
    let server = serve("{}");
    let resolved = resolved(
        &server,
        "/dist.json",
        env(&[("HTTPS_PROXY", "socks5://127.0.0.1:1080")]),
    );
    let error = Client::new(&resolved)
        .and_then(|client| fetch_row(&client, &resolved))
        .unwrap_err();
    let Error::Proxy { variable, .. } = error else {
        panic!("expected Proxy, got {error:?}")
    };
    assert_eq!(variable, "HTTPS_PROXY");
}

#[cfg(unix)]
fn extract(archive: &Path, work: &TempDir) -> Result<std::path::PathBuf, Error> {
    let out = work.path().join("ocx-out");
    extract_binary(archive, ArchiveKind::TarGz, &out).map(|()| out)
}

#[cfg(unix)]
#[test]
fn extraction_writes_the_single_ocx_member_with_mode_0755() {
    use std::os::unix::fs::PermissionsExt as _;
    let work = TempDir::new().unwrap();
    let shim = write_fake_ocx(&work.path().join("shim"), "0.7.0", &ContractMap::matching());
    let archive = tar_gz_with_binary(&shim, &work.path().join("a.tar.gz"));
    let out = extract(&archive, &work).unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), std::fs::read(&shim).unwrap());
    assert_eq!(std::fs::metadata(&out).unwrap().permissions().mode() & 0o777, 0o755);
}

#[cfg(unix)]
fn decoys() -> Vec<Entry> {
    vec![
        Entry::Symlink {
            path: "ocx".to_owned(),
            target: "/etc/passwd".to_owned(),
        },
        Entry::File {
            path: "README".to_owned(),
            content: b"x".to_vec(),
        },
        Entry::File {
            path: "bin/ocx".to_owned(),
            content: b"nested is not the root member".to_vec(),
        },
    ]
}

#[cfg(unix)]
#[test]
fn extraction_ignores_symlinks_and_other_members_and_takes_the_one_regular_ocx() {
    let work = TempDir::new().unwrap();
    let mut entries = decoys();
    entries.push(Entry::File {
        path: "ocx".to_owned(),
        content: b"the binary".to_vec(),
    });
    let archive = tar_gz_with_entries(&entries, &work.path().join("a.tar.gz"));
    let out = extract(&archive, &work).unwrap();
    assert_eq!(std::fs::read(out).unwrap(), b"the binary");
}

#[cfg(unix)]
#[test]
fn extraction_without_a_regular_ocx_member_is_an_archive_error() {
    let work = TempDir::new().unwrap();
    let archive = tar_gz_with_entries(&decoys(), &work.path().join("a.tar.gz"));
    assert!(
        matches!(extract(&archive, &work).unwrap_err(), Error::Archive { .. }),
        "no regular `ocx` member"
    );
}

#[cfg(unix)]
#[test]
fn extraction_of_two_matching_members_is_an_archive_error() {
    let work = TempDir::new().unwrap();
    let file = || Entry::File {
        path: "ocx".to_owned(),
        content: b"one".to_vec(),
    };
    let archive = tar_gz_with_entries(&[file(), file()], &work.path().join("a.tar.gz"));
    assert!(matches!(extract(&archive, &work).unwrap_err(), Error::Archive { .. }));
}

#[cfg(unix)]
#[test]
fn extraction_stops_at_512_mebibytes() {
    let work = TempDir::new().unwrap();
    let archive = tar_gz_with_zero_member(512 * 1024 * 1024 + 1, &work.path().join("a.tar.gz"));
    assert!(matches!(extract(&archive, &work).unwrap_err(), Error::TooLarge { .. }));
}

fn snapshot(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    pairs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect()
}

fn proxy_variable(pairs: &[(&str, &str)]) -> Result<Option<(&'static str, String)>, Error> {
    super::http::proxy_url(&snapshot(pairs))
}

#[test]
fn proxy_variable_precedence_is_lower_case_first_and_https_before_all() {
    let all = [
        ("https_proxy", "http://https-lower:1"),
        ("HTTPS_PROXY", "http://https-upper:1"),
        ("all_proxy", "http://all-lower:1"),
        ("ALL_PROXY", "http://all-upper:1"),
    ];
    for (count, expected) in [
        (4, "https_proxy"),
        (3, "HTTPS_PROXY"),
        (2, "all_proxy"),
        (1, "ALL_PROXY"),
    ] {
        let kept: Vec<_> = all.iter().rev().take(count).copied().collect();
        assert_eq!(proxy_variable(&kept).unwrap().unwrap().0, expected);
    }
}

#[test]
fn http_proxy_and_empty_values_are_not_read() {
    assert!(
        proxy_variable(&[("HTTP_PROXY", "http://p:1"), ("http_proxy", "http://p:1")])
            .unwrap()
            .is_none()
    );
    assert!(proxy_variable(&[("HTTPS_PROXY", " ")]).unwrap().is_none());
}

#[test]
fn no_proxy_bypass_list_and_star() {
    use super::http::{bypassed, no_proxy_entries};
    let entries = no_proxy_entries(&snapshot(&[("NO_PROXY", "example.invalid, .corp.invalid")]));
    assert!(bypassed(&entries, "example.invalid"));
    assert!(bypassed(&entries, "a.example.invalid"));
    assert!(bypassed(&entries, "a.corp.invalid"));
    assert!(!bypassed(&entries, "other.invalid"));
    assert!(bypassed(
        &no_proxy_entries(&snapshot(&[("no_proxy", "*")])),
        "anything.invalid"
    ));
}

#[test]
fn socks_proxy_schemes_are_refused_naming_the_variable() {
    for scheme in ["socks5", "socks4", "socks"] {
        let url = format!("{scheme}://127.0.0.1:1080");
        let Err(Error::Proxy { variable, .. }) = proxy_variable(&[("ALL_PROXY", &url)]) else {
            panic!("{scheme} must be refused")
        };
        assert_eq!(variable, "ALL_PROXY");
    }
}

#[test]
fn client_new_refuses_an_http_url_and_a_socks_proxy_without_a_connection() {
    let mut resolved = Resolved {
        dist_url: "http://example.invalid/dist.json".to_owned(),
        mirror_url: None,
        ca_bundle: None,
        version: "0.7.0".to_owned(),
        target: TARGET.to_owned(),
        environment: Vec::new(),
        cache_root: std::env::temp_dir(),
    };
    assert!(matches!(Client::new(&resolved).err(), Some(Error::NotHttps { .. })));
    resolved.dist_url = "https://example.invalid/dist.json".to_owned();
    resolved.environment = env(&[("HTTPS_PROXY", "socks5://127.0.0.1:1080")]);
    assert!(matches!(Client::new(&resolved).err(), Some(Error::Proxy { .. })));
}

/// Both deadlines are long unless a test names one, so each test shows exactly one of them firing.
const SHORT: std::time::Duration = std::time::Duration::from_millis(300);
const LONG: std::time::Duration = std::time::Duration::from_secs(60);

fn timeouts(response: std::time::Duration, read: std::time::Duration, total: std::time::Duration) -> Timeouts {
    Timeouts { response, read, total }
}

#[test]
fn a_server_that_never_answers_ends_at_the_response_timeout_and_is_tried_three_times() {
    let server = FixtureServer::start(vec![Route::stalled("/dist.json", Vec::new(), Stall::BeforeHeaders)]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let client = Client::with_timeouts(&resolved, timeouts(SHORT, LONG, LONG)).unwrap();
    let error = fetch_row_with(&client, &resolved, &mut |_| {}).unwrap_err();
    assert!(matches!(error, Error::Network { .. }), "{error:?}");
    assert_eq!(server.requests("/dist.json"), 3);
}

#[test]
fn a_body_that_stops_after_the_headers_ends_at_the_read_timeout_and_is_tried_three_times() {
    let work = TempDir::new().unwrap();
    let server = FixtureServer::start(vec![Route::stalled(
        ARCHIVE_PATH,
        vec![1_u8; 4096],
        Stall::AfterHeaders,
    )]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let client = Client::with_timeouts(&resolved, timeouts(LONG, SHORT, LONG)).unwrap();
    let destination = work.path().join("out");
    let row = row_for(&server, ARCHIVE_PATH, &"0".repeat(64));
    let error = download_with(&client, &row, &destination, &mut |_| {}).unwrap_err();
    assert!(matches!(error, Error::Network { .. }), "{error:?}");
    assert_eq!(server.requests(ARCHIVE_PATH), 3);
    assert!(!destination.exists(), "a stalled partial download is removed");
}

#[test]
fn a_body_that_stops_midway_ends_at_the_read_timeout() {
    let work = TempDir::new().unwrap();
    let server = FixtureServer::start(vec![Route::stalled(
        ARCHIVE_PATH,
        vec![1_u8; 4096],
        Stall::AfterBytes(1000),
    )]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let client = Client::with_timeouts(&resolved, timeouts(LONG, SHORT, LONG)).unwrap();
    let row = row_for(&server, ARCHIVE_PATH, &"0".repeat(64));
    let error = download_with(&client, &row, &work.path().join("out"), &mut |_| {}).unwrap_err();
    assert!(matches!(error, Error::Network { .. }), "{error:?}");
    assert_eq!(server.requests(ARCHIVE_PATH), 3);
}

#[test]
fn the_whole_call_has_a_wall_clock_cap_whatever_the_reads_do() {
    let work = TempDir::new().unwrap();
    let server = FixtureServer::start(vec![Route::stalled(
        ARCHIVE_PATH,
        vec![1_u8; 4096],
        Stall::AfterBytes(1000),
    )]);
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let client = Client::with_timeouts(&resolved, timeouts(LONG, LONG, SHORT)).unwrap();
    let row = row_for(&server, ARCHIVE_PATH, &"0".repeat(64));
    let error = download_with(&client, &row, &work.path().join("out"), &mut |_| {}).unwrap_err();
    assert!(matches!(error, Error::Network { .. }), "{error:?}");
    assert_eq!(server.requests(ARCHIVE_PATH), 3);
}

#[test]
fn a_url_with_a_user_name_or_password_is_refused_and_never_echoed() {
    let server = serve("{}");
    let with_credentials = |url: &str| {
        let mut resolved = resolved(&server, "/dist.json", Vec::new());
        resolved.dist_url = url.to_owned();
        resolved
    };
    let leaks = |error: &Error| {
        let text = format!("{error} {error:?}");
        ["hunter2", "alice", "token=abc"]
            .iter()
            .any(|secret| text.contains(secret))
    };
    let dist = with_credentials("https://alice:hunter2@example.invalid/dist.json?token=abc");
    let error = Client::new(&dist).err().unwrap();
    assert!(
        matches!(&error, Error::UrlCredentials { url } if url == "https://example.invalid/dist.json"),
        "{error:?}"
    );
    assert!(!leaks(&error));

    let mut mirror = with_credentials("https://example.invalid/dist.json");
    mirror.mirror_url = Some("https://alice:hunter2@mirror.invalid/ocx".to_owned());
    let error = Client::new(&mirror).err().unwrap();
    assert!(
        matches!(error, Error::UrlCredentials { .. }) && !leaks(&error),
        "{error:?}"
    );

    let work = TempDir::new().unwrap();
    let client = Client::new(&with_credentials("https://example.invalid/dist.json")).unwrap();
    let mut row = row_for(&server, ARCHIVE_PATH, &"0".repeat(64));
    row.url = "https://alice:hunter2@example.invalid/ocx.tar.gz?token=abc".to_owned();
    let error = download(&client, &row, &work.path().join("out")).unwrap_err();
    assert!(
        matches!(error, Error::UrlCredentials { .. }) && !leaks(&error),
        "{error:?}"
    );
}

#[test]
fn a_query_string_never_reaches_an_error() {
    let server = serve("{}");
    let mut resolved = resolved(&server, "/dist.json", Vec::new());
    resolved.dist_url = format!("{}?token=abc#frag", server.url("/missing.json"));
    let client = Client::new(&resolved).unwrap();
    let error = fetch_row_with(&client, &resolved, &mut |_| {}).unwrap_err();
    assert!(matches!(&error, Error::Http { status: 404, .. }), "{error:?}");
    let text = format!("{error} {error:?}");
    assert!(
        text.contains("/missing.json") && !text.contains("token") && !text.contains("frag"),
        "{text}"
    );
}

#[test]
fn a_query_token_of_a_url_the_client_cannot_use_reaches_no_error_text() {
    let server = serve("{}");
    let resolved = resolved(&server, "/dist.json", Vec::new());
    let client = Client::new(&resolved).unwrap();
    let mut refused = 0;
    for url in [
        "https://exa mple.invalid/dist.json?token=SECRETTOKEN#frag",
        "https:///dist.json?token=SECRETTOKEN",
        "https://?token=SECRETTOKEN",
        "https://example.invalid/di st.json?token=SECRETTOKEN",
    ] {
        let Err(error) = client.get(url) else { continue };
        refused += 1;
        assert_no_token(url, &error);
    }
    assert!(refused > 0, "no URL was refused, so nothing was checked");
}

/// `ureq` quotes the whole URI in a `BadUri`, which the client never gets from a URL `http` already refuses, so the
/// mapping is driven with the error `ureq` raises for a URI without a host.
#[test]
fn a_bad_uri_error_of_the_transport_library_is_mapped_without_the_uri_text() {
    let url = "https://?token=SECRETTOKEN#frag";
    let error = super::http::network_error(url, ureq::Error::BadUri(format!("{url} is missing host")));
    assert!(
        matches!(&error, Error::Network { source, .. }
        if matches!(source.downcast_ref::<ureq::Error>(), Some(ureq::Error::BadUri(_)))),
        "{error:?}"
    );
    assert_no_token(url, &error);
}

fn assert_no_token(url: &str, error: &Error) {
    let mut text = format!("{error} {error:?}");
    let mut cause = std::error::Error::source(error);
    while let Some(source) = cause {
        text.push_str(&format!(" {source} {source:?}"));
        cause = source.source();
    }
    assert!(!text.contains("SECRETTOKEN") && !text.contains("frag"), "{url}: {text}");
}

#[test]
fn debug_of_the_resolved_options_lists_variable_names_only() {
    let server = serve("{}");
    let mut resolved = resolved(
        &server,
        "/dist.json",
        env(&[
            ("HTTPS_PROXY", "http://alice:hunter2@proxy.invalid:3128"),
            ("TOKEN", "s3cret"),
        ]),
    );
    resolved.dist_url = "https://alice:hunter2@example.invalid/dist.json?token=abc".to_owned();
    let text = format!("{resolved:?}");
    assert!(text.contains("HTTPS_PROXY") && text.contains("TOKEN"), "{text}");
    for secret in ["hunter2", "s3cret", "alice", "token=abc"] {
        assert!(!text.contains(secret), "{secret} leaked: {text}");
    }
    let options = Options::new()
        .with_dist_url("https://alice:hunter2@example.invalid/dist.json")
        .with_environment(env(&[("TOKEN", "s3cret")]));
    let text = format!("{options:?}");
    assert!(
        text.contains("TOKEN") && !text.contains("s3cret") && !text.contains("hunter2"),
        "{text}"
    );
}

#[test]
fn the_last_entry_of_the_snapshot_names_the_proxy() {
    let (old, new) = ("http://old.invalid:1", "http://new.invalid:2");
    let (variable, url) = proxy_variable(&[("HTTPS_PROXY", old), ("PATH", "/bin"), ("HTTPS_PROXY", new)])
        .unwrap()
        .unwrap();
    assert_eq!((variable, url.as_str()), ("HTTPS_PROXY", new));
    let entries = super::http::no_proxy_entries(&snapshot(&[("NO_PROXY", "old.invalid"), ("NO_PROXY", "new.invalid")]));
    assert_eq!(entries, ["new.invalid"]);
}

#[test]
fn a_proxy_value_that_does_not_parse_is_reported_without_its_credentials() {
    let server = serve("{}");
    for value in ["http://alice:hunter2@[bad", "socks5://alice:hunter2@proxy.invalid:1"] {
        let resolved = resolved(&server, "/dist.json", env(&[("HTTPS_PROXY", value)]));
        let error = Client::new(&resolved).err().unwrap();
        let Error::Proxy { variable, .. } = &error else {
            panic!("expected Proxy for {value}: {error:?}")
        };
        assert_eq!(variable, "HTTPS_PROXY");
        let text = format!("{error} {error:?}");
        assert!(!text.contains("hunter2") && !text.contains("alice"), "{value}: {text}");
    }
}

#[test]
fn a_ca_bundle_that_is_missing_or_not_pem_has_its_own_error() {
    let work = TempDir::new().unwrap();
    let server = serve("{}");
    let garbage = work.path().join("garbage.pem");
    std::fs::write(
        &garbage,
        "-----BEGIN CERTIFICATE-----\n!!not base64!!\n-----END CERTIFICATE-----\n",
    )
    .unwrap();
    let empty = work.path().join("empty.pem");
    std::fs::write(&empty, "no certificate here\n").unwrap();
    for bundle in [work.path().join("missing.pem"), garbage, empty] {
        let mut resolved = resolved(&server, "/dist.json", Vec::new());
        resolved.ca_bundle = Some(bundle.clone().into_os_string());
        let error = Client::new(&resolved).err().unwrap();
        assert!(
            matches!(&error, Error::CaBundle { path, .. } if *path == bundle),
            "{error:?}"
        );
        let text = error.to_string();
        assert!(
            text.contains("with_ca_bundle") && text.contains("OCX_INSTALL_CA_BUNDLE"),
            "{text}"
        );
        assert!(!text.contains("you may write"), "{text}");
    }
}

fn release_server(version: &str, latest_next: Option<&str>) -> (FixtureServer, TempDir) {
    let work = TempDir::new().unwrap();
    let shim = write_fake_ocx(&work.path().join("shim"), version, &ContractMap::matching());
    if latest_next.is_none() {
        return (serve_release(version, &shim, work.path()), work);
    }
    let archive = pack(&shim, &work.path().join(ARCHIVE));
    let bytes = std::fs::read(archive).unwrap();
    let digest = super::support::archive::sha256_hex(&bytes);
    let server = FixtureServer::start_with(|base| {
        let row = |version: &str| {
            serde_json::json!({
                "version": version, "channel": "next", "tag": format!("v{version}"), "target": host_target(),
                "filename": ARCHIVE, "sha256": digest, "url": format!("{base}{ARCHIVE_PATH}"),
            })
        };
        let dist = serde_json::json!({
            "schema": 1,
            "latest": { "version": "0.1.0", "channel": "stable" },
            "latest_next": { "version": version, "channel": "next" },
            "releases": [row(version)],
        });
        vec![
            Route::ok("/dist.json", dist.to_string()),
            Route::ok(ARCHIVE_PATH, bytes.clone()),
        ]
    });
    (server, work)
}

#[test]
fn latest_is_accepted_by_the_version_of_the_row_it_selected() {
    let (server, _work) = release_server("0.7.3", None);
    let options = |cache: &TempDir, pairs: &[(&str, &str)]| {
        let mut pairs = pairs.to_vec();
        pairs.push(("PATH", ""));
        Options::new()
            .with_cache_dir(cache.path())
            .with_dist_url(server.url("/dist.json"))
            .with_ca_bundle(server.ca_bundle())
            .with_environment(env(&pairs))
    };
    let (by_setter, by_variable) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let found = ensure(&options(&by_setter, &[]).with_version("latest")).unwrap();
    assert_eq!((found.version(), found.source()), ("0.7.3", Source::Download));
    let found = ensure(&options(&by_variable, &[("OCX_INSTALL_VERSION", "latest")])).unwrap();
    assert_eq!((found.version(), found.source()), ("0.7.3", Source::Download));
}

#[test]
fn latest_next_is_accepted_by_the_version_of_the_row_it_selected() {
    let (server, _work) = release_server("0.8.0-rc.1", Some("0.8.0-rc.1"));
    let cache = TempDir::new().unwrap();
    let options = Options::new()
        .with_cache_dir(cache.path())
        .with_dist_url(server.url("/dist.json"))
        .with_ca_bundle(server.ca_bundle())
        .with_environment(env(&[("PATH", ""), ("OCX_INSTALL_VERSION", "latest-next")]));
    let found = ensure(&options).unwrap();
    assert_eq!((found.version(), found.source()), ("0.8.0-rc.1", Source::Download));
    let channel = TempDir::new().unwrap();
    let found = ensure(&options.with_cache_dir(channel.path()).with_channel(Channel::Next)).unwrap();
    assert_eq!(found.version(), "0.8.0-rc.1");
}

#[test]
fn an_entry_a_second_installer_moves_aside_after_the_rename_is_adopted_again() {
    let (server, _work) = release_server("0.7.0", None);
    let cache = TempDir::new().unwrap();
    let options = Options::new()
        .with_cache_dir(cache.path())
        .with_version("0.7.0")
        .with_dist_url(server.url("/dist.json"))
        .with_ca_bundle(server.ca_bundle())
        .with_environment(env(&[("PATH", "")]))
        .with_force(true);
    let removed = std::cell::Cell::new(false);
    // Another forcing installer renames this one's fresh entry aside once, between its rename and its acceptance.
    let found = ensure_download(&options, &|installed| {
        if !removed.replace(true) {
            std::fs::remove_dir_all(&installed.entry).unwrap();
        }
    })
    .unwrap();
    assert!(found.path().is_file());
    assert_eq!(found.source(), Source::Download);
    found.into_ocx().handshake().unwrap();
}

fn forcing_options(server: &FixtureServer, cache: &TempDir) -> Options {
    Options::new()
        .with_cache_dir(cache.path())
        .with_version("0.7.0")
        .with_dist_url(server.url("/dist.json"))
        .with_ca_bundle(server.ca_bundle())
        .with_environment(env(&[("PATH", "")]))
        .with_force(true)
}

/// Another forcing installer swaps a new directory in at the entry's path while this call's handshake runs: the
/// handshake then fails on a binary that existed a moment ago, and the path holds a different entry by the time the
/// failure is read. A binary that exists and answers wrongly, in the directory this call placed, stays refused.
#[cfg(unix)]
#[test]
fn an_entry_replaced_by_another_installer_is_not_reported_as_incompatible() {
    let (server, _work) = release_server("0.7.0", None);
    let cache = TempDir::new().unwrap();
    let replaced = std::cell::Cell::new(false);
    let found = ensure_download(&forcing_options(&server, &cache), &|installed| {
        if !replaced.replace(true) {
            let aside = installed.entry.with_file_name("aside");
            std::fs::rename(&installed.entry, &aside).unwrap();
            // The new directory has a source record too, so only its identity tells it from this call's entry.
            std::fs::create_dir(&installed.entry).unwrap();
            std::fs::copy(aside.join("source.json"), installed.entry.join("source.json")).unwrap();
            write_fake_raw(&installed.binary, "not-json", None, None);
        }
    })
    .unwrap();
    assert_eq!(found.source(), Source::Download);
    found.into_ocx().handshake().unwrap();
}

/// The start fails with "not found" although the entry looks untouched when the failure is read. Another installer
/// causes this on Windows, where a swapped directory has no identity to compare; a missing interpreter does it here.
#[cfg(unix)]
#[test]
fn a_binary_that_was_missing_when_it_was_started_is_installed_again() {
    let (server, _work) = release_server("0.7.0", None);
    let cache = TempDir::new().unwrap();
    let broken = std::cell::Cell::new(false);
    let found = ensure_download(&forcing_options(&server, &cache), &|installed| {
        if !broken.replace(true) {
            std::fs::write(&installed.binary, "#!/nonexistent/interpreter\n").unwrap();
            assert!(!installed.changed());
        }
    })
    .unwrap();
    assert_eq!(found.source(), Source::Download);
    found.into_ocx().handshake().unwrap();
}

/// The binary the install placed is not run when the cache directory was swapped after the install.
#[cfg(unix)]
#[test]
fn a_cache_directory_swapped_after_the_install_is_refused_before_the_binary_runs() {
    let (server, _work) = release_server("0.7.0", None);
    let cache = TempDir::new().unwrap();
    let error = ensure_download(&forcing_options(&server, &cache).with_force(false), &|_| {
        let sdk = cache.path().join("ocx-sdk");
        std::fs::rename(&sdk, cache.path().join("moved")).unwrap();
        super::support::link_dir(&sdk, &cache.path().join("moved"));
    })
    .unwrap_err();
    assert!(matches!(error, Error::Cache { .. }), "{error:?}");
}

/// A fake `ocx` script that runs the shell lines `before`, then answers the handshake with `doc`.
#[cfg(unix)]
fn write_script(path: &Path, before: &str, doc: &str) {
    use std::io::Write as _;
    use std::os::unix::fs::PermissionsExt as _;
    let script = format!("#!/bin/sh\n{before}cat <<'DOC'\n{doc}\nDOC\n");
    let mut file = std::fs::File::create(path).unwrap();
    file.write_all(script.as_bytes()).unwrap();
    file.sync_all().unwrap();
    drop(file);
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn an_entry_that_keeps_vanishing_ends_in_a_cache_error_after_three_rounds() {
    let (server, _work) = release_server("0.7.0", None);
    let cache = TempDir::new().unwrap();
    let rounds = std::cell::Cell::new(0);
    let error = ensure_download(&forcing_options(&server, &cache), &|installed| {
        rounds.set(rounds.get() + 1);
        std::fs::remove_dir_all(&installed.entry).unwrap();
    })
    .unwrap_err();
    assert_eq!(rounds.get(), 3);
    let Error::Cache { reason, .. } = &error else {
        panic!("{error:?}");
    };
    // The fixed text is quoted by the troubleshooting page; the last handshake failure is kept inside it.
    assert!(
        reason.starts_with("the cache entry kept changing while it was checked (last handshake: "),
        "{reason}"
    );
    assert!(
        reason.ends_with("); retry the call. If it keeps happening, another process is rewriting the entry"),
        "{reason}"
    );
    let last = reason
        .trim_start_matches("the cache entry kept changing while it was checked (last handshake: ")
        .trim_end_matches("); retry the call. If it keeps happening, another process is rewriting the entry");
    assert!(!last.is_empty(), "{reason}");
    let text = error.to_string();
    assert!(
        text.ends_with(
            "another process is rewriting the entry; fix it, or name another directory with `with_cache_dir`"
        ),
        "{text}"
    );
}

/// A forcing caller whose entry is swapped for a valid second install does not force again: round two adopts it.
/// The first handshake fails on the swap because the replacement answers wrongly on its first run only.
#[cfg(unix)]
#[test]
fn a_forcing_caller_adopts_a_valid_replacement_instead_of_forcing_again() {
    use std::os::unix::fs::MetadataExt as _;
    let (server, _work) = release_server("0.7.0", None);
    let cache = TempDir::new().unwrap();
    let scratch = TempDir::new().unwrap();
    let ran = scratch.path().join("ran");
    let before = format!(
        "if [ ! -e '{0}' ]; then touch '{0}'; echo not-json; exit 0; fi\n",
        ran.display()
    );
    let replaced = std::cell::Cell::new(false);
    let seen = std::cell::RefCell::new(None);
    let found = ensure_download(&forcing_options(&server, &cache), &|installed| {
        if !replaced.replace(true) {
            std::fs::rename(&installed.entry, scratch.path().join("aside")).unwrap();
            std::fs::create_dir(&installed.entry).unwrap();
            write_script(
                &installed.binary,
                &before,
                &super::support::version_document("0.7.0", &ContractMap::matching()),
            );
            super::support::record_source(&installed.binary);
            let (directory, binary) = (
                std::fs::metadata(&installed.entry).unwrap(),
                std::fs::metadata(&installed.binary).unwrap(),
            );
            *seen.borrow_mut() = Some(((directory.dev(), directory.ino()), binary.ino()));
        }
    })
    .unwrap();
    assert_eq!(found.source(), Source::Cache);
    let entry = super::support::cache_entry(cache.path(), "0.7.0");
    let (directory, binary) = (
        std::fs::metadata(&entry).unwrap(),
        std::fs::metadata(entry.join(super::support::exe_name())).unwrap(),
    );
    assert_eq!(
        Some(((directory.dev(), directory.ino()), binary.ino())),
        *seen.borrow(),
        "the replacement stayed in place"
    );
    let script = std::fs::read_to_string(entry.join(super::support::exe_name())).unwrap();
    assert!(script.contains("not-json"), "the replacement's own files survive");
    assert!(ran.exists(), "the first handshake ran the replacement");
}

/// The handshake runs a binary below `<root>/ocx-sdk`: the directory is looked at again once it has answered.
#[cfg(unix)]
#[test]
fn a_cache_directory_swapped_during_the_handshake_is_refused_before_the_binary_is_returned() {
    let work = TempDir::new().unwrap();
    let cache = TempDir::new().unwrap();
    let armed = work.path().join("armed");
    let sdk = cache.path().join("ocx-sdk");
    // The shim swaps the cache directory for an empty one on the run that follows the arming.
    let before = format!(
        "if [ -e '{armed}' ]; then rm '{armed}'; mv '{sdk}' '{moved}'; mkdir '{sdk}'; fi\n",
        armed = armed.display(),
        sdk = sdk.display(),
        moved = work.path().join("moved").display(),
    );
    let shim = work.path().join("shim");
    write_script(
        &shim,
        &before,
        &super::support::version_document("0.7.0", &ContractMap::matching()),
    );
    let server = serve_release("0.7.0", &shim, work.path());
    let error = ensure_download(&forcing_options(&server, &cache).with_force(false), &|_| {
        std::fs::write(&armed, "").unwrap();
    })
    .unwrap_err();
    assert!(
        matches!(&error, Error::Cache { reason, .. } if reason.contains("replaced after it was checked")),
        "{error:?}"
    );
}

#[test]
fn a_binary_that_fails_acceptance_after_the_install_carries_the_handshake_error_as_its_cause() {
    use std::error::Error as _;
    let (server, _work) = release_server("0.7.0", None);
    let cache = TempDir::new().unwrap();
    let options = Options::new()
        .with_cache_dir(cache.path())
        .with_version("0.7.0")
        .with_dist_url(server.url("/dist.json"))
        .with_ca_bundle(server.ca_bundle())
        .with_environment(env(&[("PATH", "")]));
    // The binary answers the smoke test, then turns into one that prints no version document.
    let error = ensure_download(&options, &|installed| {
        write_fake_raw(&installed.binary, "not-json", None, None);
    })
    .unwrap_err();
    assert!(
        matches!(&error, Error::Incompatible { source: Some(_), .. }),
        "{error:?}"
    );
    assert!(error.source().is_some(), "source() reaches the generated error");
}
