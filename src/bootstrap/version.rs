//! Core `X.Y.Z` version comparison: pre-release and build parts are ignored on both sides.

/// The numeric core of a version.
pub(super) type Core = (u64, u64, u64);

/// Parses the core of `version`, dropping a `-pre-release` and a `+build` part.
/// `None` when what remains is not three dot-separated decimal numbers.
pub(super) fn parse_core(version: &str) -> Option<Core> {
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|part| {
        // `u64::from_str` accepts a leading `+`, so the digits are checked first.
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        part.parse::<u64>().ok()
    });
    let core = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(core)
}
