//! The release target of this host, and the gnullvm-to-msvc stand-in.

use super::Error;

/// The release target triple for an operating system and architecture, as `std::env::consts` names them.
/// Windows maps to msvc: the release pipeline's gnullvm build is published under that name.
pub(super) fn target_for(os: &str, arch: &str) -> Result<&'static str, Error> {
    Ok(match (os, arch) {
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        ("windows", "aarch64") => "aarch64-pc-windows-msvc",
        _ => {
            return Err(Error::UnsupportedPlatform {
                os: os.to_owned(),
                arch: arch.to_owned(),
            });
        }
    })
}

/// The release target of the running host.
pub(super) fn host() -> Result<&'static str, Error> {
    target_for(std::env::consts::OS, std::env::consts::ARCH)
}

/// A manifest target with gnullvm replaced by msvc, so a gnullvm row matches the msvc target of [`host`].
pub(super) fn canonical(target: &str) -> String {
    target
        .strip_suffix("-gnullvm")
        .map_or_else(|| target.to_owned(), |head| format!("{head}-msvc"))
}
