//! Runs the language-neutral conformance corpus against the generated module.
//!
//! The corpus is the vendored `tests/conformance/`; `task sdkgen:corpus-check` compares it with the generator's copy.
//! The harness lives in the crate because `Raw` and the spawner's environment builder are crate-private
//! once the generator narrows the surface.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::contract;
use crate::spawn;
use crate::types::ExitCode;
use crate::{Error, Outcome, Raw};

/// Fewer decode cases than this means the walk read a different directory than the corpus.
const DECODE_FLOOR: usize = 35;
/// Fewer spawn cases than this means the file read is not the spawn corpus.
const SPAWN_FLOOR: usize = 8;

fn vendored() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/conformance")
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn json(path: &Path) -> Value {
    serde_json::from_slice(&read(path)).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

mod decode {
    use super::*;

    fn pointers(expect: &Value, key: &str) -> Vec<String> {
        expect
            .get(key)
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .map(|pointer| pointer.as_str().expect("a pointer").to_owned())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Decodes one case the way a caller would and returns what disagrees with its `expect.json`.
    fn check(case: &Path) -> Vec<String> {
        let instance_bytes = read(&case.join("instance.json"));
        let instance: Value = serde_json::from_slice(&instance_bytes).expect("instance.json is JSON");
        let expect = json(&case.join("expect.json"));
        let root: &'static str = Box::leak(expect["root"].as_str().expect("root").to_owned().into_boxed_str());
        let exit_code = ExitCode::from_value(expect["exit_code"].as_i64().expect("exit_code"));
        let run = Raw {
            exit_code: exit_code.clone(),
            stdout: instance_bytes,
            stderr: Vec::new(),
            command: "conformance",
        };
        let mut problems = Vec::new();

        let decoded = contract::decode_root(root, &instance);
        match expect["decode"].as_str().expect("decode") {
            "refused" => {
                if expect["error"] != "contract_mismatch" {
                    problems.push(format!("unknown refusal {}", expect["error"]));
                }
                if !matches!(decoded, Some(Err(Error::ContractMismatch { .. }))) {
                    problems.push("decode_root did not refuse with a contract mismatch".to_owned());
                }
                if !matches!(run.into_outcome::<Value>(root), Err(Error::ContractMismatch { .. })) {
                    problems.push("the outcome path did not refuse with a contract mismatch".to_owned());
                }
                return problems;
            }
            "ok" => {}
            other => panic!("unknown decode {other}"),
        }

        let decoded = match decoded {
            Some(Ok(decoded)) => decoded,
            other => {
                problems.push(format!(
                    "decode_root did not decode the root: {:?}",
                    other.map(|result| result.err())
                ));
                return problems;
            }
        };

        let unknown = pointers(&expect, "unknown");
        if decoded.unknowns() != unknown {
            problems.push(format!(
                "unknown pointers {:?}, expected {unknown:?}",
                decoded.unknowns()
            ));
        }
        let again = decoded.to_value().expect("the model serializes");
        if let Some(fields) = expect.get("fields").and_then(Value::as_object) {
            for (pointer, value) in fields {
                if again.pointer(pointer) != Some(value) {
                    problems.push(format!("{pointer} is {:?}, expected {value}", again.pointer(pointer)));
                }
            }
        }
        for pointer in pointers(&expect, "absent") {
            if again.pointer(&pointer).is_some() {
                problems.push(format!("{pointer} is set; an unset optional must stay absent"));
            }
        }

        let outcome = run.into_outcome::<Value>(root);
        match (expect["outcome"].as_str().expect("outcome"), outcome) {
            ("success", Ok(Outcome::Success(_))) => {}
            ("failed_with_report", Ok(Outcome::Failed { exit_code: failed, .. })) if failed == exit_code => {}
            ("error_document", Err(Error::Ocx(document))) if document.exit_code == exit_code => {}
            (expected, got) => problems.push(format!("outcome {expected} expected, got {got:?}")),
        }
        problems
    }

    #[test]
    fn every_case_decodes_to_its_expectation() {
        let mut cases: Vec<_> = std::fs::read_dir(vendored())
            .expect("the corpus directory exists")
            .map(|entry| entry.expect("a directory entry").path())
            .filter(|path| path.join("expect.json").is_file())
            .collect();
        cases.sort();
        assert!(
            cases.len() >= DECODE_FLOOR,
            "read {} cases, expected at least {DECODE_FLOOR}",
            cases.len()
        );

        let failures: Vec<_> = cases
            .iter()
            .filter_map(|case| {
                let problems = check(case);
                (!problems.is_empty()).then(|| {
                    format!(
                        "{}: {}",
                        case.file_name().and_then(|name| name.to_str()).unwrap_or("?"),
                        problems.join("; ")
                    )
                })
            })
            .collect();
        assert!(
            failures.is_empty(),
            "{} of {} cases disagree:\n{}",
            failures.len(),
            cases.len(),
            failures.join("\n")
        );
    }
}

mod spawn_cases {
    use super::*;

    /// The pairs of one list; a `null` value, which only `caller` may hold, reads as `None`.
    fn caller(value: &Value) -> Vec<(OsString, Option<OsString>)> {
        value
            .as_array()
            .expect("a list of pairs")
            .iter()
            .map(|pair| {
                let pair = pair.as_array().expect("a [key, value] pair");
                assert_eq!(pair.len(), 2, "a pair has a key and a value");
                (
                    OsString::from(pair[0].as_str().expect("a key")),
                    (!pair[1].is_null()).then(|| OsString::from(pair[1].as_str().expect("a value"))),
                )
            })
            .collect()
    }

    fn pairs(value: &Value) -> Vec<(OsString, OsString)> {
        caller(value)
            .into_iter()
            .map(|(key, value)| (key, value.expect("a value")))
            .collect()
    }

    #[test]
    fn child_environment_matches_every_case() {
        let document = json(&vendored().join("spawn/cases.json"));
        let cases = document["cases"].as_array().expect("a cases list");
        assert!(cases.len() >= SPAWN_FLOOR, "only {} spawn cases read", cases.len());

        let mut failures = Vec::new();
        for case in cases {
            let name = case["name"].as_str().expect("a case name");
            let binary = PathBuf::from(case["binary"].as_str().expect("a binary"));
            let mut actual = spawn::child_environment(pairs(&case["parent"]), &caller(&case["caller"]), &binary);
            let mut expected = pairs(&case["child"]);
            actual.sort();
            expected.sort();
            if actual != expected {
                failures.push(format!("{name}: expected {expected:?}, got {actual:?}"));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}

mod vendored_copy {
    use super::*;

    /// Every `PROVENANCE` line after the header is `<sha256>  <path>`.
    fn entries(dir: &Path) -> Vec<(String, String)> {
        let text = String::from_utf8(read(&dir.join("PROVENANCE"))).expect("PROVENANCE is UTF-8");
        text.lines()
            .filter_map(|line| line.split_once("  "))
            .filter(|(digest, _)| digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .map(|(digest, path)| (digest.to_owned(), path.to_owned()))
            .collect()
    }

    fn sha256_hex(path: &Path) -> String {
        use sha2::{Digest as _, Sha256};
        Sha256::digest(read(path))
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn files_below(dir: &Path, out: &mut Vec<String>, root: &Path) {
        for entry in std::fs::read_dir(dir).expect("a directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                files_below(&path, out, root);
            } else if path.file_name().is_some_and(|name| name != "PROVENANCE") {
                // PROVENANCE writes `/` on every platform.
                let relative = path.strip_prefix(root).expect("below root").to_string_lossy();
                out.push(relative.replace(std::path::MAIN_SEPARATOR, "/"));
            }
        }
    }

    #[test]
    fn provenance_names_the_commit_and_a_digest_per_file() {
        let dir = vendored();
        let header = String::from_utf8(read(&dir.join("PROVENANCE"))).expect("UTF-8");
        let commit = header
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("commit: "))
            .expect("a commit line");
        assert_eq!(commit.len(), 40, "the pinned commit is a full SHA");
        assert!(!entries(&dir).is_empty(), "PROVENANCE lists files");
    }

    #[test]
    fn vendored_files_match_their_provenance_digests() {
        let dir = vendored();
        let listed = entries(&dir);
        let mut on_disk = Vec::new();
        files_below(&dir, &mut on_disk, &dir);
        let mut names: Vec<_> = listed.iter().map(|(_, path)| path.clone()).collect();
        names.sort();
        on_disk.sort();
        assert_eq!(names, on_disk, "PROVENANCE lists exactly the vendored files");
        let drift: Vec<_> = listed
            .iter()
            .filter(|(digest, path)| &sha256_hex(&dir.join(path)) != digest)
            .map(|(_, path)| path.clone())
            .collect();
        assert!(drift.is_empty(), "files differ from their recorded digest: {drift:?}");
    }

    #[test]
    fn provenance_generator_equals_the_recorded_generator() {
        let manifest: toml::Table = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
            .expect("Cargo.toml")
            .parse()
            .expect("Cargo.toml is TOML");
        let record = manifest["package"]["metadata"]["ocx-sdk"]["sdkgen"]
            .as_str()
            .expect("an sdkgen record");
        let header = String::from_utf8(read(&vendored().join("PROVENANCE"))).expect("UTF-8");
        let generator = header
            .lines()
            .find_map(|line| line.strip_prefix("generator: "))
            .expect("a generator line");
        assert_eq!(
            generator, record,
            "the vendored corpus comes from the generator the crate records"
        );
    }
}
