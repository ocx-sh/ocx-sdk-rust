//! Runs every program of `examples/` and binds it to the page that shows it.
//!
//! A `rust-run` fence of the docs is the whole file `examples/<slug>.rs`, whose first line is `// doc: <slug>`.
//! The block after `<!-- output: <slug> -->` on that page is what the program prints. The README shows the
//! quickstart without the key line. Programs that need an `ocx` binary live in a `live` module and run under
//! `task test:integration`. The seeded package and the credential helper are shell scripts, hence Unix only.
#![cfg(unix)]
#![expect(
    clippy::expect_used,
    reason = "helpers outside `#[test]` fns, where `allow-expect-in-tests` does not reach"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ocx_sdk::{GlobalOptions, LockArgs, Ocx, Outcome, PackageCreateArgs, PackagePushArgs};

/// The registry the pages name. A test reaches it through an HTTP proxy, which is the local registry itself.
const PAGE_REGISTRY: &str = "registry.example.com";
const HELLO: &str = "registry.example.com/tools/hello:1.0.0";

/// One test per example, so a failure names the program, and the list `every_example_has_a_test` reads.
macro_rules! examples {
    ($($slug:ident),+ $(,)?) => {
        pub const SLUGS: &[&str] = &[$(stringify!($slug)),+];
        $(
            #[test]
            fn $slug() {
                crate::prints_what_its_page_shows(stringify!($slug));
            }
        )+
    };
}

mod examples {
    examples!(retry_transient, session_secret, upgrade_setters);

    pub mod live {
        examples!(
            args_bare,
            args_choice,
            args_pair,
            bootstrap_discover,
            ci_lock,
            errors_branch,
            project_add,
            project_lock,
            publish_login,
            publish_push,
            quickstart,
            retry_permanent,
            run_failure,
            run_package,
            session_offline,
            session_remove,
            stderr_handler,
        );

        #[test]
        fn ci_lock_fails_without_a_lock() {
            let sandbox = crate::Sandbox::new();
            std::fs::write(sandbox.work().join("ocx.toml"), "[tools]\n").expect("a project file");
            let run = sandbox.run("ci_lock");
            let stderr = String::from_utf8_lossy(&run.stderr);
            assert_eq!(run.status.code(), Some(1), "{stderr}");
            assert!(stderr.contains("ocx.lock"), "{stderr}");
        }
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn required(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set; run this through `task test:integration`"))
}

fn binding() -> Option<PathBuf> {
    std::env::var_os("OCX_SDK_TEST_BINARY").map(PathBuf::from)
}

/// The program cargo built beside this test binary (`target/<profile>/deps/docs-<hash>`).
fn program(slug: &str) -> PathBuf {
    let own = std::env::current_exe().expect("the test binary");
    let profile = own.ancestors().nth(2).expect("the profile directory");
    let program = profile
        .join("examples")
        .join(format!("{slug}{}", std::env::consts::EXE_SUFFIX));
    assert!(
        program.is_file(),
        "{} is not built; run `cargo build --examples --all-features`",
        program.display()
    );
    program
}

/// Empty directories for one run: the working directory, `OCX_HOME` and `DOCKER_CONFIG`.
struct Sandbox(tempfile::TempDir);

impl Sandbox {
    fn new() -> Self {
        let sandbox = Self(tempfile::tempdir().expect("a temp dir"));
        for name in ["work", "ocx-home", "docker", "bin"] {
            std::fs::create_dir(sandbox.0.path().join(name)).expect("a sandbox directory");
        }
        sandbox
    }

    fn work(&self) -> PathBuf {
        self.0.path().join("work")
    }

    /// What a run sees besides the inherited environment, which loses every `OCX_*` and proxy variable.
    fn environment(&self) -> Vec<(&'static str, String)> {
        let path = |name: &str| self.0.path().join(name).display().to_string();
        let mut search = vec![self.0.path().join("bin")];
        // The binding's `ocx` is found on `PATH`, as a reader's is, and not through `OCX_BINARY_PIN`.
        search.extend(binding().and_then(|binary| Some(binary.parent()?.to_owned())));
        search.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
        let search = std::env::join_paths(search).expect("a PATH");
        let mut environment = vec![
            ("PATH", search.to_string_lossy().into_owned()),
            ("OCX_HOME", path("ocx-home")),
            ("OCX_NO_CONFIG", "1".to_owned()),
            ("DOCKER_CONFIG", path("docker")),
            ("SHELL", "/bin/bash".to_owned()),
            ("REGISTRY_PASSWORD", "example-password".to_owned()),
            ("OCX_INSECURE_REGISTRIES", PAGE_REGISTRY.to_owned()),
        ];
        if let Ok(registry) = std::env::var("OCX_SDK_TEST_REGISTRY") {
            environment.push(("http_proxy", format!("http://{registry}")));
        }
        environment
    }

    fn run(&self, slug: &str) -> Output {
        let mut command = Command::new(program(slug));
        command.current_dir(self.work());
        for name in inherited_settings() {
            command.env_remove(name);
        }
        command.envs(self.environment()).output().expect("the example starts")
    }

    /// An SDK handle with the same environment as [`Sandbox::run`].
    fn ocx(&self) -> Ocx {
        let mut ocx = Ocx::new(required("OCX_SDK_TEST_BINARY")).expect("the binding's binary exists");
        for name in inherited_settings() {
            ocx = ocx.without_env(name);
        }
        for (name, value) in self.environment() {
            ocx = ocx.with_env(name, value);
        }
        ocx
    }

    /// Pushes the package the pages use: `bin/hello` prints `hello` and its first argument.
    fn push_hello(&self) {
        let dir = tempfile::tempdir().expect("a temp dir");
        let at = |name: &str| dir.path().join(name);
        std::fs::create_dir_all(at("content/bin")).expect("the content tree");
        std::fs::write(at("content/bin/hello"), "#!/bin/sh\necho \"hello $1\"\n").expect("the script");
        std::fs::set_permissions(at("content/bin/hello"), std::fs::Permissions::from_mode(0o755))
            .expect("the script is executable");
        std::fs::write(
            at("metadata.json"),
            r#"{"type":"bundle","version":1,"env":[{"key":"PATH","type":"path","value":"${installPath}/bin","visibility":"public"}]}"#,
        )
        .expect("the metadata");
        let ocx = self.ocx();
        ocx.package_create(
            &PackageCreateArgs::new(at("content"))
                .with_identifier(HELLO)
                .with_platform("any")
                .with_metadata(at("metadata.json"))
                .with_output(at("hello.tar.gz")),
        )
        .expect("the bundle is created");
        let layer = at("hello.tar.gz").display().to_string();
        let pushed = ocx
            .package_push(&PackagePushArgs::new().with_layers([layer]))
            .expect("the push runs");
        assert!(matches!(pushed, Outcome::Success(_)), "{pushed:?}");
    }

    /// Replaces what differs between machines: the binary's path, its build version, and digests.
    fn normalize(&self, printed: &str) -> String {
        let mut text = printed.to_owned();
        if let Some(binary) = binding() {
            let about = self.ocx().about().expect("the binding runs");
            text = text
                .replace(&binary.display().to_string(), "/usr/local/bin/ocx")
                .replace(&about.version, &required("OCX_SDK_TEST_CORE"));
        }
        let mut parts = text.split("sha256:");
        let mut out = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            out.push_str("sha256:<digest>");
            out.push_str(part.trim_start_matches(|c: char| c.is_ascii_hexdigit()));
        }
        out
    }

    /// A credential helper, so a login needs no plaintext store.
    fn add_credential_helper(&self) {
        let helper = self.0.path().join("bin/docker-credential-docs");
        std::fs::write(&helper, "#!/bin/sh\ncat >/dev/null\n").expect("the helper");
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).expect("the helper is executable");
        std::fs::write(self.0.path().join("docker/config.json"), r#"{"credsStore":"docs"}"#).expect("the config");
    }
}

/// The caller's variables that would change what an example does.
fn inherited_settings() -> Vec<String> {
    std::env::vars_os()
        .filter_map(|(name, _)| name.into_string().ok())
        .filter(|name| {
            (name.starts_with("OCX_") && !name.starts_with("OCX_SDK_TEST_"))
                || ["http_proxy", "no_proxy"].contains(&name.to_lowercase().as_str())
        })
        .collect()
}

/// Runs `examples/<slug>.rs` in an empty directory and compares its stdout with every output block of its page.
fn prints_what_its_page_shows(slug: &str) {
    let sandbox = Sandbox::new();
    let source = std::fs::read_to_string(root().join(format!("examples/{slug}.rs"))).expect("the example");
    if source.contains(HELLO) {
        sandbox.push_hello();
    }
    match slug {
        "publish_login" => sandbox.add_credential_helper(),
        "ci_lock" => {
            std::fs::write(sandbox.work().join("ocx.toml"), "[tools]\n").expect("a project file");
            let lock = sandbox
                .ocx()
                .with_globals(GlobalOptions::new().with_project(sandbox.work()));
            lock.lock(&LockArgs::new()).expect("an empty project locks");
        }
        _ => {}
    }
    let mut shown = Vec::new();
    for page in pages() {
        for (_, output) in outputs(&page).into_iter().filter(|(shown, _)| shown == slug) {
            shown.push((page.name.clone(), output));
        }
    }
    let run = sandbox.run(slug);
    assert!(
        run.status.success(),
        "examples/{slug}.rs, shown on {:?}, ended with {}:\n{}",
        shown.iter().map(|(page, _)| page).collect::<Vec<_>>(),
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );
    let printed = sandbox.normalize(&String::from_utf8_lossy(&run.stdout));
    assert!(
        !shown.is_empty(),
        "no page shows the output of `{slug}`; it printed:\n{printed}"
    );
    for (page, output) in &shown {
        assert_eq!(
            output.trim_end(),
            printed.trim_end(),
            "{page}: the output block of `{slug}` (left) is not what examples/{slug}.rs prints (right)"
        );
    }
}

/// A Markdown file, named relative to the repository.
struct Page {
    name: String,
    text: String,
}

fn pages() -> Vec<Page> {
    fn collect(dir: &Path, out: &mut Vec<Page>) {
        for entry in std::fs::read_dir(dir).expect("a docs directory") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                collect(&path, out);
            } else if path.extension().is_some_and(|extension| extension == "md") {
                out.push(Page {
                    name: path
                        .strip_prefix(root())
                        .expect("a repository path")
                        .display()
                        .to_string(),
                    text: std::fs::read_to_string(&path).expect("a page"),
                });
            }
        }
    }
    let mut out = Vec::new();
    collect(&root().join("docs"), &mut out);
    out
}

fn sources() -> BTreeMap<String, String> {
    std::fs::read_dir(root().join("examples"))
        .expect("the examples directory")
        .map(|entry| {
            let path = entry.expect("a directory entry").path();
            let slug = path.file_stem().expect("a file name").to_string_lossy().into_owned();
            (slug, std::fs::read_to_string(&path).expect("an example"))
        })
        .collect()
}

/// The bodies of the fences whose info string is `info`.
fn fences(text: &str, info: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.strip_prefix("```") == Some(info) {
            let body: Vec<&str> = lines.by_ref().take_while(|line| *line != "```").collect();
            found.push(body.join("\n"));
        }
    }
    found
}

/// Each `<!-- output: <slug> -->` line's slug, with the body of the `text` fence after it.
fn outputs(page: &Page) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut rest = page.text.as_str();
    while let Some((_, after)) = rest.split_once("<!-- output: ") {
        let (slug, after) = after.split_once(" -->").expect("a closed output marker");
        let block = after
            .strip_prefix("\n```text\n")
            .and_then(|block| block.split_once("\n```"));
        found.push((
            slug.to_owned(),
            block.map(|(body, _)| body.to_owned()).unwrap_or_default(),
        ));
        rest = after;
    }
    found
}

/// Every disagreement between the pages and the examples, each naming the page or file.
fn check(pages: &[Page], sources: &BTreeMap<String, String>) -> Vec<String> {
    let mut problems = Vec::new();
    let mut shown = BTreeSet::new();
    let mut printed = BTreeSet::new();
    for page in pages {
        // `fences` reads only the exact form, so any other one would go unchecked.
        for line in page.text.lines().filter(|line| *line != "```rust-run") {
            let line = line.trim_start();
            let info = line.trim_start_matches(['`', '~']);
            if info.len() < line.len() && info.trim_start().starts_with("rust-run") {
                problems.push(format!("{}: write `{line}` as an unindented ```rust-run", page.name));
            }
        }
        for body in fences(&page.text, "rust-run") {
            let Some(slug) = body.lines().next().and_then(|line| line.strip_prefix("// doc: ")) else {
                problems.push(format!(
                    "{}: a rust-run fence has no `// doc: <slug>` first line",
                    page.name
                ));
                continue;
            };
            match sources.get(slug) {
                None => problems.push(format!("{}: no examples/{slug}.rs", page.name)),
                Some(source) if source.trim_end() != body.trim_end() => {
                    problems.push(format!("{}: the fence differs from examples/{slug}.rs", page.name));
                }
                Some(_) => {}
            }
            shown.insert(slug.to_owned());
        }
        for (slug, body) in outputs(page) {
            if body.is_empty() {
                problems.push(format!(
                    "{}: no `text` fence follows the output marker of `{slug}`",
                    page.name
                ));
            }
            if !sources.contains_key(&slug) {
                problems.push(format!("{}: an output marker names no examples/{slug}.rs", page.name));
            }
            printed.insert(slug);
        }
    }
    for slug in sources.keys() {
        if !shown.contains(slug) {
            problems.push(format!("examples/{slug}.rs is on no page"));
        }
        if !printed.contains(slug) {
            problems.push(format!("no page shows the output of examples/{slug}.rs"));
        }
    }
    problems
}

#[test]
fn every_page_shows_the_example_files() {
    let problems = check(&pages(), &sources());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_example_has_a_test() {
    let tested: BTreeSet<&str> = examples::SLUGS.iter().chain(examples::live::SLUGS).copied().collect();
    let sources = sources();
    let files: BTreeSet<&str> = sources.keys().map(String::as_str).collect();
    assert_eq!(tested, files, "left: the lists in tests/docs.rs, right: examples/");
}

#[test]
fn the_readme_shows_the_quickstart() {
    let readme = std::fs::read_to_string(root().join("README.md")).expect("the README");
    let sources = sources();
    let (_, quickstart) = sources["quickstart"].split_once('\n').expect("a key line");
    assert_eq!(fences(&readme, "rust,no_run"), [quickstart.trim_end()]);
}

/// `check` over one page and one example named `pair`.
fn problems(page: &str, source: &str) -> Vec<String> {
    let page = Page {
        name: "docs/x.md".to_owned(),
        text: page.to_owned(),
    };
    check(&[page], &BTreeMap::from([("pair".to_owned(), source.to_owned())]))
}

const PAIR: &str = "// doc: pair\nlet x = 1;\n";
const PAGE: &str = "```rust-run\n// doc: pair\nlet x = 1;\n```\n\n<!-- output: pair -->\n```text\n1\n```\n";

#[test]
fn a_matching_page_is_clean() {
    assert_eq!(problems(PAGE, PAIR), Vec::<String>::new());
}

#[test]
fn a_changed_example_is_reported_with_its_page() {
    let found = problems(PAGE, "// doc: pair\nlet x = 2;\n");
    assert_eq!(found, ["docs/x.md: the fence differs from examples/pair.rs"]);
}

#[test]
fn a_fence_without_a_key_or_a_file_is_reported() {
    let page = format!("{PAGE}```rust-run\nlet x = 1;\n```\n```rust-run\n// doc: gone\n```\n");
    let found = problems(&page, PAIR);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].contains("no `// doc: <slug>`"), "{found:?}");
    assert!(found[1].contains("no examples/gone.rs"), "{found:?}");
}

#[test]
fn a_fence_in_another_form_is_reported() {
    for opening in [" ```rust-run", "~~~rust-run", "```rust-run title=x", "``` rust-run"] {
        let found = problems(&format!("{PAGE}{opening}\nlet x = 2;\n"), PAIR);
        assert_eq!(found.len(), 1, "{opening}: {found:?}");
    }
}

#[test]
fn every_output_block_is_read() {
    let again = "<!-- output: pair -->\n```text\n2\n```\n<!-- output: gone -->\n```text\n3\n```\n";
    let page = Page {
        name: "docs/x.md".to_owned(),
        text: format!("{PAGE}{again}"),
    };
    let bodies: Vec<String> = outputs(&page).into_iter().map(|(_, body)| body).collect();
    assert_eq!(bodies, ["1", "2", "3"]);
    let found = problems(&page.text, PAIR);
    assert_eq!(found, ["docs/x.md: an output marker names no examples/gone.rs"]);
}

#[test]
fn an_example_without_a_page_or_an_output_is_reported() {
    assert_eq!(problems("", PAIR).len(), 2);
    let no_block = PAGE.replace("```text\n1\n```\n", "");
    let found = problems(&no_block, PAIR);
    assert!(found[0].contains("no `text` fence follows"), "{found:?}");
}

#[test]
fn digests_are_replaced() {
    let digest = format!("a sha256:{}, b", "0f".repeat(32));
    assert_eq!(Sandbox::new().normalize(&digest), "a sha256:<digest>, b");
}
