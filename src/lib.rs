#![doc = include_str!("../README.md")]
#![doc(html_playground_url = "https://play.rust-lang.org/")]

// The generator's own `lib.rs` decides the public surface; a hand-picked re-export list would drift from it.
#[path = "generated/lib.rs"]
mod generated;

pub use generated::*;

// Lets the in-crate tests share `tests/support` with the integration tests, which name the crate `ocx_sdk`.
#[cfg(test)]
extern crate self as ocx_sdk;

pub mod retry;
pub mod session;

#[cfg(feature = "bootstrap")]
pub mod bootstrap;

// The module is named `conformance` so the nextest filters `test(conformance::decode)` and
// `test(conformance::spawn)` select it.
#[cfg(test)]
#[path = "conformance_tests.rs"]
mod conformance;

// The doctests that pin the root surface: open enums, and the names, methods, literals and impls a caller cannot reach.
#[cfg(doctest)]
mod surface;
