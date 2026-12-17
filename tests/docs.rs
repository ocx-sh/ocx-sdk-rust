//! Binds every `rust-run` fence of the docs to a compiled example.
//!
//! A fence starts with `// doc: <slug>`. Its body equals the region of `tests/docs/<slug>.rs` between the lines
//! `// doc-begin` and `// doc-end`, and that file declares the same key in its first ten lines. Examples that
//! need an `ocx` binary live in a `live` module and run under the `integration` nextest profile.
#![expect(
    clippy::expect_used,
    reason = "helpers outside `#[test]` fns, where `allow-expect-in-tests` does not reach"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

// One module per `tests/docs/<slug>.rs`; each holds the example its page shows.
#[cfg(feature = "bootstrap")]
#[path = "docs/bootstrap_discover.rs"]
mod bootstrap_discover;
#[cfg(feature = "bootstrap")]
#[path = "docs/ci_lock.rs"]
mod ci_lock;
#[path = "docs/errors_branch.rs"]
mod errors_branch;
#[path = "docs/quickstart.rs"]
mod quickstart;
#[path = "docs/retry_permanent.rs"]
mod retry_permanent;
#[path = "docs/retry_transient.rs"]
mod retry_transient;
#[path = "docs/session_offline.rs"]
mod session_offline;
#[path = "docs/session_remove.rs"]
mod session_remove;
#[path = "docs/session_secret.rs"]
mod session_secret;
#[path = "docs/stderr_handler.rs"]
mod stderr_handler;

const KEY_LINES: usize = 10;

/// One fenced example found in a page.
struct Fence {
    page: PathBuf,
    slug: Option<String>,
    body: String,
}

fn key(line: &str) -> Option<String> {
    line.trim().strip_prefix("// doc:").map(|slug| slug.trim().to_owned())
}

/// The `rust-run` fences of one page, with the key line removed from the body.
fn fences(page: &Path, text: &str) -> Vec<Fence> {
    let mut found = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.trim_start().starts_with("```rust-run") {
            let body: Vec<&str> = lines
                .by_ref()
                .take_while(|line| !line.trim_start().starts_with("```"))
                .collect();
            let slug = body.first().and_then(|first| key(first));
            let rest = body.get(usize::from(slug.is_some())..).unwrap_or_default();
            found.push(Fence {
                page: page.to_owned(),
                slug,
                body: rest.join("\n"),
            });
        }
    }
    found
}

/// The slug and region of one example module.
struct Module {
    slug: Option<String>,
    region: String,
}

fn module(text: &str) -> Module {
    let slug = text.lines().take(KEY_LINES).find_map(key);
    let region: Vec<&str> = text
        .lines()
        .skip_while(|line| line.trim() != "// doc-begin")
        .skip(1)
        .take_while(|line| line.trim() != "// doc-end")
        .collect();
    Module {
        slug,
        region: region.join("\n"),
    }
}

/// Every disagreement between the fences and the modules, each naming the page or file.
fn check(fences: &[Fence], modules: &BTreeMap<String, Module>) -> Vec<String> {
    let mut problems = Vec::new();
    let mut keys = Vec::new();
    for fence in fences {
        let Some(slug) = &fence.slug else {
            problems.push(format!(
                "{}: a rust-run fence has no `// doc: <slug>` first line",
                fence.page.display()
            ));
            continue;
        };
        keys.push(slug.clone());
        match modules.get(slug) {
            None => problems.push(format!(
                "{}: no tests/docs/{slug}.rs for fence `{slug}`",
                fence.page.display()
            )),
            Some(module) if module.slug.as_deref() != Some(slug) => {
                problems.push(format!(
                    "tests/docs/{slug}.rs does not declare `// doc: {slug}` in its first {KEY_LINES} lines"
                ));
            }
            Some(module) if module.region.trim() != fence.body.trim() => {
                problems.push(format!(
                    "{}: fence `{slug}` differs from the marked region of tests/docs/{slug}.rs",
                    fence.page.display()
                ));
            }
            Some(_) => {}
        }
    }
    for slug in modules.keys() {
        if !keys.contains(slug) {
            problems.push(format!("tests/docs/{slug}.rs has no fence with key `{slug}`"));
        }
    }
    problems
}

fn pages(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            pages(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            out.push(path);
        }
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn real_fences() -> Vec<Fence> {
    let mut files = vec![root().join("README.md")];
    pages(&root().join("docs"), &mut files);
    files
        .iter()
        .flat_map(|file| fences(file, &std::fs::read_to_string(file).expect("a doc page")))
        .collect()
}

fn real_modules() -> BTreeMap<String, Module> {
    let mut modules = BTreeMap::new();
    for entry in std::fs::read_dir(root().join("tests/docs"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let path = entry.path();
        if path.extension().is_some_and(|extension| extension == "rs") {
            let slug = path.file_stem().expect("a file name").to_string_lossy().into_owned();
            modules.insert(slug, module(&std::fs::read_to_string(&path).expect("a module")));
        }
    }
    modules
}

#[test]
fn every_fence_and_module_pair_up_by_key_with_equal_bodies() {
    let problems = check(&real_fences(), &real_modules());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_quickstart_carries_a_runnable_example() {
    let quickstart = root().join("docs/guide/quickstart.md");
    let text = std::fs::read_to_string(&quickstart).expect("the quickstart page");
    assert!(
        !fences(&quickstart, &text).is_empty(),
        "docs/guide/quickstart.md has no `rust-run` fence; every tutorial shows a tested example"
    );
}

#[test]
fn a_fence_without_a_key_is_reported() {
    let page = Path::new("docs/x.md");
    let found = fences(page, "```rust-run\nlet x = 1;\n```\n");
    let problems = check(&found, &BTreeMap::new());
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].contains("docs/x.md") && problems[0].contains("no `// doc:"),
        "{problems:?}"
    );
}

#[test]
fn a_module_without_a_fence_is_reported() {
    let mut modules = BTreeMap::new();
    modules.insert(
        "orphan".to_owned(),
        module("// doc: orphan\n// doc-begin\nlet x = 1;\n// doc-end\n"),
    );
    let problems = check(&[], &modules);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("orphan"), "{problems:?}");
}

#[test]
fn a_fence_and_module_with_different_bodies_are_reported_by_slug() {
    let page = Path::new("docs/x.md");
    let found = fences(page, "```rust-run\n// doc: pair\nlet x = 1;\n```\n");
    let mut modules = BTreeMap::new();
    modules.insert(
        "pair".to_owned(),
        module("// doc: pair\n// doc-begin\nlet x = 2;\n// doc-end\n"),
    );
    let problems = check(&found, &modules);
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].contains("differs") && problems[0].contains("pair"),
        "{problems:?}"
    );
}

#[test]
fn a_module_that_declares_another_key_is_reported() {
    let page = Path::new("docs/x.md");
    let found = fences(page, "```rust-run\n// doc: pair\nlet x = 1;\n```\n");
    let mut modules = BTreeMap::new();
    modules.insert(
        "pair".to_owned(),
        module("// doc: other\n// doc-begin\nlet x = 1;\n// doc-end\n"),
    );
    assert_eq!(check(&found, &modules).len(), 1);
}

#[test]
fn a_matching_pair_is_clean() {
    let page = Path::new("docs/x.md");
    let found = fences(page, "```rust-run\n// doc: pair\nlet x = 1;\n```\n");
    let mut modules = BTreeMap::new();
    modules.insert(
        "pair".to_owned(),
        module("// doc: pair\n// doc-begin\nlet x = 1;\n// doc-end\n"),
    );
    assert!(check(&found, &modules).is_empty());
}
