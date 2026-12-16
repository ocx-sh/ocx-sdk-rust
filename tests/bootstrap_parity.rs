//! Parity with the installers' variable set, and the variables bootstrap may read at all.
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

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ocx_sdk::bootstrap::{self, Error, Options};
use serde::Deserialize;
use support::TempDir;
use support::env;

/// What bootstrap does with a knob. A knob whose class is not one of these does not parse, so it reds the tests.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Class {
    /// Read from the options snapshot (or a setter): the name is in the sources.
    Honoured,
    /// Accepted and changes nothing: the name is nowhere in the sources.
    Ignored,
    /// Read by the `ocx` child: a public variable the session sets, never read by bootstrap.
    Session,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Origin {
    WwwSetup,
    PythonSdkGap,
    Sdk,
    Proxy,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Knob {
    name: String,
    origin: Origin,
    class: Class,
    #[expect(dead_code, reason = "documents the entry for the reader of the file")]
    note: String,
}

#[derive(Deserialize)]
struct Knobs {
    knob: Vec<Knob>,
}

fn knobs() -> Vec<Knob> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/www-setup-knobs.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    toml::from_str::<Knobs>(&text)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .knob
}

fn names(class: Class) -> Vec<String> {
    knobs()
        .into_iter()
        .filter(|knob| knob.class == class)
        .map(|knob| knob.name)
        .collect()
}

/// The non-test sources of bootstrap, with their text.
fn sources() -> Vec<(PathBuf, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs")
                && !path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("tests_"))
            {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/bootstrap"), &mut files);
    assert!(!files.is_empty(), "the bootstrap sources were found");
    files
        .into_iter()
        .map(|file| {
            let text = std::fs::read_to_string(&file).unwrap();
            (file, text)
        })
        .collect()
}

fn mentions(name: &str) -> bool {
    let (quoted, setter) = (format!("\"{name}\""), format!("fn {name}("));
    sources()
        .iter()
        .any(|(_, text)| text.contains(&quoted) || text.contains(&setter))
}

#[test]
fn every_knob_maps_to_a_class_that_holds() {
    let knobs = knobs();
    let mut seen = HashSet::new();
    let public: Vec<&str> = ocx_sdk::env::PUBLIC.iter().map(|variable| variable.name).collect();
    for knob in &knobs {
        assert!(seen.insert(knob.name.clone()), "{} is listed twice", knob.name);
        match knob.class {
            Class::Honoured => assert!(
                mentions(&knob.name),
                "{} is honoured but bootstrap never reads it",
                knob.name
            ),
            Class::Ignored => assert!(!mentions(&knob.name), "{} is ignored but bootstrap reads it", knob.name),
            Class::Session => {
                assert!(
                    public.contains(&knob.name.as_str()),
                    "{} is a session knob but not a public variable",
                    knob.name
                );
                assert!(
                    !mentions(&knob.name),
                    "{} is a session knob but bootstrap reads it",
                    knob.name
                );
            }
        }
    }
    let proxies: HashSet<&str> = knobs
        .iter()
        .filter(|knob| knob.origin == Origin::Proxy && knob.class == Class::Honoured)
        .map(|knob| knob.name.as_str())
        .collect();
    let expected = [
        "HTTPS_PROXY",
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
        "NO_PROXY",
        "no_proxy",
    ];
    assert_eq!(
        proxies,
        HashSet::from(expected),
        "exactly these six proxy variables are honoured"
    );
}

#[test]
fn every_installer_knob_is_listed() {
    let listed: HashSet<String> = knobs().into_iter().map(|knob| knob.name).collect();
    for installer in [
        "OCX_INSTALL_VERSION",
        "OCX_INSTALL_REPO",
        "OCX_INSTALL_CA_BUNDLE",
        "OCX_INSTALL_DIST_URL",
        "OCX_INSTALL_MIRROR_URL",
        "OCX_INSTALL_NO_SETUP",
        "OCX_INSTALL_NO_SMOKETEST",
        "OCX_INSTALL_FORCE",
        "OCX_INSTALL_QUIET",
        "OCX_INSTALL_PRINT_PATH",
        "OCX_INSTALL_DOWNLOADER",
        "OCX_NO_MODIFY_PATH",
    ] {
        assert!(
            listed.contains(installer),
            "{installer} is a www-setup knob without an entry"
        );
    }
}

#[test]
fn an_honoured_dist_url_variable_reaches_the_download() {
    let cache = TempDir::new().unwrap();
    let options = Options::new().with_cache_dir(cache.path()).with_environment(env(&[
        ("PATH", ""),
        ("OCX_INSTALL_DIST_URL", "http://dist.invalid/dist.json"),
    ]));
    let error = bootstrap::ensure(&options).unwrap_err();
    assert!(
        matches!(&error, Error::NotHttps { url } if url == "http://dist.invalid/dist.json"),
        "{error:?}"
    );
}

#[test]
fn an_ignored_knob_changes_nothing() {
    let cache = TempDir::new().unwrap();
    let pin = ("OCX_BINARY_PIN", "/nonexistent/ocx");
    let outcome = |extra: &[(&str, &str)]| {
        let mut pairs = vec![("PATH", ""), pin];
        pairs.extend_from_slice(extra);
        let options = Options::new()
            .with_cache_dir(cache.path())
            .with_environment(env(&pairs));
        format!("{:?}", bootstrap::discover(&options).unwrap_err())
    };
    let baseline = outcome(&[]);
    assert!(baseline.starts_with("PinRejected"), "{baseline}");
    for knob in names(Class::Ignored) {
        assert_eq!(outcome(&[(&knob, "1")]), baseline, "{knob} must not alter the outcome");
    }
}

#[test]
fn bootstrap_reads_only_its_variables() {
    let allowed: HashSet<String> = [Class::Honoured, Class::Ignored].into_iter().flat_map(names).collect();
    for (file, text) in sources() {
        // Every string literal that names a variable: the `OCX_*` and `*_PROXY` shapes, and what a lookup is given.
        let lookups = ["variable(\"", "var_os(\"", "absolute(\""]
            .into_iter()
            .flat_map(|opener| text.split(opener).skip(1).filter_map(|rest| rest.split('"').next()));
        let literals = text.split('"').skip(1).step_by(2).filter(|literal| {
            let upper = literal.to_ascii_uppercase();
            *literal == upper && literal.contains('_') && (upper.starts_with("OCX_") || upper.ends_with("_PROXY"))
                || literal.to_ascii_lowercase().ends_with("_proxy")
                    && literal.chars().all(|c| c.is_ascii_alphabetic() || c == '_')
        });
        for literal in literals.chain(lookups) {
            assert!(
                allowed.contains(literal),
                "{} names the variable `{literal}`, which bootstrap may not read",
                file.display()
            );
        }
    }
}

#[test]
fn bootstrap_never_changes_the_process_environment_or_runs_setup() {
    for (file, text) in sources() {
        for forbidden in [
            "set_var",
            "remove_var",
            "self setup",
            "config setup",
            "unpack(",
            "unpack_in(",
            "extract(",
            "ZipStreamReader",
        ] {
            assert!(!text.contains(forbidden), "{} contains `{forbidden}`", file.display());
        }
    }
}
