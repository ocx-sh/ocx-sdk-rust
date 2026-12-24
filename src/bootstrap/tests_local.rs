//! Discovery, acceptance, cache and no-machine-change behaviour, against fake `ocx` binaries (a shell shim on
//! Unix, a compiled executable on Windows). Every test runs without a network connection.

use std::net::TcpListener;
use std::path::PathBuf;

use super::support::TempDir;
use super::support::{
    ContractMap, cache_entry, calls, canonical, env, host_target, link_dir, private_layout, record_source,
    set_modified, write_fake_ocx, write_fake_raw,
};

#[cfg(unix)]
use super::discover::{Stage, discover_with};
use super::{Error, Options, Source, discover};

use super::cache;
use super::ensure::ensure;

fn path_env(dir: &std::path::Path) -> Vec<(&'static str, String)> {
    vec![("PATH", dir.display().to_string())]
}

fn options(pairs: &[(&str, &str)], cache: &TempDir) -> Options {
    Options::new().with_cache_dir(cache.path()).with_environment(env(pairs))
}

/// A cache entry as an install leaves it: the binary and its `source.json`.
fn installed(cache: &TempDir, version: &str, contract: &ContractMap) -> PathBuf {
    let binary = write_fake_ocx(&cache_entry(cache.path(), version), version, contract);
    record_source(&binary);
    private_layout(cache.path());
    binary
}

#[test]
fn discover_prefers_the_pin_over_path_over_the_cache() {
    let (pin_dir, path_dir, cache) = (
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
    );
    let pin = write_fake_ocx(pin_dir.path(), "0.7.0", &ContractMap::matching());
    write_fake_ocx(path_dir.path(), "0.7.1", &ContractMap::matching());
    installed(&cache, "0.7.2", &ContractMap::matching());
    let path = path_dir.path().display().to_string();
    let pin_value = pin.display().to_string();

    let found = discover(&options(&[("OCX_BINARY_PIN", &pin_value), ("PATH", &path)], &cache)).unwrap();
    assert_eq!(found.source(), Source::Pin);
    let found = discover(&options(&[("PATH", &path)], &cache)).unwrap();
    assert_eq!(found.source(), Source::Path);
    let found = discover(&options(&[("PATH", "")], &cache)).unwrap();
    assert_eq!(found.source(), Source::Cache);
    assert_eq!(found.version(), "0.7.2");
}

#[test]
fn discover_tries_cache_entries_newest_version_first() {
    let cache = TempDir::new().unwrap();
    for version in ["0.7.0", "0.7.10", "0.7.2"] {
        installed(&cache, version, &ContractMap::matching());
    }
    let found = discover(&options(&[("PATH", "")], &cache)).unwrap();
    assert_eq!(found.version(), "0.7.10");
}

#[test]
fn discover_returns_an_absolute_path() {
    let cache = TempDir::new().unwrap();
    let pin = installed(&cache, "0.7.0", &ContractMap::matching());
    let found = discover(&options(&[("OCX_BINARY_PIN", pin.to_str().unwrap())], &cache)).unwrap();
    assert!(found.path().is_absolute());
}

#[test]
fn a_pin_ending_in_bat_or_cmd_is_rejected_without_a_spawn() {
    let (dir, cache) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    for name in ["ocx.bat", "ocx.CMD", "ocx.Bat"] {
        let pin = dir.path().join(name);
        std::fs::write(&pin, "echo spawned >> spawned.log\n").unwrap();
        let error = discover(&options(&[("OCX_BINARY_PIN", pin.to_str().unwrap())], &cache)).unwrap_err();
        assert!(matches!(error, Error::PinRejected { .. }), "{name}: {error:?}");
    }
    assert!(!dir.path().join("spawned.log").exists());
}

#[test]
fn a_rejected_pin_returns_at_once_without_looking_further() {
    let (pin_dir, path_dir, cache) = (
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
    );
    let pin = write_fake_ocx(pin_dir.path(), "0.6.0", &ContractMap::matching());
    write_fake_ocx(path_dir.path(), "0.7.0", &ContractMap::matching());
    let path = path_env(path_dir.path())[0].1.clone();
    let opts = options(&[("OCX_BINARY_PIN", pin.to_str().unwrap()), ("PATH", &path)], &cache).with_min_version("0.7.0");
    assert!(matches!(discover(&opts).unwrap_err(), Error::PinRejected { .. }));
    assert!(
        matches!(ensure(&opts).unwrap_err(), Error::PinRejected { .. }),
        "ensure never downloads past a bad pin"
    );
}

#[test]
fn a_rejected_path_candidate_is_skipped_for_the_cache() {
    let (path_dir, cache) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    write_fake_ocx(path_dir.path(), "0.6.0", &ContractMap::matching());
    installed(&cache, "0.7.0", &ContractMap::matching());
    let path = path_env(path_dir.path())[0].1.clone();
    let found = discover(&options(&[("PATH", &path)], &cache).with_min_version("0.7.0")).unwrap();
    assert_eq!(found.source(), Source::Cache);
}

#[test]
fn not_found_lists_each_rejected_candidate_with_its_reason() {
    let (path_dir, cache) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let rejected = write_fake_ocx(path_dir.path(), "0.6.0", &ContractMap::matching());
    let path = path_env(path_dir.path())[0].1.clone();
    let error = discover(&options(&[("PATH", &path)], &cache).with_min_version("0.7.0")).unwrap_err();
    let Error::NotFound { rejected: list } = error else {
        panic!("expected NotFound")
    };
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].0, rejected);
    assert!(
        list[0].1.contains("0.6.0"),
        "the reason names the found version: {}",
        list[0].1
    );
}

#[test]
fn acceptance_compares_the_core_version_and_ignores_pre_release_and_build() {
    let cache = TempDir::new().unwrap();
    let pin = write_fake_ocx(
        cache.path(),
        "0.7.0-canary_20261214191621+build5",
        &ContractMap::matching(),
    );
    let pin = pin.display().to_string();
    let base = [("OCX_BINARY_PIN", pin.as_str())];
    assert!(
        discover(&options(&base, &cache).with_min_version("0.7.0")).is_ok(),
        "a canary meets its release floor"
    );
    assert!(
        discover(&options(&base, &cache).with_version("0.7.0")).is_ok(),
        "an exact request ignores the suffix"
    );
    assert!(discover(&options(&base, &cache).with_version("0.7.1")).is_err());
    assert!(discover(&options(&base, &cache).with_min_version("0.7.1")).is_err());
}

#[test]
fn an_unparsable_version_rejects_the_candidate_with_a_reason() {
    let cache = TempDir::new().unwrap();
    let pin = write_fake_ocx(cache.path(), "not-a-version", &ContractMap::matching());
    let error =
        discover(&options(&[("OCX_BINARY_PIN", pin.to_str().unwrap())], &cache).with_min_version("0.7.0")).unwrap_err();
    let Error::PinRejected { reason, .. } = error else {
        panic!("expected PinRejected")
    };
    assert!(reason.contains("not-a-version"), "{reason}");
}

#[test]
fn a_contract_map_with_extra_entries_is_accepted() {
    let cache = TempDir::new().unwrap();
    let pin = write_fake_ocx(cache.path(), "0.7.0", &ContractMap::matching().with_extra());
    assert!(discover(&options(&[("OCX_BINARY_PIN", pin.to_str().unwrap())], &cache)).is_ok());
}

#[test]
fn a_contract_mismatch_rejects_the_candidate_and_lists_each_mismatch() {
    let cache = TempDir::new().unwrap();
    let skewed = ContractMap::matching()
        .with_errors(99)
        .with_command("version", 99)
        .without_report("VersionData");
    let pin = write_fake_ocx(cache.path(), "0.7.0", &skewed);
    let error = discover(&options(&[("OCX_BINARY_PIN", pin.to_str().unwrap())], &cache)).unwrap_err();
    let Error::PinRejected { reason, .. } = error else {
        panic!("expected PinRejected")
    };
    for needle in ["errors", "version", "VersionData", "missing"] {
        assert!(reason.contains(needle), "the reason lists `{needle}`: {reason}");
    }
}

#[test]
fn a_contract_mismatch_names_subject_expected_and_found() {
    let cache = TempDir::new().unwrap();
    let pin = write_fake_ocx(
        cache.path(),
        "0.7.0",
        &ContractMap::matching().with_command("version", 99),
    );
    let error = discover(&options(&[("OCX_BINARY_PIN", pin.to_str().unwrap())], &cache)).unwrap_err();
    let Error::PinRejected { reason, .. } = error else {
        panic!("expected PinRejected")
    };
    assert!(reason.contains("command `version`: expected 1, found 99"), "{reason}");
}

#[test]
fn a_missing_command_rejects_the_candidate() {
    let cache = TempDir::new().unwrap();
    let mut map = ContractMap::matching();
    map.commands.remove("version");
    let pin = write_fake_ocx(cache.path(), "0.7.0", &map);
    let error = discover(&options(&[("OCX_BINARY_PIN", pin.to_str().unwrap())], &cache)).unwrap_err();
    let Error::PinRejected { reason, .. } = error else {
        panic!("expected PinRejected")
    };
    assert!(
        reason.contains("command `version`: expected 1, found missing"),
        "{reason}"
    );
}

#[test]
fn files_that_are_not_ocx_binaries_are_rejected_with_a_reason() {
    let (dir, cache) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let plain = dir.path().join("plain");
    std::fs::write(&plain, "not a program").unwrap();
    // A program that runs but is not `ocx`: it prints no version document.
    let garbage = dir.path().join(format!("garbage{}", std::env::consts::EXE_SUFFIX));
    write_fake_raw(&garbage, "hello", None, None);
    for pin in [dir.path().to_owned(), dir.path().join("missing"), plain, garbage] {
        let error = discover(&options(&[("OCX_BINARY_PIN", pin.to_str().unwrap())], &cache)).unwrap_err();
        let Error::PinRejected { path, reason, .. } = error else {
            panic!("expected PinRejected for {pin:?}")
        };
        assert_eq!(path, pin);
        assert!(!reason.is_empty());
    }
}

#[test]
fn an_empty_or_relative_path_entry_yields_no_candidate() {
    let cache = TempDir::new().unwrap();
    for path in ["", "bin", ":bin:"] {
        let error = discover(&options(&[("PATH", path)], &cache)).unwrap_err();
        assert!(
            matches!(error, Error::NotFound { rejected } if rejected.is_empty()),
            "{path:?}"
        );
    }
}

#[test]
fn discover_never_opens_a_connection() {
    let (path_dir, cache) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    write_fake_ocx(path_dir.path(), "0.6.0", &ContractMap::matching());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let dist = format!("https://127.0.0.1:{}/dist.json", listener.local_addr().unwrap().port());
    let path = path_env(path_dir.path())[0].1.clone();
    let opts = options(&[("PATH", &path), ("OCX_INSTALL_DIST_URL", &dist)], &cache).with_min_version("0.7.0");
    assert!(matches!(discover(&opts).unwrap_err(), Error::NotFound { .. }));
    assert!(listener.accept().is_err(), "nothing connected to the dist URL");
}

#[test]
fn discover_only_ever_runs_the_version_command_and_writes_nothing() {
    let (shim_dir, cache) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    write_fake_ocx(shim_dir.path(), "0.7.0", &ContractMap::matching());
    let path = path_env(shim_dir.path())[0].1.clone();
    discover(&options(&[("PATH", &path)], &cache)).unwrap();
    assert!(
        calls(shim_dir.path())
            .iter()
            .all(|call| call == "--format=json version")
    );
    assert_eq!(
        std::fs::read_dir(cache.path()).unwrap().count(),
        0,
        "discover writes no cache entry"
    );
}

#[test]
fn into_ocx_reuses_the_handshake_discover_ran() {
    let (shim_dir, cache) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    write_fake_ocx(shim_dir.path(), "0.7.0", &ContractMap::matching());
    let path = path_env(shim_dir.path())[0].1.clone();
    let ocx = discover(&options(&[("PATH", &path)], &cache)).unwrap().into_ocx();
    ocx.handshake().unwrap();
    assert_eq!(calls(shim_dir.path()).len(), 1, "one `ocx version` in total");
}

#[test]
fn a_version_with_a_path_character_is_refused() {
    let cache = TempDir::new().unwrap();
    for version in ["../evil", "0.7.0/x", "0.7.0 ", ""] {
        let result = ensure(&options(&[("PATH", "")], &cache).with_version(version));
        assert!(result.is_err(), "{version:?} must be refused");
    }
    assert_eq!(
        std::fs::read_dir(cache.path()).unwrap().count(),
        0,
        "nothing is written for a refused version"
    );
}

#[test]
fn a_cache_entry_whose_binary_differs_from_source_json_is_dropped() {
    let cache = TempDir::new().unwrap();
    let binary = installed(&cache, "0.7.0", &ContractMap::matching());
    let entry = binary.parent().unwrap().to_owned();
    std::fs::write(
        entry.join("source.json"),
        format!(
            r#"{{"archive_sha256":"{0}","binary_sha256":"{0}","url":"https://example.invalid/a.tar.gz"}}"#,
            "0".repeat(64)
        ),
    )
    .unwrap();
    assert!(matches!(
        discover(&options(&[("PATH", "")], &cache)).unwrap_err(),
        Error::NotFound { .. }
    ));
    assert!(
        !entry.exists(),
        "the mismatched entry was renamed aside, not left in place"
    );
}

#[test]
fn a_symlinked_sdk_directory_is_refused() {
    let (cache, real) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    link_dir(&cache.path().join("ocx-sdk"), real.path());
    assert!(matches!(
        ensure(&options(&[("PATH", "")], &cache)).unwrap_err(),
        Error::Cache { .. }
    ));
}

#[cfg(unix)]
#[test]
fn a_group_or_world_writable_sdk_directory_is_refused() {
    use std::os::unix::fs::PermissionsExt as _;
    let cache = TempDir::new().unwrap();
    let sdk = cache.path().join("ocx-sdk");
    std::fs::create_dir(&sdk).unwrap();
    std::fs::set_permissions(&sdk, std::fs::Permissions::from_mode(0o770)).unwrap();
    assert!(matches!(
        ensure(&options(&[("PATH", "")], &cache)).unwrap_err(),
        Error::Cache { .. }
    ));
}

/// Replaces the binary of a cache entry with one that writes `marker` when run and still answers the handshake,
/// then records its real hash, so only the trust checks stand between it and an execution.
fn plant_marker(binary: &std::path::Path, marker: &std::path::Path) {
    let document = super::support::version_document("0.7.0", &ContractMap::matching());
    write_fake_raw(binary, &document, None, Some(marker));
    record_source(binary);
}

#[cfg(unix)]
fn chmod(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_planted_binary_is_run_only_when_the_cache_directories_are_trusted() {
    // The control: a private cache is read and the planted binary runs, so the marker proves what it proves below.
    let (cache, out) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let marker = out.path().join("ran");
    plant_marker(&installed(&cache, "0.7.0", &ContractMap::matching()), &marker);
    discover(&options(&[("PATH", "")], &cache)).unwrap();
    assert!(marker.exists(), "the control run executes the binary");

    for (untrusted, mode) in [
        ("", 0o777),
        ("", 0o707),
        ("ocx-sdk", 0o770),
        ("ocx-sdk", 0o707),
        ("ocx-sdk/v1", 0o770),
        ("ocx-sdk/v1", 0o777),
    ] {
        let (cache, out) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        let marker = out.path().join("ran");
        plant_marker(&installed(&cache, "0.7.0", &ContractMap::matching()), &marker);
        chmod(&cache.path().join(untrusted), mode);
        let error = discover(&options(&[("PATH", "")], &cache)).unwrap_err();
        assert!(
            matches!(&error, Error::NotFound { rejected } if rejected.is_empty()),
            "{untrusted} {mode:o}: the cache is skipped without a candidate: {error:?}"
        );
        let error = ensure(&options(&[("PATH", "")], &cache)).unwrap_err();
        assert!(matches!(error, Error::Cache { .. }), "{untrusted} {mode:o}: {error:?}");
        assert!(!marker.exists(), "{untrusted} {mode:o}: the planted binary never ran");
        chmod(&cache.path().join(untrusted), 0o700);
    }
}

/// Replaces `<root>/ocx-sdk` by a symbolic link to the real directory, as a user who can write to the root could.
#[cfg(unix)]
fn swap_sdk_for_a_link(root: &std::path::Path) {
    let sdk = root.join("ocx-sdk");
    std::fs::rename(&sdk, root.join("moved")).unwrap();
    link_dir(&sdk, &root.join("moved"));
}

#[cfg(unix)]
#[test]
fn a_cache_directory_swapped_before_a_candidate_is_checked_is_skipped_and_nothing_runs() {
    let (cache, out) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let marker = out.path().join("ran");
    plant_marker(&installed(&cache, "0.7.0", &ContractMap::matching()), &marker);
    let swapped = std::cell::Cell::new(false);
    let at = |stage| {
        if stage == Stage::BeforeRecheck && !swapped.replace(true) {
            swap_sdk_for_a_link(cache.path());
        }
    };
    let error = discover_with(&options(&[("PATH", "")], &cache), &at).unwrap_err();
    assert!(
        matches!(&error, Error::NotFound { rejected } if rejected.is_empty()),
        "the cache is skipped without a candidate: {error:?}"
    );
    assert!(swapped.get() && !marker.exists(), "the planted binary never ran");
}

#[cfg(unix)]
#[test]
fn a_cache_directory_swapped_during_the_handshake_is_skipped_and_the_binary_is_not_returned() {
    let cache = TempDir::new().unwrap();
    installed(&cache, "0.7.0", &ContractMap::matching());
    let swapped = std::cell::Cell::new(false);
    let at = |stage| {
        if stage == Stage::Handshake && !swapped.replace(true) {
            swap_sdk_for_a_link(cache.path());
        }
    };
    let error = discover_with(&options(&[("PATH", "")], &cache), &at).unwrap_err();
    assert!(
        matches!(&error, Error::NotFound { rejected } if rejected.is_empty()),
        "{error:?}"
    );
    assert!(swapped.get());
}

#[cfg(unix)]
#[test]
fn a_sticky_world_writable_cache_root_is_read() {
    let (cache, out) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let marker = out.path().join("ran");
    plant_marker(&installed(&cache, "0.7.0", &ContractMap::matching()), &marker);
    chmod(cache.path(), 0o1777);
    discover(&options(&[("PATH", "")], &cache)).unwrap();
    assert!(marker.exists(), "a sticky root such as /tmp is trusted");
    chmod(cache.path(), 0o700);
}

/// Every file below `directory` with its bytes, and every directory, keyed by relative path; the fake's call log is left out.
fn snapshot(directory: &std::path::Path) -> std::collections::BTreeMap<PathBuf, Option<Vec<u8>>> {
    fn walk(
        base: &std::path::Path,
        at: &std::path::Path,
        into: &mut std::collections::BTreeMap<PathBuf, Option<Vec<u8>>>,
    ) {
        for entry in std::fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(base).unwrap().to_path_buf();
            // The fake `ocx` appends every call it gets to this log; it is the one file a run is meant to touch.
            if path.file_name().is_some_and(|name| name == "calls.log") {
                continue;
            }
            if path.is_dir() {
                into.insert(relative, None);
                walk(base, &path, into);
            } else {
                into.insert(relative, Some(std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut found = std::collections::BTreeMap::new();
    walk(directory, directory, &mut found);
    found
}

#[test]
fn discover_leaves_a_valid_cache_unchanged() {
    let cache = TempDir::new().unwrap();
    let binary = installed(&cache, "0.7.0", &ContractMap::matching());
    let before = snapshot(cache.path());
    assert!(before.contains_key(binary.strip_prefix(cache.path()).unwrap()));
    let found = discover(&options(&[("PATH", "")], &cache)).unwrap();
    assert_eq!(found.source(), Source::Cache);
    assert!(snapshot(cache.path()) == before, "a file changed or was left behind");
}

#[test]
fn a_symlinked_cache_directory_is_skipped_on_the_read_path() {
    let (cache, real) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let marker = real.path().join("ran");
    let binary = installed(&cache, "0.7.0", &ContractMap::matching());
    plant_marker(&binary, &marker);
    let moved = real.path().join("moved");
    std::fs::rename(cache.path().join("ocx-sdk"), &moved).unwrap();
    link_dir(&cache.path().join("ocx-sdk"), &moved);
    let error = discover(&options(&[("PATH", "")], &cache)).unwrap_err();
    assert!(matches!(error, Error::NotFound { .. }), "{error:?}");
    assert!(!marker.exists());
}

#[test]
fn a_cache_entry_without_source_json_is_not_adopted() {
    let (cache, out) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let marker = out.path().join("ran");
    let binary = installed(&cache, "0.7.0", &ContractMap::matching());
    plant_marker(&binary, &marker);
    let entry = binary.parent().unwrap().to_owned();
    std::fs::remove_file(entry.join("source.json")).unwrap();
    let error = discover(&options(&[("PATH", "")], &cache)).unwrap_err();
    assert!(matches!(error, Error::NotFound { .. }), "{error:?}");
    assert!(!marker.exists(), "an entry that claims nothing is not run");
    assert!(!entry.exists(), "it was renamed aside");
}

#[test]
fn ensure_sweeps_leftover_staging_older_than_an_hour_and_keeps_younger_ones() {
    let (cache, outside) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let path_dir = TempDir::new().unwrap();
    write_fake_ocx(path_dir.path(), "0.7.0", &ContractMap::matching());
    let versions = cache.path().join("ocx-sdk/v1");
    std::fs::create_dir_all(&versions).unwrap();
    private_layout(cache.path());
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 60 * 60);
    std::fs::write(outside.path().join("keep"), "x").unwrap();
    for name in [".tmp-old", ".trash-old"] {
        let dir = versions.join(name);
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("file"), "x").unwrap();
        // A link inside a leftover is removed as a link; its target is not followed.
        link_dir(&dir.join("link"), outside.path());
        set_modified(&dir, old);
    }
    std::fs::create_dir(versions.join(".tmp-young")).unwrap();
    std::fs::create_dir(versions.join("0.1.0")).unwrap();
    set_modified(&versions.join("0.1.0"), old);
    let found = ensure(&options(&[("PATH", path_dir.path().to_str().unwrap())], &cache)).unwrap();
    assert_eq!(found.source(), Source::Path);
    let mut left: Vec<String> = std::fs::read_dir(&versions)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(left, [".tmp-young", "0.1.0"], "only old `.tmp-` and `.trash-` names go");
    assert!(outside.path().join("keep").exists(), "a link was never followed");
}

#[test]
fn the_tested_version_agrees_with_the_manifest_and_the_tool_pin() {
    let read = |name: &str| -> toml::Table {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(name);
        std::fs::read_to_string(path).unwrap().parse().unwrap()
    };
    let cargo = read("Cargo.toml");
    let tested = cargo["package"]["metadata"]["ocx-sdk"]["tested-ocx"].as_str().unwrap();
    assert_eq!(tested, super::TESTED_OCX, "`tested-ocx` in Cargo.toml and `TESTED_OCX`");
    let pin = read("ocx.toml")["group"]["test"]["tools"]["ocx"]
        .as_str()
        .unwrap()
        .to_owned();
    let core = pin.rsplit(':').next().unwrap().split(['-', '_']).next().unwrap();
    assert_eq!(core, tested, "the `ocx` pin in ocx.toml: {pin}");
}

#[test]
fn the_target_directory_name_is_the_release_target() {
    let cache = TempDir::new().unwrap();
    let binary = installed(&cache, "0.7.0", &ContractMap::matching());
    assert!(binary.to_string_lossy().contains(host_target()));
    let found = discover(&options(&[("PATH", "")], &cache)).unwrap();
    assert_eq!(found.path(), canonical(&binary));
}

#[test]
fn bootstrap_errors_name_the_path_or_url_and_chain_their_cause() {
    use std::error::Error as _;
    let error = Error::Io {
        path: PathBuf::from("/cache/x"),
        source: std::io::Error::other("disk full"),
    };
    assert!(error.to_string().contains("/cache/x"));
    assert!(error.source().is_some());
    let error = Error::NotHttps {
        url: "http://example.invalid/dist.json".to_owned(),
    };
    assert!(error.to_string().contains("http://example.invalid/dist.json"));
}

#[test]
fn ensure_returns_a_discovered_binary_without_a_connection() {
    let (path_dir, cache) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    write_fake_ocx(path_dir.path(), "0.7.0", &ContractMap::matching());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let dist = format!("https://127.0.0.1:{}/dist.json", listener.local_addr().unwrap().port());
    let path = path_env(path_dir.path())[0].1.clone();
    let found = ensure(&options(&[("PATH", &path), ("OCX_INSTALL_DIST_URL", &dist)], &cache)).unwrap();
    assert_eq!(found.source(), Source::Path);
    assert!(listener.accept().is_err(), "a discovered binary needs no download");
}

#[test]
fn the_download_version_is_the_explicit_one_then_the_channel_then_the_tested_one() {
    use super::ensure::{Wanted, wanted};
    use super::seam::{LATEST, LATEST_NEXT};
    use super::{Channel, TESTED_OCX};

    let plain = Options::new().with_environment(env(&[]));
    assert_eq!(wanted(&plain), Wanted::Tested);
    assert_eq!(wanted(&plain).selector(), TESTED_OCX);

    let channel = plain.clone().with_channel(Channel::Stable);
    assert_eq!(wanted(&channel), Wanted::Latest(Channel::Stable));
    assert_eq!(wanted(&channel).selector(), LATEST);
    assert_eq!(
        wanted(&plain.clone().with_channel(Channel::Next)).selector(),
        LATEST_NEXT
    );

    let exact = channel.with_version("0.6.1");
    assert_eq!(wanted(&exact), Wanted::Exact("0.6.1".to_owned()));
    assert_eq!(
        wanted(&exact).selector(),
        "0.6.1",
        "an explicit version beats the channel"
    );

    let from_variable = Options::new().with_environment(env(&[("OCX_INSTALL_VERSION", "0.5.0")]));
    assert_eq!(wanted(&from_variable), Wanted::Exact("0.5.0".to_owned()));
    assert_eq!(
        wanted(&from_variable.with_version("0.5.1")),
        Wanted::Exact("0.5.1".to_owned()),
        "the setter beats the variable"
    );
}

#[test]
fn the_ca_bundle_reaches_the_child_unless_the_caller_set_one() {
    use super::ensure::hand_off_ca;
    let (shim_dir, cache) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    write_fake_ocx(shim_dir.path(), "0.7.0", &ContractMap::matching());
    let path = path_env(shim_dir.path())[0].1.clone();
    let plain = options(&[("PATH", &path)], &cache);
    let bundle = || Some(std::env::temp_dir().join("trust-ca.pem").into_os_string());
    let child = |found: super::Found| format!("{:?}", found.into_ocx());

    let found = discover(&plain).unwrap();
    let shown = child(hand_off_ca(found.clone(), &plain, bundle()));
    assert!(
        shown.contains("OCX_EXTRA_CA_CERTS") && shown.contains("trust-ca.pem"),
        "{shown}"
    );
    assert!(!child(hand_off_ca(found.clone(), &plain, None)).contains("OCX_EXTRA_CA_CERTS"));

    let own = options(&[("PATH", &path), ("OCX_EXTRA_CA_CERTS", "/mine.pem")], &cache);
    assert!(
        !child(hand_off_ca(found, &own, bundle())).contains("trust-ca.pem"),
        "the caller's variable is never replaced"
    );
}

#[test]
fn a_relative_ca_bundle_is_made_absolute_for_the_child() {
    let (shim_dir, cache) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    write_fake_ocx(shim_dir.path(), "0.7.0", &ContractMap::matching());
    let path = path_env(shim_dir.path())[0].1.clone();
    let found = discover(&options(&[("PATH", &path)], &cache)).unwrap();
    let shown = format!(
        "{:?}",
        found.with_extra_ca_certs(std::ffi::OsString::from("ca.pem")).into_ocx()
    );
    // `Debug` escapes backslashes, so the expected path is quoted the same way.
    let absolute = format!("{:?}", std::env::current_dir().unwrap().join("ca.pem"));
    assert!(shown.contains(absolute.trim_matches('"')), "{shown}");
}

#[test]
fn every_bootstrap_error_names_its_url_or_path_and_a_next_action() {
    let path = || PathBuf::from("/cache/ocx");
    let io = || std::io::Error::other("disk full");
    let cases: Vec<(Error, &[&str])> = vec![
        (
            Error::NotFound {
                rejected: vec![(path(), "version 0.6.0 is below the minimum 0.7.0".to_owned())],
            },
            &["/cache/ocx", "0.6.0 is below", "bootstrap::ensure"],
        ),
        (
            Error::NotFound { rejected: Vec::new() },
            &["OCX_BINARY_PIN", "PATH", "bootstrap::ensure"],
        ),
        (
            Error::PinRejected {
                path: path(),
                reason: "not a file".to_owned(),
                source: None,
            },
            &["/cache/ocx", "not a file", "unset OCX_BINARY_PIN"],
        ),
        (
            Error::Incompatible {
                path: path(),
                reason: "its contract differs".to_owned(),
                source: None,
            },
            &["/cache/ocx", "its contract differs", "install an ocx"],
        ),
        (
            Error::NotHttps {
                url: "http://x.invalid/d.json".to_owned(),
            },
            &["http://x.invalid/d.json", "use an https URL"],
        ),
        (
            Error::Network {
                url: "https://x.invalid/d.json".to_owned(),
                source: Box::new(io()),
            },
            &["https://x.invalid/d.json", "disk full", "HTTPS_PROXY", "with_ca_bundle"],
        ),
        (
            Error::Proxy {
                variable: "HTTPS_PROXY".to_owned(),
                reason: "unsupported scheme `socks5`".to_owned(),
            },
            &["HTTPS_PROXY", "socks5", "unset HTTPS_PROXY"],
        ),
        (
            Error::Http {
                url: "https://x.invalid/d.json".to_owned(),
                status: 503,
            },
            &["https://x.invalid/d.json", "503", "with_dist_url"],
        ),
        (
            Error::Manifest {
                url: "https://x.invalid/d.json".to_owned(),
                reason: "not JSON".to_owned(),
            },
            &["https://x.invalid/d.json", "not JSON", "with_dist_url"],
        ),
        (
            Error::NoRelease {
                version: "9.9.9".to_owned(),
                target: "x86_64-unknown-linux-gnu".to_owned(),
            },
            &["9.9.9", "x86_64-unknown-linux-gnu", "with_version"],
        ),
        (
            Error::ChecksumMismatch {
                url: "https://x.invalid/ocx.tar.gz".to_owned(),
                expected: "aa".to_owned(),
                found: "bb".to_owned(),
            },
            &["https://x.invalid/ocx.tar.gz", "aa", "bb", "nothing was installed"],
        ),
        (
            Error::TooLarge {
                what: "the archive".to_owned(),
                limit: 1024,
            },
            &["the archive", "1024 bytes"],
        ),
        (
            Error::UnsupportedPlatform {
                os: "freebsd".to_owned(),
                arch: "x86_64".to_owned(),
            },
            &["freebsd", "x86_64", "OCX_BINARY_PIN"],
        ),
        (
            Error::UnsupportedArchive {
                filename: "ocx.7z".to_owned(),
            },
            &["ocx.7z", ".tar.gz", ".zip"],
        ),
        (
            Error::Archive {
                reason: "no ocx entry".to_owned(),
                source: Some(io()),
            },
            &["no ocx entry", "disk full"],
        ),
        (
            Error::Cache {
                path: path(),
                reason: "it is a symbolic link".to_owned(),
            },
            &["/cache/ocx", "symbolic link", "with_cache_dir"],
        ),
        (
            Error::Cache {
                path: PathBuf::new(),
                reason: "no cache directory is known".to_owned(),
            },
            &["no cache directory is known"],
        ),
        (
            Error::Io {
                path: path(),
                source: io(),
            },
            &["/cache/ocx", "disk full"],
        ),
    ];
    for (error, needles) in cases {
        let text = error.to_string();
        for needle in needles {
            assert!(text.contains(needle), "`{needle}` missing from: {text}");
        }
    }
}

#[test]
fn bootstrap_errors_chain_the_cause_that_made_them() {
    use std::error::Error as _;
    let io = || std::io::Error::other("disk full");
    let chained = [
        Error::Io {
            path: PathBuf::from("/x"),
            source: io(),
        },
        Error::Network {
            url: "https://x.invalid".to_owned(),
            source: Box::new(io()),
        },
        Error::Archive {
            reason: "bad".to_owned(),
            source: Some(io()),
        },
        Error::Incompatible {
            path: PathBuf::from("/x"),
            reason: "bad".to_owned(),
            source: Some(crate::Error::BinaryNotFound),
        },
    ];
    for error in chained {
        assert!(error.source().is_some(), "{error:?}");
    }
    let bare = [
        Error::Archive {
            reason: "bad".to_owned(),
            source: None,
        },
        Error::Incompatible {
            path: PathBuf::from("/x"),
            reason: "bad".to_owned(),
            source: None,
        },
        Error::NotHttps {
            url: "http://x".to_owned(),
        },
        Error::Cache {
            path: PathBuf::from("/x"),
            reason: "bad".to_owned(),
        },
    ];
    for error in bare {
        assert!(error.source().is_none(), "{error:?}");
    }
    let source = Error::Network {
        url: "https://x.invalid".to_owned(),
        source: Box::new(io()),
    };
    assert_eq!(source.source().unwrap().to_string(), "disk full");
}

mod options_and_version {
    use std::ffi::OsString;

    use super::super::options::DEFAULT_DIST_URL;
    use super::super::target::{canonical, host, target_for};
    use super::super::version::parse_core;
    use super::super::{Channel, Error, Options};
    use super::{env, host_target};

    fn with_env(pairs: &[(&str, &str)]) -> Options {
        Options::new().with_environment(env(pairs))
    }

    #[test]
    fn every_value_defaults_when_nothing_is_set() {
        let options = with_env(&[]);
        assert_eq!(options.dist_url(), DEFAULT_DIST_URL);
        assert_eq!(options.dist_url(), "https://setup.ocx.sh/dist.json");
        assert_eq!(options.version(), None);
        assert_eq!(options.mirror_url(), None);
        assert_eq!(options.ca_bundle(), None);
        assert_eq!(options.channel(), None);
        assert_eq!(options.min_version(), None);
        assert_eq!(options.cache_dir(), None);
        assert!(!options.force());
    }

    #[test]
    fn each_knob_resolves_from_its_variable() {
        let options = with_env(&[
            ("OCX_INSTALL_VERSION", "0.7.1"),
            ("OCX_INSTALL_DIST_URL", "https://dist.example/d.json"),
            ("OCX_INSTALL_MIRROR_URL", "https://mirror.example"),
            ("OCX_INSTALL_CA_BUNDLE", "/etc/ca.pem"),
            ("OCX_INSTALL_FORCE", "1"),
        ]);
        assert_eq!(options.version().as_deref(), Some("0.7.1"));
        assert_eq!(options.dist_url(), "https://dist.example/d.json");
        assert_eq!(options.mirror_url().as_deref(), Some("https://mirror.example"));
        assert_eq!(options.ca_bundle(), Some(OsString::from("/etc/ca.pem")));
        assert!(options.force());
    }

    #[test]
    fn an_explicit_setter_beats_its_variable() {
        let options = with_env(&[
            ("OCX_INSTALL_VERSION", "0.7.1"),
            ("OCX_INSTALL_DIST_URL", "https://env.example/d.json"),
            ("OCX_INSTALL_MIRROR_URL", "https://env.example"),
            ("OCX_INSTALL_CA_BUNDLE", "/env.pem"),
            ("OCX_INSTALL_FORCE", "1"),
        ])
        .with_version("0.8.0")
        .with_dist_url("https://set.example/d.json")
        .with_mirror_url("https://set.example")
        .with_ca_bundle("/set.pem")
        .with_force(false);
        assert_eq!(options.version().as_deref(), Some("0.8.0"));
        assert_eq!(options.dist_url(), "https://set.example/d.json");
        assert_eq!(options.mirror_url().as_deref(), Some("https://set.example"));
        assert_eq!(options.ca_bundle(), Some(OsString::from("/set.pem")));
        assert!(!options.force(), "an explicit `false` beats a truthy variable");
    }

    #[test]
    fn the_setters_without_a_variable_are_kept() {
        let options = with_env(&[])
            .with_channel(Channel::Next)
            .with_min_version("0.7.0")
            .with_cache_dir("/cache")
            .with_force(true);
        assert_eq!(options.channel(), Some(Channel::Next));
        assert_eq!(options.min_version(), Some("0.7.0"));
        assert_eq!(options.cache_dir(), Some(std::path::Path::new("/cache")));
        assert!(options.force());
    }

    #[test]
    fn an_empty_variable_is_unset() {
        let options = with_env(&[
            ("OCX_INSTALL_VERSION", ""),
            ("OCX_INSTALL_DIST_URL", ""),
            ("OCX_INSTALL_MIRROR_URL", ""),
            ("OCX_INSTALL_CA_BUNDLE", ""),
        ]);
        assert_eq!(options.version(), None);
        assert_eq!(options.dist_url(), DEFAULT_DIST_URL);
        assert_eq!(options.mirror_url(), None);
        assert_eq!(options.ca_bundle(), None);
    }

    #[test]
    fn the_force_variable_uses_the_installer_truthy_set() {
        for truthy in ["1", "true", "yes", "TRUE", "YES", "True", "Yes"] {
            assert!(with_env(&[("OCX_INSTALL_FORCE", truthy)]).force(), "{truthy}");
        }
        for falsy in ["0", "false", "no", "", "on", "tRuE"] {
            assert!(!with_env(&[("OCX_INSTALL_FORCE", falsy)]).force(), "{falsy:?}");
        }
    }

    #[test]
    fn the_snapshot_is_read_instead_of_the_process_environment() {
        // `PATH` is set in every test process; an empty snapshot must not see it.
        assert_eq!(with_env(&[]).variable("PATH"), None);
        assert_eq!(
            with_env(&[("A", "1"), ("A", "2")]).variable("A"),
            Some(OsString::from("2"))
        );
        assert_eq!(with_env(&[("A", "1")]).environment(), env(&[("A", "1")]));
        // Windows spells the variable `Path`.
        assert!(
            Options::new()
                .environment()
                .iter()
                .any(|(key, _)| key.eq_ignore_ascii_case("PATH"))
        );
    }

    #[test]
    fn the_ignored_variables_are_accepted_and_change_nothing() {
        let fixture = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/www-setup-knobs.toml"
        ))
        .unwrap();
        let knobs: toml::Table = fixture.parse().unwrap();
        let ignored: Vec<&str> = knobs["knob"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|knob| knob["class"].as_str() == Some("ignored"))
            .map(|knob| knob["name"].as_str().unwrap())
            .collect();
        assert!(ignored.contains(&"OCX_INSTALL_QUIET"), "{ignored:?}");
        let pairs: Vec<(&str, &str)> = ignored.iter().map(|name| (*name, "1")).collect();
        let (plain, noisy) = (with_env(&[]), with_env(&pairs));
        assert_eq!(noisy.dist_url(), plain.dist_url());
        assert_eq!(noisy.version(), plain.version());
        assert_eq!(noisy.mirror_url(), plain.mirror_url());
        assert_eq!(noisy.ca_bundle(), plain.ca_bundle());
        assert_eq!(noisy.force(), plain.force());
    }

    #[test]
    fn the_core_version_ignores_pre_release_and_build() {
        assert_eq!(parse_core("0.7.0"), Some((0, 7, 0)));
        assert_eq!(parse_core("0.7.0-canary_20261214191621"), Some((0, 7, 0)));
        assert_eq!(parse_core("0.7.0+build5"), Some((0, 7, 0)));
        assert_eq!(parse_core("0.7.0-rc.1+build.5"), Some((0, 7, 0)));
        assert_eq!(parse_core("1.2.3"), parse_core("1.2.3-9.9.9"));
    }

    #[test]
    fn versions_compare_numerically_per_component() {
        assert!(parse_core("0.7.10") > parse_core("0.7.2"));
        assert!(parse_core("0.10.0") > parse_core("0.9.9"));
        assert!(parse_core("1.0.0") > parse_core("0.99.99"));
        assert!(
            parse_core("0.7.0-canary") >= parse_core("0.7.0"),
            "a canary meets its release floor"
        );
        assert!(parse_core("0.6.9+x") < parse_core("0.7.0"));
    }

    #[test]
    fn a_version_that_is_not_three_numbers_does_not_parse() {
        for bad in [
            "",
            "not-a-version",
            "0.7",
            "0.7.",
            "0..7",
            "0.7.0.1",
            "v0.7.0",
            "+0.7.0",
            "0.+7.0",
            "0.7.x",
            "-1.0.0",
            "0.7.0 ",
            " 0.7.0",
            "99999999999999999999.0.0",
        ] {
            assert_eq!(parse_core(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_host_target_matches_the_release_target_name() {
        assert_eq!(host().unwrap(), host_target());
    }

    #[test]
    fn the_target_map_names_every_release_target_and_refuses_the_rest() {
        let map = [
            ("linux", "x86_64", "x86_64-unknown-linux-gnu"),
            ("linux", "aarch64", "aarch64-unknown-linux-gnu"),
            ("macos", "x86_64", "x86_64-apple-darwin"),
            ("macos", "aarch64", "aarch64-apple-darwin"),
            ("windows", "x86_64", "x86_64-pc-windows-msvc"),
            ("windows", "aarch64", "aarch64-pc-windows-msvc"),
        ];
        for (os, arch, target) in map {
            assert_eq!(target_for(os, arch).unwrap(), target);
        }
        for (os, arch) in [("freebsd", "x86_64"), ("linux", "riscv64"), ("windows", "x86")] {
            assert!(
                matches!(target_for(os, arch), Err(Error::UnsupportedPlatform { os: o, arch: a }) if o == os && a == arch),
                "{os} {arch}"
            );
        }
    }

    #[test]
    fn msvc_stands_in_for_gnullvm() {
        assert_eq!(canonical("x86_64-pc-windows-gnullvm"), "x86_64-pc-windows-msvc");
        assert_eq!(canonical("aarch64-pc-windows-gnullvm"), "aarch64-pc-windows-msvc");
        assert_eq!(canonical("x86_64-pc-windows-msvc"), "x86_64-pc-windows-msvc");
        assert_eq!(canonical("x86_64-unknown-linux-gnu"), "x86_64-unknown-linux-gnu");
    }
}

mod cache_install {
    use std::cell::Cell;
    use std::io;
    use std::path::{Path, PathBuf};

    use crate::bootstrap::support::TempDir;

    use super::cache::{Cache, Hooks, Install, Installed, default_root, real_rename};
    #[cfg(unix)]
    use super::cache::{check_directory, check_root, probe_uid};
    use super::{Error, Options};
    use crate::bootstrap::support::{
        ContractMap, canonical, env, exe_name, host_target, link_dir, record_source, set_modified, write_fake_at,
    };

    fn cache_at(root: &Path) -> Cache {
        Cache::resolve(&Options::new().with_cache_dir(root).with_environment(env(&[]))).unwrap()
    }

    fn request(version: &str, force: bool) -> Install<'_> {
        Install {
            version,
            target: host_target(),
            archive_sha256: "ab",
            url: "https://example.invalid/ocx.tar.gz",
            force,
            in_place_when_blocked: false,
        }
    }

    /// Writes a fake that answers the handshake with `version`, like the extractor writes the real binary.
    fn shim(version: &'static str) -> impl FnOnce(&Path) -> Result<(), Error> {
        move |destination| {
            write_fake_at(destination, version, &ContractMap::matching(), None);
            Ok(())
        }
    }

    fn handshake(binary: &Path) -> Result<(), crate::Error> {
        crate::Ocx::new(binary)?.handshake().map(drop)
    }

    fn install(cache: &Cache, request: &Install<'_>, version: &'static str) -> Result<Installed, Error> {
        cache.install(
            request,
            shim(version),
            &Hooks {
                spawn: &handshake,
                rename: &real_rename,
            },
        )
    }

    fn names(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn versions(root: &Path) -> PathBuf {
        root.join("ocx-sdk").join("v1")
    }

    #[test]
    fn the_default_root_is_the_per_os_cache_directory() {
        // A path that is absolute on the host: Windows needs a drive for it.
        let abs = |path: &str| {
            if cfg!(windows) {
                format!("C:{path}")
            } else {
                path.to_owned()
            }
        };
        let vars = |pairs: &[(&str, &str)]| {
            let pairs: Vec<(String, std::ffi::OsString)> = pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), std::ffi::OsString::from(abs(value))))
                .collect();
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| key == name)
                    .map(|(_, value)| value.clone())
            }
        };
        let home = &[("HOME", "/home/me")][..];
        assert_eq!(
            default_root("linux", vars(home)),
            Some(PathBuf::from(abs("/home/me/.cache")))
        );
        assert_eq!(
            default_root("linux", vars(&[("HOME", "/home/me"), ("XDG_CACHE_HOME", "/xdg")])),
            Some(PathBuf::from(abs("/xdg")))
        );
        let relative = |name: &str| {
            Some(std::ffi::OsString::from(match name {
                "XDG_CACHE_HOME" => "relative".to_owned(),
                _ => abs("/home/me"),
            }))
        };
        assert_eq!(
            default_root("linux", relative),
            Some(PathBuf::from(abs("/home/me/.cache"))),
            "a relative XDG_CACHE_HOME is ignored"
        );
        assert_eq!(
            default_root("macos", vars(home)),
            Some(PathBuf::from(abs("/home/me/Library/Caches")))
        );
        assert_eq!(
            default_root("windows", vars(&[("LOCALAPPDATA", "/c/Local"), ("HOME", "/home/me")])),
            Some(PathBuf::from(abs("/c/Local")))
        );
        assert_eq!(default_root("linux", vars(&[])), None);
        assert_eq!(default_root("windows", vars(home)), None);
    }

    #[test]
    fn no_known_root_is_a_cache_error() {
        let options = Options::new().with_environment(env(&[]));
        if default_root(std::env::consts::OS, |_| None).is_none() {
            assert!(matches!(Cache::resolve(&options), Err(Error::Cache { .. })));
        }
        let dir = TempDir::new().unwrap();
        assert!(Cache::resolve(&options.with_cache_dir(dir.path())).is_ok());
    }

    #[test]
    fn resolving_touches_nothing() {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("cache");
        cache_at(&root);
        assert!(!root.exists());
    }

    #[test]
    fn a_version_outside_the_charset_is_refused_before_anything_is_written() {
        let dir = TempDir::new().unwrap();
        let cache = cache_at(dir.path());
        for bad in [
            "", "..", ".", "../evil", "0.7.0/x", "0.7.0\\x", "0.7.0 ", ".tmp-x", "0.7_0", "0.7.0\n", "\u{e9}",
        ] {
            assert!(
                matches!(cache.entry(bad, host_target()), Err(Error::Cache { .. })),
                "{bad:?}"
            );
            assert!(matches!(
                install(&cache, &request(bad, false), "0.7.0"),
                Err(Error::Cache { .. })
            ));
        }
        for good in ["0.7.0", "0.7.0-rc.1+build5", "10.0.0"] {
            assert!(cache.entry(good, host_target()).is_ok(), "{good}");
        }
        assert!(names(dir.path()).is_empty(), "a refused version creates nothing");
    }

    #[test]
    fn a_symlinked_root_is_accepted_and_the_cache_lands_in_the_link_target() {
        let (real, holder) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        let link = holder.path().join("cache");
        link_dir(&link, real.path());
        let installed = install(&cache_at(&link), &request("0.7.0", false), "0.7.0").unwrap();
        assert!(installed.binary.is_file());
        assert_eq!(names(real.path()), ["ocx-sdk"]);
        assert!(real.path().join("ocx-sdk/v1/0.7.0").join(host_target()).is_dir());
        assert_eq!(names(holder.path()), ["cache"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_root_symlink_is_a_cache_error_naming_the_root() {
        let holder = TempDir::new().unwrap();
        let link = holder.path().join("cache");
        std::os::unix::fs::symlink(holder.path().join("gone"), &link).unwrap();
        let error = install(&cache_at(&link), &request("0.7.0", false), "0.7.0").unwrap_err();
        assert!(
            matches!(&error, Error::Cache { path, .. } if *path == link),
            "{error:?}"
        );
        assert!(error.to_string().contains("symbolic link"), "{error}");
        assert_eq!(
            names(holder.path()),
            ["cache"],
            "nothing is created behind a dangling link"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_root_to_a_file_is_a_cache_error() {
        let holder = TempDir::new().unwrap();
        let (file, link) = (holder.path().join("file"), holder.path().join("cache"));
        std::fs::write(&file, b"x").unwrap();
        std::os::unix::fs::symlink(&file, &link).unwrap();
        let error = install(&cache_at(&link), &request("0.7.0", false), "0.7.0").unwrap_err();
        assert!(matches!(error, Error::Cache { .. }), "{error:?}");
    }

    #[test]
    fn a_symlinked_layout_directory_is_refused() {
        let (root, elsewhere) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        link_dir(&root.path().join("ocx-sdk"), elsewhere.path());
        let error = install(&cache_at(root.path()), &request("0.7.0", false), "0.7.0").unwrap_err();
        assert!(matches!(error, Error::Cache { .. }), "{error:?}");
        assert!(names(elsewhere.path()).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_world_writable_root_without_the_sticky_bit_is_refused_and_the_other_modes_are_accepted() {
        use std::os::unix::fs::PermissionsExt as _;
        for mode in [0o777, 0o707] {
            let root = TempDir::new().unwrap();
            std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(mode)).unwrap();
            let error = install(&cache_at(root.path()), &request("0.7.0", false), "0.7.0").unwrap_err();
            assert!(matches!(error, Error::Cache { .. }), "{mode:o}: {error:?}");
            assert!(error.to_string().contains("with_cache_dir"), "{error}");
            assert!(
                names(root.path()).is_empty(),
                "{mode:o}: nothing is created in a refused root"
            );
            std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        // A caller-owned group-writable root is `~/.cache` with user-private groups and umask 002.
        for mode in [0o775, 0o770, 0o1777, 0o1775, 0o755, 0o700] {
            let root = TempDir::new().unwrap();
            std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(mode)).unwrap();
            let installed = install(&cache_at(root.path()), &request("0.7.0", false), "0.7.0").unwrap();
            assert!(installed.binary.is_file(), "{mode:o}");
            let sdk = std::fs::metadata(root.path().join("ocx-sdk")).unwrap();
            assert_eq!(
                sdk.permissions().mode() & 0o777,
                0o700,
                "the SDK's own directory stays private"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_root_refused_for_its_owner_is_left_as_it_was_found() {
        use std::os::unix::fs::MetadataExt as _;
        let root = TempDir::new().unwrap();
        if std::fs::metadata(root.path()).unwrap().uid() == 0 {
            // Root's own directories are accepted whoever the caller is believed to be.
            return;
        }
        let other_user = |uid: u32| uid.wrapping_add(1);
        let error = cache_at(root.path()).prepare_as(&other_user).unwrap_err();
        assert!(error.to_string().contains("another user"), "{error}");
        assert!(names(root.path()).is_empty(), "nothing is left in a refused root");
        // A directory that was already there is not this call's to remove.
        private_dir(root.path());
        cache_at(root.path()).prepare_as(&other_user).unwrap_err();
        assert_eq!(names(root.path()), ["ocx-sdk"]);
        assert!(names(&root.path().join("ocx-sdk")).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_root_owned_by_another_user_is_refused_unless_root_owns_it() {
        use std::os::unix::fs::MetadataExt as _;
        let root = TempDir::new().unwrap();
        let owner = std::fs::metadata(root.path()).unwrap().uid();
        assert!(check_root(root.path(), Some(owner)).is_ok());
        if owner != 0 {
            let error = check_root(root.path(), Some(owner.wrapping_add(1))).unwrap_err();
            assert!(matches!(error, Error::Cache { .. }), "{error:?}");
            let text = error.to_string();
            assert!(
                text.contains("another user") && text.contains("with_cache_dir"),
                "{text}"
            );
            assert!(text.contains(&root.path().display().to_string()), "{text}");
        }
        // `/` belongs to root with mode 0755: no caller can be refused over it.
        assert!(check_root(Path::new("/"), Some(owner.wrapping_add(1))).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn the_root_rule_by_owner_and_mode() {
        use super::cache::root_problem;
        const CALLER: u32 = 1000;
        // (owner, mode, refused)
        let cases = [
            (CALLER, 0o755, false),
            (CALLER, 0o700, false),
            (CALLER, 0o775, false),
            (CALLER, 0o1777, false),
            (CALLER, 0o777, true),
            (CALLER, 0o1775, false),
            (0, 0o755, false),
            (0, 0o775, true),
            (0, 0o1775, false),
            (0, 0o1777, false),
            (0, 0o777, true),
            (CALLER + 1, 0o755, true),
            (CALLER + 1, 0o1777, true),
            (CALLER + 1, 0o700, true),
        ];
        for (owner, mode, refused) in cases {
            assert_eq!(
                root_problem(owner, mode, Some(CALLER)).is_some(),
                refused,
                "owner {owner}, mode {mode:o}"
            );
        }
        // Before the caller is known only the world-writable test can run.
        assert!(root_problem(0, 0o775, None).is_none());
        assert!(root_problem(CALLER, 0o777, None).is_some());
    }

    #[cfg(unix)]
    #[test]
    fn a_cache_directory_swapped_between_the_check_and_the_use_is_refused() {
        let swap = |root: &Path| {
            let sdk = root.join("ocx-sdk");
            std::fs::rename(&sdk, root.join("moved")).unwrap();
            link_dir(&sdk, &root.join("moved"));
        };
        // During the staged smoke test of a fresh install.
        let root = TempDir::new().unwrap();
        let swapped = Cell::new(false);
        let spawn = |binary: &Path| {
            if !swapped.replace(true) {
                swap(root.path());
            }
            handshake(binary)
        };
        let hooks = Hooks {
            spawn: &spawn,
            rename: &real_rename,
        };
        let error = cache_at(root.path())
            .install(&request("0.7.0", false), shim("0.7.0"), &hooks)
            .unwrap_err();
        assert!(matches!(error, Error::Cache { .. }), "{error:?}");
        assert!(error.to_string().contains("replaced"), "{error}");

        // During the check of an existing entry that a later call would reuse.
        let root = TempDir::new().unwrap();
        install(&cache_at(root.path()), &request("0.7.0", false), "0.7.0").unwrap();
        let swapped = Cell::new(false);
        let spawn = |binary: &Path| {
            if !swapped.replace(true) {
                swap(root.path());
            }
            handshake(binary)
        };
        let hooks = Hooks {
            spawn: &spawn,
            rename: &real_rename,
        };
        let error = cache_at(root.path())
            .install(&request("0.7.0", false), shim("0.7.0"), &hooks)
            .unwrap_err();
        assert!(matches!(error, Error::Cache { .. }), "{error:?}");
        assert!(swapped.get(), "the entry was checked, so the swap happened");
    }

    #[cfg(unix)]
    #[test]
    fn the_read_path_notices_a_cache_directory_that_was_replaced() {
        let root = TempDir::new().unwrap();
        install(&cache_at(root.path()), &request("0.7.0", false), "0.7.0").unwrap();
        let trusted = cache_at(root.path()).trusted_versions().unwrap().unwrap();
        assert!(trusted.recheck().is_ok());
        let sdk = root.path().join("ocx-sdk");
        std::fs::rename(&sdk, root.path().join("moved")).unwrap();
        std::fs::create_dir(&sdk).unwrap();
        assert!(matches!(trusted.recheck(), Err(Error::Cache { .. })));
    }

    #[cfg(unix)]
    #[test]
    fn a_group_or_world_writable_sdk_directory_is_refused() {
        use std::os::unix::fs::PermissionsExt as _;
        for mode in [0o770, 0o707, 0o777] {
            let root = TempDir::new().unwrap();
            let sdk = root.path().join("ocx-sdk");
            std::fs::create_dir(&sdk).unwrap();
            std::fs::set_permissions(&sdk, std::fs::Permissions::from_mode(mode)).unwrap();
            let error = install(&cache_at(root.path()), &request("0.7.0", false), "0.7.0").unwrap_err();
            assert!(matches!(error, Error::Cache { .. }), "{mode:o}: {error:?}");
            assert!(names(&sdk).is_empty(), "{mode:o}");
        }
    }

    #[test]
    fn the_owner_probe_leaves_nothing_in_the_sdk_directory() {
        let root = TempDir::new().unwrap();
        install(&cache_at(root.path()), &request("0.7.0", false), "0.7.0").unwrap();
        assert_eq!(names(&root.path().join("ocx-sdk")), ["v1"]);
    }

    #[cfg(unix)]
    fn private_dir(root: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let sdk = root.join("ocx-sdk");
        std::fs::create_dir(&sdk).unwrap();
        std::fs::set_permissions(&sdk, std::fs::Permissions::from_mode(0o700)).unwrap();
        sdk
    }

    #[cfg(unix)]
    #[test]
    fn a_directory_owned_by_another_uid_is_refused() {
        use std::os::unix::fs::MetadataExt as _;
        let root = TempDir::new().unwrap();
        let sdk = private_dir(root.path());
        let owner = std::fs::metadata(&sdk).unwrap().uid();
        let error = check_directory(&sdk, Some(owner.wrapping_add(1))).unwrap_err();
        assert!(matches!(error, Error::Cache { .. }), "{error:?}");
        assert!(error.to_string().contains("another user"), "{error}");
        assert_eq!(check_directory(&sdk, Some(owner)).unwrap().uid, owner);
        assert_eq!(
            check_directory(&sdk, None).unwrap().uid,
            owner,
            "the probe finds the caller"
        );
        assert!(names(&sdk).is_empty(), "the probe is removed");
    }

    #[cfg(unix)]
    #[test]
    fn a_directory_the_caller_cannot_write_cannot_prove_its_owner() {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        let root = TempDir::new().unwrap();
        let sdk = private_dir(root.path());
        std::fs::set_permissions(&sdk, std::fs::Permissions::from_mode(0o500)).unwrap();
        let metadata = std::fs::symlink_metadata(&sdk).unwrap();
        let probed = probe_uid(&sdk, &metadata, &|| {});
        if metadata.uid() == 0 {
            // Root writes anywhere, so the probe succeeds and names root.
            assert_eq!(probed.unwrap(), 0);
        } else {
            assert!(matches!(probed, Err(Error::Cache { .. })), "{probed:?}");
        }
        std::fs::set_permissions(&sdk, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(names(&sdk).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_directory_swapped_while_it_is_probed_is_refused() {
        let root = TempDir::new().unwrap();
        let sdk = private_dir(root.path());
        let metadata = std::fs::symlink_metadata(&sdk).unwrap();
        let swap = || {
            std::fs::rename(&sdk, root.path().join("moved")).unwrap();
            std::fs::create_dir(&sdk).unwrap();
        };
        let error = probe_uid(&sdk, &metadata, &swap).unwrap_err();
        assert!(matches!(error, Error::Cache { .. }), "{error:?}");
        assert!(error.to_string().contains("replaced"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_root_the_sdk_creates_under_umask_002_is_private_and_installs() {
        use std::os::unix::fs::PermissionsExt as _;
        const MARKER: &str = "OCX_SDK_UMASK_MARKER";
        if let Some(marker) = std::env::var_os(MARKER) {
            let dir = TempDir::new().unwrap();
            // Proves the child really runs under umask 002: a plain mkdir comes out group-writable.
            let probe = dir.path().join("probe");
            std::fs::create_dir(&probe).unwrap();
            assert_eq!(std::fs::metadata(&probe).unwrap().permissions().mode() & 0o777, 0o775);
            let root = dir.path().join("cache");
            let cache = Cache::resolve(&Options::new().with_cache_dir(&root).with_environment(env(&[]))).unwrap();
            let installed = install(&cache, &request("0.7.0", false), "0.7.0").unwrap();
            assert!(installed.binary.is_file());
            let entry = &installed.entry;
            let version = entry.parent().unwrap();
            for directory in [&root, &root.join("ocx-sdk"), &versions(&root), version, entry] {
                let mode = std::fs::metadata(directory).unwrap().permissions().mode() & 0o777;
                assert_eq!(mode, 0o700, "{directory:?}");
            }
            std::fs::write(marker, "ran").unwrap();
            return;
        }
        let marker = tempfile::TempDir::new().unwrap().keep().join("ran");
        let name = format!(
            "{}::a_root_the_sdk_creates_under_umask_002_is_private_and_installs",
            module_path!().split_once("::").unwrap().1
        );
        let status = std::process::Command::new("sh")
            .args(["-c", "umask 002; exec \"$0\" --exact \"$1\" --nocapture"])
            .arg(std::env::current_exe().unwrap())
            .arg(&name)
            .env(MARKER, &marker)
            .status()
            .unwrap();
        assert!(status.success(), "the child run failed");
        assert!(marker.is_file(), "the child never ran `{name}`");
    }

    #[test]
    fn a_root_that_is_a_file_is_refused() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("file");
        std::fs::write(&file, "x").unwrap();
        assert!(matches!(
            install(&cache_at(&file), &request("0.7.0", false), "0.7.0"),
            Err(Error::Cache { .. })
        ));
    }

    #[test]
    fn an_install_lands_the_binary_and_its_source_record_in_one_directory() {
        let dir = TempDir::new().unwrap();
        let cache = cache_at(dir.path());
        let installed = install(&cache, &request("0.7.0", false), "0.7.0").unwrap();
        assert!(!installed.reused);
        assert_eq!(
            installed.entry,
            canonical(&versions(dir.path()).join("0.7.0").join(host_target()))
        );
        assert_eq!(installed.binary, installed.entry.join(exe_name()));
        assert_eq!(names(&installed.entry), [exe_name(), "source.json"]);
        assert_eq!(names(&versions(dir.path())), ["0.7.0"], "no staging directory is left");
        let record: serde_json::Value =
            serde_json::from_slice(&std::fs::read(installed.entry.join("source.json")).unwrap()).unwrap();
        assert_eq!(record["archive_sha256"], "ab");
        assert_eq!(record["url"], "https://example.invalid/ocx.tar.gz");
        assert_eq!(record["binary_sha256"].as_str().unwrap().len(), 64);
        assert!(cache.usable(
            &installed.entry,
            &Hooks {
                spawn: &handshake,
                rename: &real_rename
            }
        ));
    }

    #[test]
    fn source_json_records_the_url_without_userinfo_or_query() {
        let dir = TempDir::new().unwrap();
        let installed = install(
            &cache_at(dir.path()),
            &Install {
                url: "https://alice:hunter2@example.invalid/ocx.tar.gz?sig=abc#frag",
                ..request("0.7.0", false)
            },
            "0.7.0",
        )
        .unwrap();
        let record = std::fs::read_to_string(installed.entry.join("source.json")).unwrap();
        assert!(record.contains("https://example.invalid/ocx.tar.gz"), "{record}");
        for secret in ["hunter2", "alice", "sig=abc", "frag"] {
            assert!(!record.contains(secret), "{secret}: {record}");
        }
    }

    #[test]
    fn leftover_staging_older_than_an_hour_is_swept_and_a_symlink_is_not_followed() {
        let (dir, outside) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        let cache = cache_at(dir.path());
        install(&cache, &request("0.7.0", false), "0.7.0").unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(61 * 60);
        let young = std::time::SystemTime::now() - std::time::Duration::from_secs(59 * 60);
        std::fs::write(outside.path().join("keep"), "x").unwrap();
        for (name, time) in [
            (".tmp-old", old),
            (".trash-old", old),
            (".tmp-young", young),
            (".trash-young", young),
        ] {
            let leftover = versions(dir.path()).join(name);
            std::fs::create_dir(&leftover).unwrap();
            link_dir(&leftover.join("link"), outside.path());
            set_modified(&leftover, time);
        }
        link_dir(&versions(dir.path()).join(".tmp-link"), outside.path());
        cache.sweep_leftovers();
        assert_eq!(
            names(&versions(dir.path())),
            [".tmp-link", ".tmp-young", ".trash-young", "0.7.0"]
        );
        assert!(outside.path().join("keep").exists());
    }

    #[test]
    fn an_existing_usable_entry_is_reused_without_writing() {
        let dir = TempDir::new().unwrap();
        let cache = cache_at(dir.path());
        install(&cache, &request("0.7.0", false), "0.7.0").unwrap();
        let written = Cell::new(false);
        let again = cache
            .install(
                &request("0.7.0", false),
                |_: &Path| {
                    written.set(true);
                    Ok(())
                },
                &Hooks {
                    spawn: &handshake,
                    rename: &real_rename,
                },
            )
            .unwrap();
        assert!(again.reused);
        assert!(!written.get());
    }

    /// A freed inode can name a later directory, so the directory identity alone does not show a replacement. The
    /// source record is replaced here under the same directory.
    #[cfg(unix)]
    #[test]
    fn an_entry_whose_source_record_was_replaced_counts_as_changed_under_the_same_directory() {
        let dir = TempDir::new().unwrap();
        let installed = install(&cache_at(dir.path()), &request("0.7.0", false), "0.7.0").unwrap();
        assert!(!installed.changed());
        let record = installed.entry.join("source.json");
        let text = std::fs::read(&record).unwrap();
        let fresh = installed.entry.join("source.json.new");
        std::fs::write(&fresh, text).unwrap();
        std::fs::rename(&fresh, &record).unwrap();
        // Same directory, same binary, a source record that exists: only its identity differs.
        assert!(installed.changed());
    }

    #[test]
    fn a_lost_race_reuses_the_winner_and_removes_its_own_staging() {
        let (dir, other) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        let cache = cache_at(dir.path());
        let winner = install(&cache_at(other.path()), &request("0.7.0", false), "0.7.0").unwrap();
        let raced = Cell::new(false);
        // The first rename finds the winner already in place, as another installer's rename would have left it.
        let rename = |from: &Path, to: &Path| {
            if raced.replace(true) {
                return real_rename(from, to);
            }
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            real_rename(&winner.entry, to)?;
            Err(io::Error::from(io::ErrorKind::AlreadyExists))
        };
        let result = cache
            .install(
                &request("0.7.0", false),
                shim("0.7.0"),
                &Hooks {
                    spawn: &handshake,
                    rename: &rename,
                },
            )
            .unwrap();
        assert!(result.reused);
        assert!(result.binary.is_file());
        assert_eq!(
            names(&versions(dir.path())),
            ["0.7.0"],
            "the loser's staging directory is gone"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_winner_is_not_run_when_the_cache_directory_was_swapped_during_the_lost_race() {
        let (dir, prepared, out) = (
            TempDir::new().unwrap(),
            TempDir::new().unwrap(),
            TempDir::new().unwrap(),
        );
        let marker = out.path().join("ran");
        let winner = prepared.path().join("winner");
        std::fs::create_dir(&winner).unwrap();
        super::plant_marker(&winner.join(exe_name()), &marker);
        let raced = Cell::new(false);
        // The first rename finds a valid winner in place, and the cache directory is a link by then.
        let rename = |from: &Path, to: &Path| {
            if raced.replace(true) {
                return real_rename(from, to);
            }
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            real_rename(&winner, to)?;
            let sdk = dir.path().join("ocx-sdk");
            std::fs::rename(&sdk, dir.path().join("moved")).unwrap();
            link_dir(&sdk, &dir.path().join("moved"));
            Err(io::Error::from(io::ErrorKind::AlreadyExists))
        };
        let error = cache_at(dir.path())
            .install(
                &request("0.7.0", false),
                shim("0.7.0"),
                &Hooks {
                    spawn: &handshake,
                    rename: &rename,
                },
            )
            .unwrap_err();
        assert!(matches!(error, Error::Cache { .. }), "{error:?}");
        assert!(!marker.exists(), "the winner behind the swapped directory never ran");
    }

    #[test]
    fn a_lost_race_to_a_broken_winner_replaces_it() {
        let dir = TempDir::new().unwrap();
        let cache = cache_at(dir.path());
        let raced = Cell::new(false);
        let rename = |from: &Path, to: &Path| {
            if raced.replace(true) {
                return real_rename(from, to);
            }
            // A winner whose binary is not what its record says.
            std::fs::create_dir_all(to).unwrap();
            std::fs::write(to.join(exe_name()), "junk").unwrap();
            std::fs::write(to.join("source.json"), r#"{"binary_sha256":"00"}"#).unwrap();
            Err(io::Error::from(io::ErrorKind::AlreadyExists))
        };
        let result = cache
            .install(
                &request("0.7.0", false),
                shim("0.7.0"),
                &Hooks {
                    spawn: &handshake,
                    rename: &rename,
                },
            )
            .unwrap();
        assert!(!result.reused);
        assert!(cache.usable(
            &result.entry,
            &Hooks {
                spawn: &handshake,
                rename: &real_rename
            }
        ));
        assert_eq!(
            names(&versions(dir.path())),
            ["0.7.0"],
            "the broken winner was renamed aside and deleted"
        );
    }

    #[test]
    fn a_mismatched_entry_is_renamed_aside_and_replaced() {
        let dir = TempDir::new().unwrap();
        let cache = cache_at(dir.path());
        let first = install(&cache, &request("0.7.0", false), "0.7.0").unwrap();
        std::fs::write(&first.binary, "tampered").unwrap();
        let replaced = install(&cache, &request("0.7.0", false), "0.7.0").unwrap();
        assert!(!replaced.reused);
        assert!(cache.usable(
            &replaced.entry,
            &Hooks {
                spawn: &handshake,
                rename: &real_rename
            }
        ));
        assert_eq!(names(&versions(dir.path())), ["0.7.0"], "no `.trash-` name is left");
    }

    #[test]
    fn move_aside_frees_the_name_and_ignores_a_failed_delete() {
        let dir = TempDir::new().unwrap();
        let cache = cache_at(dir.path());
        let entry = install(&cache, &request("0.7.0", false), "0.7.0").unwrap().entry;
        cache
            .move_aside(
                &entry,
                &Hooks {
                    spawn: &handshake,
                    rename: &real_rename,
                },
            )
            .unwrap();
        assert!(!entry.exists());
        assert!(
            names(&versions(dir.path()))
                .iter()
                .all(|name| !name.starts_with(".trash-"))
        );
        // A rename that fails while the entry stays is an error; an entry already gone is not.
        let refuse = |_: &Path, _: &Path| Err(io::Error::from(io::ErrorKind::PermissionDenied));
        let hooks = Hooks {
            spawn: &handshake,
            rename: &refuse,
        };
        assert!(cache.move_aside(&entry, &hooks).is_ok());
        let entry = install(&cache, &request("0.7.0", false), "0.7.0").unwrap().entry;
        assert!(matches!(cache.move_aside(&entry, &hooks), Err(Error::Cache { .. })));
    }

    /// A caller that starts the old binary finds nothing at its path between the two renames, so a slow delete must
    /// not run there.
    #[test]
    fn a_forced_install_deletes_the_old_entry_only_after_the_new_one_is_in_place() {
        let dir = TempDir::new().unwrap();
        let cache = cache_at(dir.path());
        let entry = install(&cache, &request("0.7.0", false), "0.7.0").unwrap().entry;
        let trash = || {
            let mut left = names(&versions(dir.path()));
            left.retain(|name| name.starts_with(".trash-"));
            left.len()
        };
        let at_place = Cell::new(None);
        let rename = |from: &Path, to: &Path| {
            if to == entry {
                at_place.set(Some(trash()));
            }
            real_rename(from, to)
        };
        let hooks = Hooks {
            spawn: &handshake,
            rename: &rename,
        };
        cache.install(&request("0.7.0", true), shim("0.7.0"), &hooks).unwrap();
        assert_eq!(at_place.get(), Some(1), "the old entry waits beside the new one");
        assert_eq!(trash(), 0, "and is deleted afterwards");
    }

    /// Another forcing installer renames the entry aside first and places its own before this call looks again.
    #[test]
    fn a_forced_install_that_finds_its_target_already_moved_adopts_the_new_entry() {
        let dir = TempDir::new().unwrap();
        let cache = cache_at(dir.path());
        let entry = install(&cache, &request("0.7.0", false), "0.7.0").unwrap().entry;
        let rename = |from: &Path, to: &Path| {
            if from == entry {
                return Err(io::Error::from(io::ErrorKind::NotFound));
            }
            real_rename(from, to)
        };
        let hooks = Hooks {
            spawn: &handshake,
            rename: &rename,
        };
        let installed = cache.install(&request("0.7.0", true), shim("0.7.0"), &hooks).unwrap();
        assert!(installed.reused);
    }

    #[cfg(windows)]
    #[test]
    fn a_directory_another_process_holds_for_a_moment_is_still_deleted() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let dir = TempDir::new().unwrap();
        let trash = dir.path().join(".trash-held");
        std::fs::create_dir(&trash).unwrap();
        let binary = trash.join(exe_name());
        std::fs::write(&binary, "x").unwrap();
        // No sharing at all, as for a scanner or a process that is only just stopping.
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&binary)
            .unwrap();
        let release = std::thread::spawn(move || {
            std::thread::park_timeout(std::time::Duration::from_millis(150));
            drop(held);
        });
        super::cache::discard(&trash);
        assert!(!trash.exists());
        release.join().unwrap();
    }

    /// An installed entry (version 0.7.0) and a finished staging directory (version 0.7.1) beside it.
    fn entry_and_staging(root: &Path) -> (Cache, PathBuf, PathBuf) {
        let cache = cache_at(root);
        let entry = install(&cache, &request("0.7.0", false), "0.7.0").unwrap().entry;
        let staging = versions(root).join(".tmp-new");
        let binary = staging.join(exe_name());
        write_fake_at(&binary, "0.7.1", &ContractMap::matching(), None);
        record_source(&binary);
        (cache, entry, staging)
    }

    fn file_name(path: &Path) -> String {
        path.file_name().unwrap().to_string_lossy().into_owned()
    }

    #[test]
    fn an_entry_is_replaced_in_place_in_the_order_that_keeps_it_invalid_until_the_end() {
        let dir = TempDir::new().unwrap();
        let (cache, entry, staging) = entry_and_staging(dir.path());
        let new_bytes = std::fs::read(staging.join(exe_name())).unwrap();
        let steps = std::cell::RefCell::new(Vec::new());
        let rename = |from: &Path, to: &Path| {
            let record = entry.join("source.json").exists();
            let binary = entry.join(exe_name()).exists();
            steps
                .borrow_mut()
                .push((from.to_path_buf(), to.to_path_buf(), record, binary));
            real_rename(from, to)
        };
        let hooks = Hooks {
            spawn: &handshake,
            rename: &rename,
        };
        cache.replace_in_place(&staging, &entry, &hooks).unwrap();
        let steps = steps.borrow().clone();
        assert_eq!(steps.len(), 4, "{steps:?}");
        let (record, binary) = (entry.join("source.json"), entry.join(exe_name()));
        // 1: the record is moved out first, while the entry is still whole.
        assert_eq!(steps[0].0, record);
        assert!(file_name(&steps[0].1).starts_with(".trash-") && file_name(&steps[0].1).ends_with("-source.json"));
        assert!((steps[0].2, steps[0].3) == (true, true));
        // 2: the old binary is renamed to a trash name; the entry has no record from here on.
        assert_eq!(steps[1].0, binary);
        assert!(file_name(&steps[1].1).starts_with(".trash-") && file_name(&steps[1].1).ends_with(exe_name()));
        assert!((steps[1].2, steps[1].3) == (false, true));
        // 3: the new binary takes the name while the old one is gone.
        assert_eq!((&steps[2].0, &steps[2].1), (&staging.join(exe_name()), &binary));
        assert!((steps[2].2, steps[2].3) == (false, false));
        // 4: the record comes last, with the binary already in place.
        assert_eq!((&steps[3].0, &steps[3].1), (&staging.join("source.json"), &record));
        assert!((steps[3].2, steps[3].3) == (false, true));
        assert_eq!(std::fs::read(&binary).unwrap(), new_bytes);
        assert!(cache.usable(&entry, &hooks), "the replaced entry is valid");
    }

    #[test]
    fn a_failure_at_any_step_of_the_replacement_names_the_step_and_the_next_call_recovers() {
        let steps = [
            "remove the source record",
            "move the old binary aside",
            "move the new binary into place",
            "write the source record",
        ];
        for (failing, step) in steps.into_iter().enumerate() {
            let dir = TempDir::new().unwrap();
            let (cache, entry, staging) = entry_and_staging(dir.path());
            let calls = Cell::new(0);
            let rename = |from: &Path, to: &Path| {
                if calls.replace(calls.get() + 1) == failing {
                    return Err(io::Error::other("injected"));
                }
                real_rename(from, to)
            };
            let hooks = Hooks {
                spawn: &handshake,
                rename: &rename,
            };
            let error = cache.replace_in_place(&staging, &entry, &hooks).unwrap_err();
            let Error::Cache { reason, .. } = &error else {
                panic!("step {step}: {error:?}")
            };
            assert!(reason.contains(step) && reason.contains("injected"), "{reason}");
            if failing == 0 {
                assert!(
                    cache.usable(&entry, &hooks),
                    "nothing was touched, so the old entry is whole"
                );
            } else {
                assert!(!entry.join("source.json").exists(), "{step}: the entry has no record");
                assert!(!cache.usable(&entry, &hooks), "{step}: the entry is invalid");
            }
            let again = install(&cache, &request("0.7.0", false), "0.7.0").unwrap();
            assert_eq!(again.reused, failing == 0, "{step}");
            assert!(
                cache.usable(
                    &again.entry,
                    &Hooks {
                        spawn: &handshake,
                        rename: &real_rename
                    }
                ),
                "{step}"
            );
        }
    }

    #[test]
    fn the_new_binary_is_moved_in_again_while_another_process_holds_the_path() {
        let dir = TempDir::new().unwrap();
        let (cache, entry, staging) = entry_and_staging(dir.path());
        let held = Cell::new(2);
        let rename = |from: &Path, to: &Path| {
            if from == staging.join(exe_name()) && held.get() > 0 {
                held.set(held.get() - 1);
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            real_rename(from, to)
        };
        let hooks = Hooks {
            spawn: &handshake,
            rename: &rename,
        };
        cache.replace_in_place(&staging, &entry, &hooks).unwrap();
        assert_eq!(held.get(), 0);
        assert!(cache.usable(&entry, &hooks));
    }

    #[test]
    fn the_sweep_deletes_old_trash_files_inside_entries_and_keeps_young_ones_and_other_files() {
        let dir = TempDir::new().unwrap();
        let cache = cache_at(dir.path());
        let entry = install(&cache, &request("0.7.0", false), "0.7.0").unwrap().entry;
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(61 * 60);
        let young = std::time::SystemTime::now() - std::time::Duration::from_secs(59 * 60);
        for (name, time) in [(".trash-1-ocx", old), (".trash-2-ocx", young), ("notes", old)] {
            std::fs::write(entry.join(name), "x").unwrap();
            set_modified(&entry.join(name), time);
        }
        cache.sweep_leftovers();
        let mut expected = vec![
            ".trash-2-ocx".to_owned(),
            "notes".to_owned(),
            exe_name().to_owned(),
            "source.json".to_owned(),
        ];
        expected.sort();
        assert_eq!(names(&entry), expected);
    }

    #[cfg(unix)]
    #[test]
    fn a_sweep_stops_at_each_pass_when_the_cache_directory_was_swapped() {
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(61 * 60);
        // `swap_before` is the pass (1 or 2) whose re-check finds the directory replaced by a link.
        for swap_before in [1, 2] {
            let dir = TempDir::new().unwrap();
            let cache = cache_at(dir.path());
            let entry = install(&cache, &request("0.7.0", false), "0.7.0").unwrap().entry;
            let (staging, trash) = (versions(dir.path()).join(".tmp-old"), entry.join(".trash-1-ocx"));
            std::fs::create_dir(&staging).unwrap();
            std::fs::write(&trash, "x").unwrap();
            set_modified(&staging, old);
            set_modified(&trash, old);
            let passes = Cell::new(0);
            let before_pass = || {
                passes.set(passes.get() + 1);
                if passes.get() == swap_before {
                    let sdk = dir.path().join("ocx-sdk");
                    std::fs::rename(&sdk, dir.path().join("moved")).unwrap();
                    link_dir(&sdk, &dir.path().join("moved"));
                }
            };
            cache.sweep_leftovers_with(&before_pass);
            assert!(trash.exists(), "pass {swap_before}: the trash file stays");
            assert_eq!(
                staging.exists(),
                swap_before == 1,
                "pass {swap_before}: the staging directory"
            );
        }
    }

    #[test]
    fn force_installs_beside_the_old_entry_and_swaps_them() {
        let dir = TempDir::new().unwrap();
        let cache = cache_at(dir.path());
        let first = install(&cache, &request("0.7.0", false), "0.7.0").unwrap();
        let old = std::fs::read(&first.binary).unwrap();
        let entry = first.entry.clone();
        let forced = cache
            .install(
                &request("0.7.0", true),
                |destination: &Path| {
                    assert!(
                        !destination.starts_with(&entry),
                        "force never writes into the existing entry"
                    );
                    shim("0.7.1")(destination)
                },
                &Hooks {
                    spawn: &handshake,
                    rename: &real_rename,
                },
            )
            .unwrap();
        assert!(!forced.reused);
        assert_ne!(std::fs::read(&forced.binary).unwrap(), old);
        assert!(
            std::fs::read(&forced.binary)
                .unwrap()
                .windows(5)
                .any(|bytes| bytes == b"0.7.1"),
            "the forced binary is the new one"
        );
        assert_eq!(names(&versions(dir.path())), ["0.7.0"]);
    }

    #[test]
    fn a_forced_install_replaces_the_entry_in_place_when_its_directory_cannot_be_renamed() {
        let dir = TempDir::new().unwrap();
        let cache = cache_at(dir.path());
        let first = install(&cache, &request("0.7.0", false), "0.7.0").unwrap();
        let old = std::fs::read(&first.binary).unwrap();
        let entry = first.entry.clone();
        let renames = std::cell::RefCell::new(Vec::new());
        // The entry directory cannot be renamed, as on Windows while its binary runs; every other rename works.
        let rename = |from: &Path, to: &Path| {
            renames.borrow_mut().push((from.to_path_buf(), to.to_path_buf()));
            if from == entry {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            real_rename(from, to)
        };
        let hooks = Hooks {
            spawn: &handshake,
            rename: &rename,
        };
        let request = Install {
            in_place_when_blocked: true,
            ..request("0.7.0", true)
        };
        let forced = cache.install(&request, shim("0.7.1"), &hooks).unwrap();
        assert!(!forced.reused);
        assert_eq!(forced.entry, entry, "the entry is the same directory");
        let new = std::fs::read(&forced.binary).unwrap();
        assert!(new != old && new.windows(5).any(|bytes| bytes == b"0.7.1"));
        assert!(
            cache.usable(&entry, &hooks),
            "the entry has its source record and the new binary runs"
        );
        assert!(
            renames.borrow().iter().any(|(from, to)| {
                *from == entry.join(exe_name())
                    && file_name(to).starts_with(".trash-")
                    && file_name(to).ends_with(exe_name())
            }),
            "the old binary went to a `.trash-` name: {:?}",
            renames.borrow()
        );
        assert_eq!(names(&versions(dir.path())), ["0.7.0"], "no staging directory is left");
        // With the choice off the failure is the caller's, as on Unix.
        let refused = cache.install(
            &Install {
                in_place_when_blocked: false,
                ..request
            },
            shim("0.7.2"),
            &hooks,
        );
        assert!(matches!(refused, Err(Error::Cache { .. })), "{refused:?}");
    }

    #[test]
    fn a_busy_binary_is_retried_five_times_then_reported() {
        for (busy, outcome_ok) in [(0_u32, true), (5, true), (6, false)] {
            let dir = TempDir::new().unwrap();
            let calls = Cell::new(0_u32);
            let spawn = |binary: &Path| {
                calls.set(calls.get() + 1);
                if calls.get() <= busy {
                    return Err(crate::Error::Spawn(io::Error::from(io::ErrorKind::ExecutableFileBusy)));
                }
                handshake(binary)
            };
            let result = cache_at(dir.path()).install(
                &request("0.7.0", false),
                shim("0.7.0"),
                &Hooks {
                    spawn: &spawn,
                    rename: &real_rename,
                },
            );
            assert_eq!(result.is_ok(), outcome_ok, "busy {busy}: {result:?}");
            assert_eq!(calls.get(), (busy + 1).min(6), "busy {busy}");
            if !outcome_ok {
                assert!(matches!(result, Err(Error::Incompatible { .. })));
                assert_eq!(
                    names(&versions(dir.path())),
                    Vec::<String>::new(),
                    "nothing stays behind"
                );
            }
        }
    }

    #[test]
    fn a_failing_smoke_test_that_is_not_busy_fails_at_once_and_leaves_nothing() {
        let dir = TempDir::new().unwrap();
        let calls = Cell::new(0_u32);
        let spawn = |_: &Path| {
            calls.set(calls.get() + 1);
            Err(crate::Error::BinaryNotFound)
        };
        let result = cache_at(dir.path()).install(
            &request("0.7.0", false),
            shim("0.7.0"),
            &Hooks {
                spawn: &spawn,
                rename: &real_rename,
            },
        );
        assert!(matches!(result, Err(Error::Incompatible { source: Some(_), .. })));
        assert_eq!(calls.get(), 1);
        assert!(names(&versions(dir.path())).is_empty());
    }

    #[test]
    fn access_denied_on_the_rename_is_retried_five_times_then_reported() {
        for (denied, outcome_ok) in [(1_u32, true), (5, true), (6, false)] {
            let dir = TempDir::new().unwrap();
            let calls = Cell::new(0_u32);
            let rename = |from: &Path, to: &Path| {
                calls.set(calls.get() + 1);
                if calls.get() <= denied {
                    return Err(io::Error::from(io::ErrorKind::PermissionDenied));
                }
                real_rename(from, to)
            };
            let result = cache_at(dir.path()).install(
                &request("0.7.0", false),
                shim("0.7.0"),
                &Hooks {
                    spawn: &handshake,
                    rename: &rename,
                },
            );
            assert_eq!(result.is_ok(), outcome_ok, "denied {denied}: {result:?}");
            assert_eq!(calls.get(), (denied + 1).min(6), "denied {denied}");
            if !outcome_ok {
                assert!(matches!(result, Err(Error::Cache { .. })));
                assert!(
                    names(&versions(dir.path()))
                        .iter()
                        .all(|name| !name.starts_with(".tmp-")),
                    "the staging directory is removed"
                );
            }
        }
    }

    #[test]
    fn any_other_rename_failure_with_an_absent_target_is_not_retried() {
        let dir = TempDir::new().unwrap();
        let calls = Cell::new(0_u32);
        let rename = |_: &Path, _: &Path| {
            calls.set(calls.get() + 1);
            Err(io::Error::other("disk on fire"))
        };
        let result = cache_at(dir.path()).install(
            &request("0.7.0", false),
            shim("0.7.0"),
            &Hooks {
                spawn: &handshake,
                rename: &rename,
            },
        );
        let Err(Error::Cache { reason, .. }) = result else {
            panic!("expected Error::Cache")
        };
        assert!(reason.contains("disk on fire"), "{reason}");
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn a_failing_write_leaves_no_staging_directory() {
        let dir = TempDir::new().unwrap();
        let result = cache_at(dir.path()).install(
            &request("0.7.0", false),
            |_: &Path| {
                Err(Error::Archive {
                    reason: "no ocx".to_owned(),
                    source: None,
                })
            },
            &Hooks {
                spawn: &handshake,
                rename: &real_rename,
            },
        );
        assert!(matches!(result, Err(Error::Archive { .. })));
        assert!(names(&versions(dir.path())).is_empty());
    }

    #[test]
    fn eight_threads_installing_at_once_leave_one_directory() {
        let dir = TempDir::new().unwrap();
        let barrier = std::sync::Barrier::new(8);
        let results: Vec<Installed> = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        let cache = cache_at(dir.path());
                        barrier.wait();
                        install(&cache, &request("0.7.0", false), "0.7.0").unwrap()
                    })
                })
                .collect();
            workers.into_iter().map(|worker| worker.join().unwrap()).collect()
        });
        assert!(results.iter().all(|installed| installed.entry == results[0].entry));
        assert_eq!(
            results.iter().filter(|installed| !installed.reused).count(),
            1,
            "exactly one rename won"
        );
        assert_eq!(names(&versions(dir.path())), ["0.7.0"]);
        assert_eq!(names(&versions(dir.path()).join("0.7.0")), [host_target()]);
        assert_eq!(names(&results[0].entry), [exe_name(), "source.json"]);
    }
}
