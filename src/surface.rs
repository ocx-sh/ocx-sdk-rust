//! What a caller can and cannot write against the root of this crate; `tests/api.rs` holds the positive half.
//!
//! Two kinds of doctest, both run by `cargo test --doc`.
//!
//! - A passing snippet with `#![deny(unreachable_patterns)]` lists every current variant of an enum and then `_`. It
//!   compiles while the enum is `#[non_exhaustive]`, so a new variant is not a break. Remove the attribute and the
//!   `_` arm turns unreachable, which the lint denies: the snippet fails for exactly that reason.
//! - A `compile_fail,E….` snippet is a privacy case, a name, a method, a literal or an impl the crate does not
//!   offer, or a type case, a value a setter refuses. Stable rustdoc checks only that the snippet does not compile;
//!   nightly also checks the named error code.
//!   `scripts/compile_fail_check.py` (task `rust:compile-fail`) compiles each one on stable and fails unless every
//!   error it reports carries the pinned code, so a snippet needs exactly one error.

// Passing snippets: the enums that must stay open.

/// `Error` stays open.
///
/// ```
/// #![deny(unreachable_patterns)]
/// use ocx_sdk::Error;
/// fn name(error: &Error) -> &'static str {
///     match error {
///         Error::BinaryNotFound => "binary not found",
///         Error::Spawn(_) => "spawn",
///         Error::Ocx(_) => "ocx",
///         Error::Exited { .. } => "exited",
///         Error::ContractMismatch { .. } => "contract mismatch",
///         Error::Unsupported { .. } => "unsupported",
///         Error::InvalidArgument { .. } => "invalid argument",
///         Error::Decode(_) => "decode",
///         Error::OutputTooLarge { .. } => "output too large",
///         Error::Cancelled => "cancelled",
///         Error::TimedOut { .. } => "timed out",
///         _ => "other",
///     }
/// }
/// ```
#[cfg(doctest)]
struct ErrorStaysOpen;

/// `Outcome` stays open.
///
/// ```
/// #![deny(unreachable_patterns)]
/// use ocx_sdk::Outcome;
/// fn name<R>(outcome: &Outcome<R>) -> &'static str {
///     match outcome {
///         Outcome::Success(_) => "success",
///         Outcome::Failed { .. } => "failed",
///         _ => "other",
///     }
/// }
/// ```
#[cfg(doctest)]
struct OutcomeStaysOpen;

/// A generated report enum stays open; `tests/api.rs` checks that every one carries the attribute.
///
/// ```
/// #![deny(unreachable_patterns)]
/// use ocx_sdk::types::PathKind;
/// fn name(kind: &PathKind) -> &'static str {
///     match kind {
///         PathKind::Package => "package",
///         PathKind::Shim => "shim",
///         PathKind::Unknown(_) => "unknown",
///         _ => "other",
///     }
/// }
/// ```
#[cfg(doctest)]
struct ReportEnumStaysOpen;

/// The bootstrap `Error` stays open.
///
/// ```
/// #![deny(unreachable_patterns)]
/// use ocx_sdk::bootstrap::Error;
/// fn name(error: &Error) -> &'static str {
///     match error {
///         Error::NotFound { .. } => "not found",
///         Error::PinRejected { .. } => "pin rejected",
///         Error::Incompatible { .. } => "incompatible",
///         Error::NotHttps { .. } => "not https",
///         Error::UrlCredentials { .. } => "url credentials",
///         Error::Network { .. } => "network",
///         Error::Proxy { .. } => "proxy",
///         Error::CaBundle { .. } => "ca bundle",
///         Error::Http { .. } => "http",
///         Error::Manifest { .. } => "manifest",
///         Error::NoRelease { .. } => "no release",
///         Error::ChecksumMismatch { .. } => "checksum mismatch",
///         Error::TooLarge { .. } => "too large",
///         Error::UnsupportedPlatform { .. } => "unsupported platform",
///         Error::UnsupportedArchive { .. } => "unsupported archive",
///         Error::Archive { .. } => "archive",
///         Error::Cache { .. } => "cache",
///         Error::Io { .. } => "io",
///         _ => "other",
///     }
/// }
/// ```
#[cfg(all(doctest, feature = "bootstrap"))]
struct BootstrapErrorStaysOpen;

/// `Source` stays open.
///
/// ```
/// #![deny(unreachable_patterns)]
/// use ocx_sdk::bootstrap::Source;
/// fn name(source: Source) -> &'static str {
///     match source {
///         Source::Pin => "pin",
///         Source::Path => "path",
///         Source::Cache => "cache",
///         Source::Download => "download",
///         _ => "other",
///     }
/// }
/// ```
#[cfg(all(doctest, feature = "bootstrap"))]
struct SourceStaysOpen;

/// `Channel` stays open.
///
/// ```
/// #![deny(unreachable_patterns)]
/// use ocx_sdk::bootstrap::Channel;
/// fn name(channel: Channel) -> &'static str {
///     match channel {
///         Channel::Stable => "stable",
///         Channel::Next => "next",
///         _ => "other",
///     }
/// }
/// ```
#[cfg(all(doctest, feature = "bootstrap"))]
struct ChannelStaysOpen;

// Failing snippets: modules a caller cannot name.

/// The `commands` module is not nameable; its items sit at the root.
///
/// ```compile_fail,E0603
/// use ocx_sdk::commands::LoginArgs;
/// ```
#[cfg(doctest)]
struct NamedCommands;

/// The `runtime` module is not nameable; its items sit at the root.
///
/// ```compile_fail,E0603
/// use ocx_sdk::runtime::Ocx;
/// ```
#[cfg(doctest)]
struct NamedRuntime;

/// The `spawn` module is not nameable.
///
/// ```compile_fail,E0603
/// use ocx_sdk::spawn::child_environment;
/// ```
#[cfg(doctest)]
struct NamedSpawn;

/// The `wire` module is not nameable.
///
/// ```compile_fail,E0603
/// use ocx_sdk::wire::Argv;
/// ```
#[cfg(doctest)]
struct NamedWire;

/// The seal of `Unknowns` is not nameable.
///
/// ```compile_fail,E0603
/// use ocx_sdk::wire::sealed::Sealed;
/// ```
#[cfg(doctest)]
struct NamedSeal;

/// The `exit` module is not nameable.
///
/// ```compile_fail,E0432
/// use ocx_sdk::exit::Anything;
/// ```
#[cfg(doctest)]
struct NamedExit;

// Failing snippets: methods a caller cannot call.

/// `Ocx::call` is crate-private, so every call goes through a typed command method.
///
/// ```compile_fail,E0624
/// use ocx_sdk::Ocx;
/// fn run(ocx: &Ocx) {
///     let _ = ocx.call::<()>("version", "VersionData", Vec::new());
/// }
/// ```
#[cfg(doctest)]
struct CalledCall;

/// `Ocx::call_outcome` is crate-private.
///
/// ```compile_fail,E0624
/// use ocx_sdk::Ocx;
/// fn run(ocx: &Ocx) {
///     let _ = ocx.call_outcome::<()>("version", "VersionData", Vec::new());
/// }
/// ```
#[cfg(doctest)]
struct CalledCallOutcome;

/// `Ocx::call_raw` is crate-private.
///
/// ```compile_fail,E0624
/// use ocx_sdk::Ocx;
/// fn run(ocx: &Ocx) {
///     let _ = ocx.call_raw("version", &[], Vec::new());
/// }
/// ```
#[cfg(doctest)]
struct CalledCallRaw;

/// `Ocx::call_empty` is crate-private.
///
/// ```compile_fail,E0624
/// use ocx_sdk::Ocx;
/// fn run(ocx: &Ocx) {
///     let _ = ocx.call_empty("version", Vec::new());
/// }
/// ```
#[cfg(doctest)]
struct CalledCallEmpty;

/// `Ocx::call_passthrough` is crate-private.
///
/// ```compile_fail,E0624
/// use ocx_sdk::Ocx;
/// fn run(ocx: &Ocx) {
///     let _ = ocx.call_passthrough("exec", &[], Vec::new());
/// }
/// ```
#[cfg(doctest)]
struct CalledCallPassthrough;

/// `Ocx::argv` is crate-private.
///
/// ```compile_fail,E0624
/// use ocx_sdk::Ocx;
/// fn run(ocx: &Ocx) {
///     let _ = ocx.argv(&["version"]);
/// }
/// ```
#[cfg(doctest)]
struct CalledArgv;

/// An argument struct's `push` is crate-private.
///
/// ```compile_fail,E0624
/// use ocx_sdk::VersionArgs;
/// let _ = VersionArgs::new().push(&mut ());
/// ```
#[cfg(doctest)]
struct CalledArgsPush;

/// `GlobalOptions::push` is crate-private.
///
/// ```compile_fail,E0624
/// use ocx_sdk::GlobalOptions;
/// let _ = GlobalOptions::default().push(&mut ());
/// ```
#[cfg(doctest)]
struct CalledGlobalOptionsPush;

// Failing snippet: a string where a setter takes a generated enum.

/// A flag with a closed value set takes its generated enum, so a misspelled value does not compile.
///
/// ```compile_fail,E0308
/// use ocx_sdk::EnvArgs;
/// let _ = EnvArgs::new().with_lazy_mode("nevr");
/// ```
#[cfg(doctest)]
struct ChoiceSetterTakesNoString;

// Failing snippets: literals a caller cannot write, so a new field is not a break.

/// No struct literal of an argument struct, so a new optional argument is not a break.
///
/// ```compile_fail,E0451
/// use ocx_sdk::PackagePullArgs;
/// let _ = PackagePullArgs { platform: None, verify: None, packages: vec![] };
/// ```
#[cfg(doctest)]
struct ArgumentStructLiteral;

/// A command with required arguments has no argument-free `new`.
///
/// ```compile_fail,E0061
/// use ocx_sdk::PackageAttestArgs;
/// let _ = PackageAttestArgs::new();
/// ```
#[cfg(doctest)]
struct NewWithoutRequiredArguments;

/// No struct literal of the global options.
///
/// ```compile_fail,E0451
/// use ocx_sdk::GlobalOptions;
/// let _ = GlobalOptions { config: None, ..GlobalOptions::default() };
/// ```
#[cfg(doctest)]
struct GlobalOptionsLiteral;

/// No struct literal of a report, so a new report field is not a break.
///
/// ```compile_fail,E0639
/// use ocx_sdk::types::VersionData;
/// let _ = VersionData {
///     version: String::new(),
///     cargo_pkg_version: None,
///     channel: None,
///     commit: None,
///     build: None,
///     ci: None,
///     contract: panic!(),
/// };
/// ```
#[cfg(doctest)]
struct ReportStructLiteral;

/// No struct literal of `Limits`: a caller starts from `Limits::default()` and assigns the fields it sets.
///
/// ```compile_fail,E0639
/// use ocx_sdk::Limits;
/// let _ = Limits { max_stdout: 1, max_stderr: 1, cancel_grace: std::time::Duration::ZERO, timeout: None };
/// ```
#[cfg(doctest)]
struct LimitsLiteral;

/// No struct literal of `Handshake`.
///
/// ```compile_fail,E0639
/// use ocx_sdk::Handshake;
/// let _ = Handshake { version: String::new(), contract: panic!() };
/// ```
#[cfg(doctest)]
struct HandshakeLiteral;

/// No struct literal of `Raw`.
///
/// ```compile_fail,E0639
/// use ocx_sdk::Raw;
/// use ocx_sdk::types::ExitCode;
/// let _ = Raw { exit_code: ExitCode::Success, stdout: vec![], stderr: vec![], command: "version" };
/// ```
#[cfg(doctest)]
struct RawLiteral;

/// No struct literal of `Ocx`: it is built with `new` or `discover`.
///
/// ```compile_fail,E0451
/// use ocx_sdk::Ocx;
/// let _ = Ocx { binary: std::path::PathBuf::new(), ..panic!() };
/// ```
#[cfg(doctest)]
struct OcxLiteral;

/// No tuple construction of `Secret`: it is built with `Secret::new`.
///
/// ```compile_fail,E0423
/// use ocx_sdk::Secret;
/// let _ = Secret(vec![]);
/// ```
#[cfg(doctest)]
struct SecretLiteral;

/// No struct literal of `Session`.
///
/// ```compile_fail,E0451
/// use ocx_sdk::session::Session;
/// let _ = Session { pairs: vec![] };
/// ```
#[cfg(doctest)]
struct SessionLiteral;

/// `Session` has only a redacting `Debug`; it does not implement `Display`.
///
/// ```compile_fail,E0277
/// fn show<T: std::fmt::Display>(_: &T) {}
/// show(&ocx_sdk::session::Session::new());
/// ```
#[cfg(doctest)]
struct SessionDisplay;

/// No struct literal of `RetryPolicy`: a caller starts from the default and calls the setters.
///
/// ```compile_fail,E0639
/// use ocx_sdk::retry::RetryPolicy;
/// let _ = RetryPolicy { attempts: 1 };
/// ```
#[cfg(doctest)]
struct RetryPolicyLiteral;

/// No struct literal of `bootstrap::Options`.
///
/// ```compile_fail,E0639
/// use ocx_sdk::bootstrap::Options;
/// let _ = Options { version: None };
/// ```
#[cfg(all(doctest, feature = "bootstrap"))]
struct OptionsLiteral;

/// No struct literal of `bootstrap::Found`.
///
/// ```compile_fail,E0639
/// use ocx_sdk::bootstrap::Found;
/// let _ = Found { version: String::new() };
/// ```
#[cfg(all(doctest, feature = "bootstrap"))]
struct FoundLiteral;

// Failing snippets: enum variants a caller cannot build, so a variant may gain a field.

/// `Error::Exited` cannot be built by a caller.
///
/// ```compile_fail,E0639
/// use ocx_sdk::Error;
/// let _ = Error::Exited { status: None, stderr: String::new(), command: "version" };
/// ```
#[cfg(doctest)]
struct ExitedLiteral;

/// `Error::ContractMismatch` cannot be built by a caller.
///
/// ```compile_fail,E0639
/// use ocx_sdk::Error;
/// let _ = Error::ContractMismatch { subject: String::new(), expected: 1, found: 2 };
/// ```
#[cfg(doctest)]
struct ContractMismatchLiteral;

/// `Error::Unsupported` cannot be built by a caller.
///
/// ```compile_fail,E0639
/// use ocx_sdk::Error;
/// let _ = Error::Unsupported { found: String::new(), minimum: "0.7.0" };
/// ```
#[cfg(doctest)]
struct UnsupportedLiteral;

/// `Error::InvalidArgument` cannot be built by a caller.
///
/// ```compile_fail,E0639
/// use ocx_sdk::Error;
/// let _ = Error::InvalidArgument { arg: "a", reason: "b" };
/// ```
#[cfg(doctest)]
struct InvalidArgumentLiteral;

/// `Error::OutputTooLarge` cannot be built by a caller.
///
/// ```compile_fail,E0639
/// use ocx_sdk::Error;
/// let _ = Error::OutputTooLarge { stream: "stdout", limit: 1 };
/// ```
#[cfg(doctest)]
struct OutputTooLargeLiteral;

/// `Error::TimedOut` cannot be built by a caller.
///
/// ```compile_fail,E0639
/// use ocx_sdk::Error;
/// let _ = Error::TimedOut { timeout: std::time::Duration::ZERO, command: "version" };
/// ```
#[cfg(doctest)]
struct TimedOutLiteral;

/// `Outcome::Failed` cannot be built by a caller.
///
/// ```compile_fail,E0639
/// use ocx_sdk::Outcome;
/// use ocx_sdk::types::ExitCode;
/// let _: Outcome<()> = Outcome::Failed { report: (), exit_code: ExitCode::Success };
/// ```
#[cfg(doctest)]
struct FailedLiteral;

// Failing snippets: traits a caller cannot implement, so a trait may gain a method.

/// `Unknowns` is sealed.
///
/// ```compile_fail,E0277
/// use ocx_sdk::Unknowns;
/// struct Mine;
/// impl Unknowns for Mine {
///     fn collect_unknowns(&self, _pointer: &mut String, _out: &mut Vec<String>) {}
/// }
/// ```
#[cfg(doctest)]
struct ImplementedUnknowns;

/// `contract::Decoded` is sealed.
///
/// ```compile_fail,E0277
/// use ocx_sdk::contract::Decoded;
/// struct Mine;
/// impl Decoded for Mine {
///     fn to_value(&self) -> Result<serde_json::Value, serde_json::Error> {
///         Ok(serde_json::Value::Null)
///     }
///     fn unknowns(&self) -> Vec<String> {
///         Vec::new()
///     }
/// }
/// ```
#[cfg(doctest)]
struct ImplementedDecoded;
