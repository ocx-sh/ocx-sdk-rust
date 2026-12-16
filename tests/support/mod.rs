//! Helpers shared by the bootstrap tests: fake `ocx` binaries, environment snapshots, and the fixture server.

pub mod archive;
#[cfg(windows)]
pub mod fake;
pub mod server;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// The contract map a fake `ocx` reports in its version document.
#[derive(Clone, Debug)]
pub struct ContractMap {
    pub errors: i64,
    pub commands: BTreeMap<String, i64>,
    pub reports: BTreeMap<String, i64>,
}

impl ContractMap {
    /// Exactly the versions of the generated `contract` module.
    pub fn matching() -> Self {
        Self {
            errors: i64::from(ocx_sdk::contract::ERRORS),
            commands: ocx_sdk::contract::COMMANDS
                .iter()
                .map(|(name, version)| ((*name).to_owned(), i64::from(*version)))
                .collect(),
            reports: ocx_sdk::contract::REPORTS
                .iter()
                .map(|(name, version)| ((*name).to_owned(), i64::from(*version)))
                .collect(),
        }
    }

    /// The same map with a different error-document version.
    pub fn with_errors(mut self, version: i64) -> Self {
        self.errors = version;
        self
    }

    /// The same map with one command at another version.
    pub fn with_command(mut self, name: &str, version: i64) -> Self {
        self.commands.insert(name.to_owned(), version);
        self
    }

    /// The same map without one report root.
    pub fn without_report(mut self, name: &str) -> Self {
        self.reports.remove(name);
        self
    }

    /// The same map with an entry the generated module does not know; additive, so it must be accepted.
    pub fn with_extra(mut self) -> Self {
        self.commands.insert("future-command".to_owned(), 1);
        self.reports.insert("FutureReport".to_owned(), 1);
        self
    }

    fn to_json(&self) -> Value {
        json!({ "errors": self.errors, "commands": self.commands, "reports": self.reports })
    }
}

/// The version document a fake `ocx` prints for `ocx --format json version`.
pub fn version_document(version: &str, contract: &ContractMap) -> String {
    json!({
        "schema_version": ocx_sdk::contract::report_version("VersionData"),
        "version": version,
        "contract": contract.to_json(),
    })
    .to_string()
}

/// The file name of the `ocx` binary on this host.
pub fn exe_name() -> &'static str {
    if cfg!(windows) { "ocx.exe" } else { "ocx" }
}

/// The release archive name the host row of a fixture manifest carries: the formats the installer reads here.
pub const ARCHIVE: &str = if cfg!(windows) { "ocx.zip" } else { "ocx.tar.gz" };

/// The route the fixture server serves [`ARCHIVE`] at.
pub const ARCHIVE_PATH: &str = if cfg!(windows) { "/ocx.zip" } else { "/ocx.tar.gz" };

/// An archive in the host's release format holding `binary` as its one `ocx` member, written to `dest`.
pub fn pack(binary: &Path, dest: &Path) -> PathBuf {
    if cfg!(windows) {
        archive::zip_with_binary(binary, dest)
    } else {
        archive::tar_gz_with_binary(binary, dest)
    }
}

/// A fake `ocx` at `path` that answers `--format=json version` with `version` and `contract`. With `log`, every call
/// appends its arguments there. A shell shim on Unix; on Windows a real executable, since a script cannot be `ocx.exe`.
pub fn write_fake_at(path: &Path, version: &str, contract: &ContractMap, log: Option<&Path>) {
    write_fake_raw(path, &version_document(version, contract), log, None);
}

/// [`write_fake_at`] with `doc` printed verbatim as the answer, and with `marker`, a file every run creates.
pub fn write_fake_raw(path: &Path, doc: &str, log: Option<&Path>, marker: Option<&Path>) {
    #[cfg(unix)]
    {
        use std::io::Write as _;
        use std::os::unix::fs::PermissionsExt as _;

        std::fs::create_dir_all(path.parent().expect("the shim has a directory")).expect("the shim directory");
        let record = log.map_or_else(String::new, |log| {
            format!("printf '%s\\n' \"$*\" >> '{}'\n", log.display())
        });
        let touch = marker.map_or_else(String::new, |marker| format!("touch '{}'\n", marker.display()));
        let script = format!(
            "#!/bin/sh\n{record}{touch}case \"$*\" in\n  '--format=json version') cat <<'DOC'\n{doc}\nDOC\n  ;;\n  *) echo \"unexpected call: $*\" >&2; exit 64 ;;\nesac\n",
        );
        let mut file = std::fs::File::create(path).expect("create the shim");
        file.write_all(script.as_bytes()).expect("write the shim");
        file.sync_all().expect("sync the shim");
        drop(file);
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod the shim");
    }
    #[cfg(windows)]
    {
        let (log, marker) = (
            log.map(|log| log.display().to_string()),
            marker.map(|marker| marker.display().to_string()),
        );
        let mut settings = vec![("doc", doc)];
        settings.extend(log.as_deref().map(|log| ("log", log)));
        settings.extend(marker.as_deref().map(|marker| ("marker", marker)));
        fake::write(path, &settings);
    }
}

/// A fake `ocx` named like the real one in `dir`, logging every call to `calls.log` there.
pub fn write_fake_ocx(dir: &Path, version: &str, contract: &ContractMap) -> PathBuf {
    let path = dir.join(exe_name());
    write_fake_at(&path, version, contract, Some(&dir.join("calls.log")));
    path
}

/// Writes the `source.json` an install leaves beside `binary`, naming the binary's real hash.
pub fn record_source(binary: &Path) {
    let digest = archive::sha256_hex(&std::fs::read(binary).expect("the binary to record"));
    let record =
        json!({ "archive_sha256": digest, "binary_sha256": digest, "url": "https://example.invalid/ocx.tar.gz" });
    std::fs::write(binary.with_file_name("source.json"), record.to_string()).expect("write source.json");
}

/// A temporary directory that is owner-only whatever the umask of the test run: the cache refuses a root that is
/// writable by its group, and `tempfile` follows the umask.
pub struct TempDir(tempfile::TempDir);

impl TempDir {
    pub fn new() -> std::io::Result<Self> {
        let dir = tempfile::TempDir::new()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(Self(dir))
    }
}

impl std::ops::Deref for TempDir {
    type Target = tempfile::TempDir;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Makes the layout directories below `root` owner-only, as the SDK creates them; the cache read path refuses a
/// group- or world-writable `ocx-sdk` or `v1`, whatever the umask of the test run. Nothing to do off Unix.
pub fn private_layout(root: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let sdk = root.join("ocx-sdk");
        for directory in [sdk.clone(), sdk.join("v1")] {
            std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).expect("chmod the layout");
        }
    }
    #[cfg(not(unix))]
    let _ = root;
}

/// Makes `link` a directory link to `target`: a symlink on Unix, a junction on Windows, which needs no privilege.
pub fn link_dir(link: &Path, target: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).expect("create the symlink");
    #[cfg(windows)]
    {
        // `mklink` reads a `/` as a switch; rebuilding the path from its components leaves only `\`.
        let link: PathBuf = link.components().collect();
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(target)
            .stdout(std::process::Stdio::null())
            .status()
            .expect("run cmd.exe");
        assert!(status.success(), "mklink /J {link:?} {target:?}");
    }
}

/// Sets the modification time of a file or directory; `File::open` cannot open a directory on Windows.
pub fn set_modified(path: &Path, time: std::time::SystemTime) {
    #[cfg(unix)]
    let file = std::fs::File::open(path).expect("open the path");
    #[cfg(windows)]
    let file = {
        use std::os::windows::fs::OpenOptionsExt as _;
        // FILE_WRITE_ATTRIBUTES, and FILE_FLAG_BACKUP_SEMANTICS so a directory opens.
        std::fs::OpenOptions::new()
            .access_mode(0x100)
            .custom_flags(0x0200_0000)
            .open(path)
            .expect("open the path")
    };
    file.set_modified(time).expect("set the modification time");
}

/// `path` with links resolved, which is how the cache hands paths back: on Windows `\\?\C:\..` where a temp directory
/// is `C:\..`. Compare paths through this when one side came from the cache.
pub fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).expect("the path exists")
}

/// The calls a fake `ocx` in `dir` has received, one line per call.
pub fn calls(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("calls.log"))
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// An environment snapshot from literal pairs.
pub fn env(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    pairs
        .iter()
        .map(|(key, value)| (OsString::from(key), OsString::from(value)))
        .collect()
}

/// The release target the cache directory is keyed by on this host, msvc standing in for gnullvm.
pub fn host_target() -> &'static str {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "x86_64-unknown-linux-gnu"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "aarch64-unknown-linux-gnu"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "aarch64-apple-darwin"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "x86_64-apple-darwin"
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "x86_64-pc-windows-msvc"
    } else {
        "aarch64-pc-windows-msvc"
    }
}

/// The cache directory of one installed version below `root`.
pub fn cache_entry(root: &Path, version: &str) -> PathBuf {
    root.join("ocx-sdk").join("v1").join(version).join(host_target())
}

/// A manifest with one stable row for this host, as the installers read it.
pub fn dist_for_host(version: &str, filename: &str, url: &str, sha256: &str) -> String {
    json!({
        "schema": 1,
        "latest": { "version": version, "channel": "stable" },
        "latest_next": null,
        "releases": [{
            "version": version, "channel": "stable", "tag": format!("v{version}"),
            "target": host_target(), "filename": filename, "sha256": sha256, "url": url,
        }],
    })
    .to_string()
}

/// A fixture server serving a manifest for `version` and an archive of `shim` in the host's release format.
pub fn serve_release(version: &str, shim: &Path, work: &Path) -> server::FixtureServer {
    let archive = pack(shim, &work.join(ARCHIVE));
    let bytes = std::fs::read(archive).expect("the archive");
    let digest = archive::sha256_hex(&bytes);
    server::FixtureServer::start_with(|base| {
        vec![
            server::Route::ok(
                "/dist.json",
                dist_for_host(version, ARCHIVE, &format!("{base}{ARCHIVE_PATH}"), &digest),
            ),
            server::Route::ok(ARCHIVE_PATH, bytes),
        ]
    })
}
