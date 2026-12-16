//! Builds the Windows fake `ocx` from `fake_ocx.rs`: one `rustc` run per source revision, shared by every test
//! process, then a copy per fake with its settings appended. Used on Windows only.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const SOURCE: &str = include_str!("fake_ocx.rs");

/// The compiled fake with no settings. Compiled below the system temp directory under a name derived from the
/// source, into a per-process file renamed into place, so concurrent test processes never read a half-written file.
fn base() -> &'static Path {
    static BASE: OnceLock<PathBuf> = OnceLock::new();
    BASE.get_or_init(|| {
        let digest = {
            use sha2::{Digest as _, Sha256};
            Sha256::digest(SOURCE.as_bytes())
                .iter()
                .take(8)
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        };
        let dir = std::env::temp_dir().join(format!("ocx-sdk-fake-{digest}"));
        let target = dir.join("fake.exe");
        if !target.is_file() {
            std::fs::create_dir_all(&dir).expect("the fake's build directory");
            let id = std::process::id();
            let (source, staged) = (dir.join(format!("fake-{id}.rs")), dir.join(format!("fake-{id}.exe")));
            std::fs::write(&source, SOURCE).expect("write the fake's source");
            let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
            let status = std::process::Command::new(rustc)
                .args(["--edition", "2021", "-o"])
                .arg(&staged)
                .arg(&source)
                .status()
                .expect("run rustc for the fake ocx");
            assert!(status.success(), "rustc could not build the fake ocx");
            // A concurrent process may have placed the same file first; that copy is as good.
            let placed = std::fs::rename(&staged, &target);
            assert!(placed.is_ok() || target.is_file(), "place the fake ocx: {placed:?}");
            let _ = std::fs::remove_file(&staged);
            let _ = std::fs::remove_file(&source);
        }
        target
    })
}

/// Writes a fake `ocx` at `path` that carries `settings`; see `fake_ocx.rs` for the keys.
pub fn write(path: &Path, settings: &[(&str, &str)]) {
    let mut text = String::new();
    for (key, value) in settings {
        assert!(!value.contains('\n'), "a setting is one line");
        text.push_str(&format!("{key}={value}\n"));
    }
    let mut bytes = std::fs::read(base()).expect("the compiled fake ocx");
    bytes.extend_from_slice(text.as_bytes());
    bytes.extend_from_slice(&(text.len() as u64).to_le_bytes());
    bytes.extend_from_slice(b"OCXFAKE1");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("the fake's directory");
    }
    std::fs::write(path, bytes).expect("write the fake ocx");
}
