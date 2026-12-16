//! The `dist.json` manifest: fetch, digest check, row selection, archive download.

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::Error;
use super::error::display_url;
use super::http::{Client, is_transport, require_https};
use super::seam::{ArchiveKind, LATEST, LATEST_NEXT, Resolved, Row, is_sentinel};
use super::target::canonical;

/// The manifest is a small index; anything larger is not one.
const MANIFEST_CAP: u64 = 1024 * 1024;
/// The largest release archive accepted.
const ARCHIVE_CAP: u64 = 256 * 1024 * 1024;
/// Waits between the three attempts of one transport operation.
const RETRY_WAITS: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(2)];

#[derive(Deserialize)]
struct Manifest {
    schema: u32,
    latest: Option<Pointer>,
    latest_next: Option<Pointer>,
    releases: Vec<Release>,
}

#[derive(Deserialize)]
struct Pointer {
    version: String,
}

#[derive(Deserialize)]
struct Release {
    version: String,
    tag: String,
    target: String,
    filename: String,
    sha256: String,
    url: String,
}

/// Fetches the manifest and returns the row for the resolved version and target.
pub(super) fn fetch_row(client: &Client, resolved: &Resolved) -> Result<Row, Error> {
    fetch_row_with(client, resolved, &mut pause)
}

/// Downloads the row's archive to `destination` and verifies its SHA-256.
pub(super) fn download(client: &Client, row: &Row, destination: &Path) -> Result<(), Error> {
    download_with(client, row, destination, &mut pause)
}

/// Waits `delay`; `park_timeout` can wake early, so the loop runs to the deadline.
fn pause(delay: Duration) {
    let deadline = std::time::Instant::now() + delay;
    while let Some(left) = deadline
        .checked_duration_since(std::time::Instant::now())
        .filter(|d| !d.is_zero())
    {
        std::thread::park_timeout(left);
    }
}

pub(super) fn fetch_row_with(
    client: &Client,
    resolved: &Resolved,
    wait: &mut dyn FnMut(Duration),
) -> Result<Row, Error> {
    let url = &resolved.dist_url;
    let body = with_retries(wait, || {
        let mut response = client.get(url)?;
        read_capped(response.body_mut().as_reader(), MANIFEST_CAP, url, "the manifest")
    })?;
    verify_snapshot(url, &body)?;
    select_row(&body, resolved)
}

pub(super) fn download_with(
    client: &Client,
    row: &Row,
    destination: &Path,
    wait: &mut dyn FnMut(Duration),
) -> Result<(), Error> {
    let result = with_retries(wait, || {
        let mut response = client.get(&row.url)?;
        stream_to_file(response.body_mut().as_reader(), row, destination)
    });
    if result.is_err() {
        // A partial or unverified archive must not stay behind.
        let _ = std::fs::remove_file(destination);
    }
    result
}

/// Runs `operation` up to three times, waiting 1 s then 2 s. Only transport failures, timeouts and the statuses 408,
/// 429 and 5xx retry; every other error is final and costs exactly one request.
fn with_retries<T>(
    wait: &mut dyn FnMut(Duration),
    mut operation: impl FnMut() -> Result<T, Error>,
) -> Result<T, Error> {
    let mut waits = RETRY_WAITS.iter();
    loop {
        match operation() {
            Err(error) if retryable(&error) => match waits.next() {
                Some(delay) => wait(*delay),
                None => return Err(error),
            },
            outcome => return outcome,
        }
    }
}

fn retryable(error: &Error) -> bool {
    match error {
        Error::Network { source, .. } => source.downcast_ref::<ureq::Error>().is_none_or(is_transport),
        Error::Http { status, .. } => matches!(*status, 408 | 429 | 500..),
        _ => false,
    }
}

/// Reads at most `cap` bytes; one more byte is [`Error::TooLarge`].
fn read_capped(reader: impl Read, cap: u64, url: &str, what: &str) -> Result<Vec<u8>, Error> {
    let mut body = Vec::new();
    reader
        .take(cap + 1)
        .read_to_end(&mut body)
        .map_err(|error| network(url, error))?;
    if body.len() as u64 > cap {
        return Err(Error::TooLarge {
            what: what.to_owned(),
            limit: cap,
        });
    }
    Ok(body)
}

fn network(url: &str, error: std::io::Error) -> Error {
    Error::Network {
        url: display_url(url),
        source: Box::new(error),
    }
}

fn stream_to_file(mut reader: impl Read, row: &Row, destination: &Path) -> Result<(), Error> {
    let io = |source| Error::Io {
        path: destination.to_path_buf(),
        source,
    };
    let mut file = std::fs::File::create(destination).map_err(io)?;
    let mut hasher = Sha256::new();
    let mut total: u64 = 0;
    let mut chunk = vec![0_u8; 64 * 1024];
    loop {
        let read = reader.read(&mut chunk).map_err(|error| network(&row.url, error))?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > ARCHIVE_CAP {
            return Err(Error::TooLarge {
                what: "the archive".to_owned(),
                limit: ARCHIVE_CAP,
            });
        }
        let part = chunk.get(..read).unwrap_or_default();
        hasher.update(part);
        file.write_all(part).map_err(io)?;
    }
    file.flush().map_err(io)?;
    let found = hex(&hasher.finalize());
    if !found.eq_ignore_ascii_case(&row.sha256) {
        return Err(Error::ChecksumMismatch {
            url: display_url(&row.url),
            expected: row.sha256.clone(),
            found,
        });
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// A URL named `<64 hex>.json` is a digest-pinned snapshot: the body must hash to its name.
fn verify_snapshot(url: &str, body: &[u8]) -> Result<(), Error> {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or_default();
    let Some(digest) = name.strip_suffix(".json").filter(|digest| is_sha256(digest)) else {
        return Ok(());
    };
    let found = hex(&Sha256::digest(body));
    if found.eq_ignore_ascii_case(digest) {
        return Ok(());
    }
    Err(Error::ChecksumMismatch {
        url: display_url(url),
        expected: digest.to_ascii_lowercase(),
        found,
    })
}

fn manifest_error(resolved: &Resolved, reason: impl Into<String>) -> Error {
    Error::Manifest {
        url: display_url(&resolved.dist_url),
        reason: reason.into(),
    }
}

/// A path segment from the manifest that could climb out of the mirror path or the cache.
fn unsafe_segment(segment: &str) -> bool {
    segment.is_empty() || segment == ".." || segment == "." || segment.contains(['/', '\\'])
}

fn select_row(body: &[u8], resolved: &Resolved) -> Result<Row, Error> {
    let manifest: Manifest =
        serde_json::from_slice(body).map_err(|error| manifest_error(resolved, error.to_string()))?;
    if manifest.schema != 1 {
        return Err(manifest_error(
            resolved,
            format!("schema {} is not supported; expected 1", manifest.schema),
        ));
    }
    let no_release = |version: &str| Error::NoRelease {
        version: version.to_owned(),
        target: resolved.target.clone(),
    };
    let version = match resolved.version.as_str() {
        LATEST => manifest.latest.as_ref(),
        LATEST_NEXT => manifest.latest_next.as_ref(),
        _ => None,
    }
    .map_or(resolved.version.as_str(), |pointer| pointer.version.as_str());
    if is_sentinel(&resolved.version) && version == resolved.version {
        return Err(no_release(&resolved.version));
    }
    let msvc = canonical(&resolved.target);
    let find = |target: &str| {
        manifest
            .releases
            .iter()
            .find(|release| release.version == version && release.target == target)
    };
    let release = find(&resolved.target)
        .or_else(|| find(&msvc))
        .ok_or_else(|| no_release(version))?;
    row_from(release, resolved)
}

fn row_from(release: &Release, resolved: &Resolved) -> Result<Row, Error> {
    require_https(&release.url)?;
    if !is_sha256(&release.sha256) {
        return Err(manifest_error(
            resolved,
            format!("the digest of {} is not 64 hex characters", release.filename),
        ));
    }
    if unsafe_segment(&release.tag) || unsafe_segment(&release.filename) {
        return Err(manifest_error(
            resolved,
            format!("the tag or filename of version {} is not a plain name", release.version),
        ));
    }
    let kind = if release.filename.ends_with(".tar.gz") {
        ArchiveKind::TarGz
    } else if release.filename.ends_with(".zip") {
        ArchiveKind::Zip
    } else {
        return Err(Error::UnsupportedArchive {
            filename: release.filename.clone(),
        });
    };
    let url = match &resolved.mirror_url {
        Some(mirror) => format!("{}/{}/{}", mirror.trim_end_matches('/'), release.tag, release.filename),
        None => release.url.clone(),
    };
    Ok(Row {
        version: release.version.clone(),
        tag: release.tag.clone(),
        filename: release.filename.clone(),
        url,
        sha256: release.sha256.to_ascii_lowercase(),
        kind,
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io::Cursor;

    use super::*;

    const TARGET: &str = "x86_64-unknown-linux-gnu";

    fn resolved(version: &str) -> Resolved {
        Resolved {
            dist_url: "https://dist.invalid/dist.json".to_owned(),
            mirror_url: None,
            ca_bundle: None,
            version: version.to_owned(),
            target: TARGET.to_owned(),
            environment: Vec::new(),
            cache_root: std::env::temp_dir(),
        }
    }

    fn release(version: &str, filename: &str, sha: &str, url: &str) -> String {
        format!(
            r#"{{"version":"{version}","channel":"x","tag":"v{version}","target":"{TARGET}","filename":"{filename}","sha256":"{sha}","url":"{url}"}}"#
        )
    }

    fn good(version: &str) -> String {
        release(
            version,
            "ocx.tar.gz",
            &"a".repeat(64),
            &format!("https://dl.invalid/v{version}/ocx.tar.gz"),
        )
    }

    fn manifest(latest: &str, latest_next: Option<&str>, releases: &[String]) -> Vec<u8> {
        let next = latest_next.map_or("null".to_owned(), |version| {
            format!(r#"{{"version":"{version}","channel":"next"}}"#)
        });
        format!(
            r#"{{"schema":1,"latest":{{"version":"{latest}","channel":"stable"}},"latest_next":{next},"releases":[{}]}}"#,
            releases.join(",")
        )
        .into_bytes()
    }

    fn row(version: &str, body: &[u8]) -> Result<Row, Error> {
        select_row(body, &resolved(version))
    }

    #[test]
    fn latest_selects_the_stable_channel_row() {
        let body = manifest("0.7.0", Some("0.8.0-rc.1"), &[good("0.8.0-rc.1"), good("0.7.0")]);
        assert_eq!(row("latest", &body).unwrap().version, "0.7.0");
    }

    #[test]
    fn latest_next_selects_the_next_channel_row() {
        let body = manifest("0.7.0", Some("0.8.0-rc.1"), &[good("0.8.0-rc.1"), good("0.7.0")]);
        assert_eq!(row("latest-next", &body).unwrap().version, "0.8.0-rc.1");
    }

    #[test]
    fn latest_next_without_a_next_release_is_no_release() {
        let body = manifest("0.7.0", None, &[good("0.7.0")]);
        let error = row("latest-next", &body).unwrap_err();
        assert!(
            matches!(&error, Error::NoRelease { version, .. } if version == "latest-next"),
            "{error:?}"
        );
    }

    #[test]
    fn an_exact_version_absent_from_the_manifest_is_no_release() {
        let body = manifest("0.7.0", None, &[good("0.7.0")]);
        let error = row("0.6.0", &body).unwrap_err();
        assert!(
            matches!(&error, Error::NoRelease { version, .. } if version == "0.6.0"),
            "{error:?}"
        );
    }

    #[test]
    fn a_pointer_to_a_version_without_a_row_is_no_release() {
        let body = manifest("0.9.0", None, &[good("0.7.0")]);
        let error = row("latest", &body).unwrap_err();
        assert!(
            matches!(&error, Error::NoRelease { version, .. } if version == "0.9.0"),
            "{error:?}"
        );
    }

    #[test]
    fn a_http_archive_url_is_refused() {
        let body = manifest(
            "0.7.0",
            None,
            &[release("0.7.0", "ocx.tar.gz", &"a".repeat(64), "http://dl.invalid/x")],
        );
        assert!(matches!(row("0.7.0", &body).unwrap_err(), Error::NotHttps { .. }));
    }

    #[test]
    fn an_archive_url_with_credentials_is_refused_and_not_echoed() {
        let body = manifest(
            "0.7.0",
            None,
            &[release(
                "0.7.0",
                "ocx.tar.gz",
                &"a".repeat(64),
                "https://user:hunter2@dl.invalid/x?sig=abc",
            )],
        );
        let error = row("0.7.0", &body).unwrap_err();
        assert!(
            matches!(&error, Error::UrlCredentials { url } if url == "https://dl.invalid/x"),
            "{error:?}"
        );
        let text = format!("{error} {error:?}");
        assert!(!text.contains("hunter2") && !text.contains("sig=abc"), "{text}");
    }

    #[test]
    fn a_malformed_digest_is_a_manifest_error() {
        let body = manifest(
            "0.7.0",
            None,
            &[release("0.7.0", "ocx.tar.gz", "abc", "https://dl.invalid/x")],
        );
        assert!(matches!(row("0.7.0", &body).unwrap_err(), Error::Manifest { .. }));
    }

    #[test]
    fn a_filename_that_climbs_out_is_a_manifest_error() {
        let body = manifest(
            "0.7.0",
            None,
            &[release(
                "0.7.0",
                "../ocx.tar.gz",
                &"a".repeat(64),
                "https://dl.invalid/x",
            )],
        );
        assert!(matches!(row("0.7.0", &body).unwrap_err(), Error::Manifest { .. }));
    }

    #[test]
    fn an_unknown_schema_or_garbage_is_a_manifest_error() {
        let body = br#"{"schema":2,"latest":null,"latest_next":null,"releases":[]}"#;
        assert!(matches!(row("latest", body).unwrap_err(), Error::Manifest { .. }));
        assert!(matches!(
            row("latest", b"not json").unwrap_err(),
            Error::Manifest { .. }
        ));
    }

    #[test]
    fn the_mirror_form_is_mirror_tag_filename() {
        let body = manifest("0.7.0", None, &[good("0.7.0")]);
        let mut resolved = resolved("0.7.0");
        resolved.mirror_url = Some("https://mirror.invalid/base/".to_owned());
        assert_eq!(
            select_row(&body, &resolved).unwrap().url,
            "https://mirror.invalid/base/v0.7.0/ocx.tar.gz"
        );
    }

    #[test]
    fn the_snapshot_digest_must_match_the_name() {
        let body = b"{}";
        let digest = hex(&Sha256::digest(body));
        assert!(verify_snapshot(&format!("https://x.invalid/dist/{digest}.json"), body).is_ok());
        assert!(verify_snapshot(&format!("https://x.invalid/dist/{digest}.json?a=b"), body).is_ok());
        let wrong = format!("https://x.invalid/dist/{}.json", "0".repeat(64));
        assert!(matches!(
            verify_snapshot(&wrong, body).unwrap_err(),
            Error::ChecksumMismatch { .. }
        ));
        assert!(verify_snapshot("https://x.invalid/dist.json", body).is_ok());
    }

    #[test]
    fn the_size_cap_allows_the_limit_and_refuses_one_byte_more() {
        assert_eq!(read_capped(Cursor::new(vec![0; 8]), 8, "u", "x").unwrap().len(), 8);
        let error = read_capped(Cursor::new(vec![0; 9]), 8, "u", "x").unwrap_err();
        assert!(matches!(error, Error::TooLarge { limit: 8, .. }), "{error:?}");
    }

    fn http(status: u16) -> Error {
        Error::Http {
            url: "https://x.invalid".to_owned(),
            status,
        }
    }

    #[test]
    fn transport_failures_retry_three_times_with_one_then_two_seconds() {
        let waits = RefCell::new(Vec::new());
        let calls = RefCell::new(0);
        let outcome: Result<(), Error> = with_retries(&mut |delay| waits.borrow_mut().push(delay), || {
            *calls.borrow_mut() += 1;
            Err(http(503))
        });
        assert!(matches!(outcome.unwrap_err(), Error::Http { status: 503, .. }));
        assert_eq!(*calls.borrow(), 3);
        assert_eq!(*waits.borrow(), [Duration::from_secs(1), Duration::from_secs(2)]);
    }

    #[test]
    fn a_success_after_a_retry_stops_the_schedule() {
        let waits = RefCell::new(0);
        let calls = RefCell::new(0);
        let outcome = with_retries(&mut |_| *waits.borrow_mut() += 1, || {
            *calls.borrow_mut() += 1;
            if *calls.borrow() == 1 { Err(http(429)) } else { Ok(7) }
        });
        assert_eq!((outcome.unwrap(), *waits.borrow()), (7, 1));
    }

    #[test]
    fn permanent_failures_are_not_retried() {
        for error in [
            http(404),
            Error::ChecksumMismatch {
                url: String::new(),
                expected: String::new(),
                found: String::new(),
            },
            Error::TooLarge {
                what: String::new(),
                limit: 1,
            },
        ] {
            let calls = RefCell::new(0);
            let outcome: Result<(), Error> = with_retries(&mut |_| panic!("no wait expected"), || {
                *calls.borrow_mut() += 1;
                Err(match &error {
                    Error::Http { status, .. } => http(*status),
                    Error::ChecksumMismatch { .. } => Error::ChecksumMismatch {
                        url: String::new(),
                        expected: String::new(),
                        found: String::new(),
                    },
                    _ => Error::TooLarge {
                        what: String::new(),
                        limit: 1,
                    },
                })
            });
            assert!(outcome.is_err());
            assert_eq!(*calls.borrow(), 1);
        }
    }

    #[test]
    fn only_transport_timeout_408_429_and_5xx_are_retryable() {
        for status in [408, 429, 500, 503, 599] {
            assert!(retryable(&http(status)), "{status}");
        }
        for status in [400, 401, 403, 404, 410, 451] {
            assert!(!retryable(&http(status)), "{status}");
        }
        let network = |source: Box<dyn std::error::Error + Send + Sync>| Error::Network {
            url: "https://x.invalid".to_owned(),
            source,
        };
        let io = || std::io::Error::other("reset");
        for source in [
            Box::new(io()) as Box<dyn std::error::Error + Send + Sync>,
            Box::new(ureq::Error::Io(io())),
            Box::new(ureq::Error::Timeout(ureq::Timeout::Global)),
            Box::new(ureq::Error::HostNotFound),
            Box::new(ureq::Error::ConnectionFailed),
        ] {
            let error = network(source);
            assert!(retryable(&error), "{error:?}");
        }
        for source in [
            Box::new(ureq::Error::RedirectFailed) as Box<dyn std::error::Error + Send + Sync>,
            Box::new(ureq::Error::TooManyRedirects),
            Box::new(ureq::Error::BadUri("x".to_owned())),
            Box::new(ureq::Error::InvalidProxyUrl),
            Box::new(ureq::Error::Tls("handshake")),
        ] {
            let error = network(source);
            assert!(!retryable(&error), "{error:?}");
        }
        for error in [
            Error::NotHttps { url: String::new() },
            Error::Manifest {
                url: String::new(),
                reason: String::new(),
            },
        ] {
            assert!(!retryable(&error), "{error:?}");
        }
    }

    #[test]
    fn streaming_checks_the_digest_and_leaves_no_trust_in_a_mismatch() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a");
        let bytes = b"archive bytes";
        let mut row = Row {
            version: "0.7.0".to_owned(),
            tag: "v0.7.0".to_owned(),
            filename: "ocx.tar.gz".to_owned(),
            url: "https://x.invalid/a".to_owned(),
            sha256: hex(&Sha256::digest(bytes)),
            kind: ArchiveKind::TarGz,
        };
        stream_to_file(Cursor::new(bytes), &row, &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        row.sha256 = "0".repeat(64);
        let error = stream_to_file(Cursor::new(bytes), &row, &path).unwrap_err();
        assert!(matches!(error, Error::ChecksumMismatch { .. }), "{error:?}");
    }
}
