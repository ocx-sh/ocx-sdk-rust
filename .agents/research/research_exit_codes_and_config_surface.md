# Research: ocx exit codes, error document and configuration surface

## Metadata

**Date:** 2026-12-14
**Domain:** cli
**Triggered by:** the `/hex-discuss` entry wave of `.agents/discussions/sdk-family-contract.md`
**Expires:** 2027-06-14

Recon lane `ocx-exit-env`, read-only. Each finding was re-checked by a second worker; its verdict follows the finding. Evidence paths without a `../` prefix are relative to `../ocx`.

## Direct Answer

ocx has 14 exit codes (0,1,64,65,69,74,75,77-82,88). Only 75 TempFail means retry, and the JSON error document has carried a derived `error.retryable` boolean since the v0.6.8 baseline. The documented knob surface is large: about 45 OCX_* vars, 13 global flags and a config.toml schema. "Managed config" is an OCI-delivered config.toml tier. Patches are companion packages selected by rule sets, and `ocx patch freeze` pins them. `ocx self setup` and `ocx self update` bootstrap and update the ocx binary itself from the `ocx.sh/ocx/cli` OCI package. There is no dist-URL variable for the binary itself; redirection goes through `[mirrors]`.

## Key Findings

1. 14 ExitCode variants, each mapped to an ErrorCategory: Success 0, Failure 1, UsageError 64, DataError 65, Unavailable 69, IoError 74, TempFail 75, PermissionDenied 77, ConfigError 78, NotFound 79, AuthError 80, PolicyBlocked 81 (kind permission_denied), Unsupported 82, PendingWork 88 (a --check verdict, never in an error document). The enum is #[non_exhaustive].
   - Evidence: ../ocx/crates/ocx_exit/src/exit_code.rs:42-82
   - Verifier: confirmed
2. Numbers 83-87 are retired and never reused. Exit 82 was reused once, before any contract baseline existed (it used to mean a dirty shell-profile block). The error.kind set has 11 values.
   - Evidence: ../ocx/crates/ocx_exit/src/exit_code.rs:87; ../ocx/.claude/artifacts/adr_exit_code_taxonomy.md (sections 'Retired forever', 'The one-time reuse of 82')
   - Verifier: confirmed
3. Governing rule: a code names the caller's next action, never a feature. Feature identity is an error.detail slug, and each code needs at least 3 distinct slugs. The ADR rule that exactly one code means 'same command may succeed later' is mirrored in the shareable rule.
   - Evidence: ../ocx/.claude/artifacts/adr_exit_code_taxonomy.md (section 'The next-action rule', table 'The resulting code set (14)'); ../ocx/.claude/rules/quality-rust-exit-codes.md:63-72
   - Verifier: confirmed
4. Caller reactions by code: 64 fix the command line; 65 fix the data; 69 restore the service, rerunning alone will not help; 74 fix the filesystem; 75 retry (the only retry-safe code, the sample script says 'retry with backoff'); 77 obtain the permission; 78 fix the config; 79 name something that exists; 80 supply or refresh credentials; 81 loosen the policy flag or pass --force; 82 use another registry, forge or build, never retry; 88 rerun without --check.
   - Evidence: ../ocx/.claude/artifacts/adr_exit_code_taxonomy.md (code-set table); ../ocx/.claude/rules/quality-rust-exit-codes.md:174-190
   - Verifier: confirmed
5. Retry marking: ExitCode::TempFail doc says 'automated retry safe here only'. ErrorCategory TempFail summary is 'A transient failure; the same command may succeed on retry'. Unsupported summary says 'retrying will not help'. Unavailable summary says 'rerunning will not help'.
   - Evidence: ../ocx/crates/ocx_exit/src/exit_code.rs:51-58,78; ../ocx/crates/ocx_exit/src/error_category.rs:61-62
   - Verifier: confirmed
6. 23 detail slugs sit under exit 75, including registry_transient, index_http_transient, forge_transient, forge_transport_transient, host_resolution_failed, short_blob_read, transparency_log_unavailable, fulcio_unavailable, config_edit_locked, project_locked, singleflight_timeout and credential_helper_timeout. The contract baseline lists 525 detail slugs in total, each with an exit_code and a description, but no per-slug retry flag. The only per-slug retry hint is in the description text.
   - Evidence: ../ocx/crates/ocx_schema/contract/baseline/errors.json ($defs.ErrorDetail x-ocx-enum; e.g. lines 907,922,1032); ../ocx/website/src/content/docs/reference/exit-codes.md:430-460
   - Verifier: corrected — The 23 slugs under 75 and the 525 total come from baseline errors.json (v0.6.8) and are correct there. Every named slug is in that set. The cited docs exit-codes.md:428-460 lists 26 slugs under 75, adding credential_lookup_aborted, endpoint_unresolvable and trust_root_fetch_failed. The current golden errors.json has 586 slugs in total, 26 of them under 75. So the baseline is stale against HEAD, and the ADR still says 499. The 'no per-slug retry flag' part holds: every entry has only value, description and exit_code.
7. Internal HTTP retry: the transport retries statuses 408/429/500/502/503/504, but only 408/429/502/503/504 map to exit 75 (500 repeats, so it maps to 69). The ladder is 3 attempts, 250 ms base, 3 s cap, full jitter and a 30 s Retry-After clamp (honoured for 429 and 503), with a retry budget. A refused certificate and a proxy 407 are never retried. This is the CLI's own retry, applied before the exit code is chosen.
   - Evidence: ../ocx/crates/ocx_oci/src/transport_policy.rs:14-33,44-50 (RetryPolicy default ~line 140-150)
   - Verifier: confirmed
8. The error document is printed on stdout, not stderr, only under --format json or --json. Fields: schema_version (2 in source), command, exit_code (equals the process exit code), and error{kind, detail (optional slug), message (unstable, never match on it), retryable (always present, true exactly when kind==temp_fail), context{identifier|source|target, always present, may be empty}}. It is printed even under --quiet. Logs go to stderr.
   - Evidence: ../ocx/crates/ocx_cli/src/error_document.rs:30-108; ../ocx/website/src/content/docs/reference/machine-interface.md:75-111; ../ocx/crates/ocx_cli/src/app.rs:309-319
   - Verifier: confirmed
9. Kind is derived from the exit code (exit_code.category()), and detail is the slug of the cause that decided the exit code. A command can write its report and still exit non-zero, in which case no error document follows. `ocx exec` forwards the child's exit code unchanged. Clap parse errors and removed spellings print an error document with exit 64 before any command runs. Invalid OCX_* variables and unreadable config print one with exit 78.
   - Evidence: ../ocx/crates/ocx_cli/src/error_document.rs:87-103; ../ocx/crates/ocx_cli/src/app.rs:117-155; ../ocx/website/src/content/docs/reference/machine-interface.md:62-80
   - Verifier: confirmed
10. The error.retryable field is present in source and docs but absent from the committed contract baseline errors.json (RELEASE v0.6.8, schema_version type only). It is present in crates/ocx_schema/tests/golden/errors.json. The 'additions do not bump version' rule explains the gap.
   - Evidence: ../ocx/crates/ocx_schema/contract/baseline/errors.json (no retryable key); ../ocx/crates/ocx_schema/tests/golden/errors.json:50; ../ocx/crates/ocx_schema/contract/baseline/RELEASE
   - Verifier: confirmed
11. Machine-readable env metadata exists in cli.json baseline: per variable, name, value kind, visibility, flag, secret, propagation (user_input, credential, secret_input, setup_written, binary_pin, state, hook_local) and on_invalid (default or error). The retired list names OCX_NO_COMPLETIONS, OCX_LOG and OCX_GLOBAL, removal 0.7.0. Baseline root args lack --blob-dir and --blob-cache-dir, which the docs list.
   - Evidence: ../ocx/crates/ocx_schema/contract/baseline/cli.json (keys env, retired, root.args)
   - Verifier: corrected — cli.json has 125 env entries. Visibility is 54 public, 67 foreign and 4 plumbing. Propagation values are user_input 109, secret_input 6, credential 4, hook_local 3, binary_pin 1, setup_written 1 and state 1. on_invalid is default or error. The retired list matches and root args are as claimed. The baseline also lacks the OCX_BLOB_DIR and OCX_BLOB_CACHE_DIR env entries, not only the flags. Both appear in the current golden cli.json and in env_flags.rs, so the baseline is stale against HEAD.
12. Env value rules: booleans accept 1/y/yes/on/true and 0/n/no/off/false case-insensitively, and a public OCX_* boolean exits 78 on any other value. Secret variables accept file://, env:// and plain:// references (one step, 64 KiB cap, UTF-8). Most OCX_* variables are forwarded to child ocx processes. `ocx exec --clean` withholds credentials.
   - Evidence: ../ocx/website/src/content/docs/reference/environment.md:8-37
   - Verifier: confirmed
13. 'Managed config' means a corporate config tier: an operator-controlled OCI artifact whose config.toml payload (mirrors, patches pointer, default registry) is synced into $OCX_HOME/state/managed-config/snapshot.json and merged above user config on every invocation. It is seeded by `[managed] source`, `ocx self setup --managed-config` or `ocx config setup`, and refreshed by `ocx config update` or a background tick (apply, notify or manual). It is newer than the flat-package line: a config.v2 document may 'extends' other documents. A snapshot whose source does not match the seed is ignored. The managed tier cannot change [update], and OCX_NO_CONFIG drops it.
   - Evidence: ../ocx/website/src/content/docs/explanation/managed-configuration.md:7-45; ../ocx/website/src/content/docs/reference/configuration.md:83-146
   - Verifier: confirmed
14. Patches: operator-published 'companion' packages (e.g. a CA bundle) are layered onto unmodified upstream packages at compose time. v2 uses rule sets named in `[patches] sources` (matching by version line) and v1 uses a patch descriptor under `[patches] registry`/`path`. `patches.required` defaults to true (fail closed). The consumer needs no extra commands. `ocx patch freeze` writes patches.snapshot.json (v2, or v3 when rule sets are pinned) beside ocx.lock, and OCX_PATCH_SNAPSHOT=<path> makes every command use the pinned digests only. So patches can be frozen, and this is independent of --frozen. `ocx patch sync` is the offline-prep command.
   - Evidence: ../ocx/crates/ocx_package_manager/src/patch/snapshot.rs:1-45; ../ocx/website/src/content/docs/reference/command-line/patch.md:14-30,93-113; ../ocx/website/src/content/docs/reference/configuration.md:182-239
   - Verifier: corrected — The mechanics are confirmed: snapshot.rs has V2/V3 and the file name patches.snapshot.json. patches.required defaults true. Freeze is independent of --frozen. But OCX_PATCH_SNAPSHOT makes env composition 'prefer' the pinned digests over live tag lookups (patch.md:18). It does not make every command use pinned digests only. Under it, patch sync/descriptor re-checks are skipped (patch.md:~108). 'sync is the offline-prep command' is an inference. freeze itself works offline, and sync needs network.
15. crates/ocx_setup: bootstrap::ensure_self_installed installs the latest published ocx.sh/ocx/cli (never the running binary's own version) and selects it as `current`. It accepts a VersionSpec of tag, bare digest, or tag@digest (sha256/384/512; a mismatch exits 65). Offline with nothing installed exits 81. Statuses are AlreadyPresent, Pulled and WouldPull (dry run). It skips patch discovery. profiles.rs detects shell profile targets (POSIX fence, Elvish, PowerShell fence, fish and nushell dedicated files). shims.rs writes the byte-identical env.* shims into $OCX_HOME. rc_block.rs and session_path.rs handle managed blocks and the session PATH. The crate is tier 'internal'.
   - Evidence: ../ocx/crates/ocx_setup/src/bootstrap.rs:1-120; ../ocx/crates/ocx_setup/src/version_spec.rs:1-60; ../ocx/crates/ocx_setup/src/profiles.rs:1-50; ../ocx/crates/ocx_setup/README.md
   - Verifier: confirmed
16. `ocx self setup [VERSION]` runs these phases in order: (1) persist OCX_EXTRA_CA_CERTS as extra_ca_certs_pem, (2) bootstrap install, (3) adopt managed config (--managed-config, else OCX_MANAGED_CONFIG, else the existing seed), (4) write five env.* shims and the profile blocks. It also registers the session PATH. The report has root status written, unchanged or skipped_dirty (exit 81). `ocx self update` pulls the newest plain major.minor.patch release from the live index and hands off to the new binary's `ocx self setup`; --check exits 0 when up to date and 88 when an update is available. Exit 75 means pulled but not activated. --offline exits 81. Registry errors keep their own code (69, 75, 80, 79, 65).
   - Evidence: ../ocx/website/src/content/docs/reference/command-line/self.md:52-175
   - Verifier: confirmed
17. Background self-update: OCX_SELF_UPDATE / [update] self takes notify (default), apply or manual. OCX_NO_UPDATE_CHECK is the kill switch, and OCX_UPDATE_CHECK_INTERVAL / [update] interval defaults to 1d. Checks are off when CI is set, stderr is not a TTY or OCX_OFFLINE is set. `apply` only works for an ocx that `ocx self setup` installed. The ocx binary can also be obtained via GitHub Release archives plus `ocx self setup`, or via `curl https://setup.ocx.sh/sh | sh` with OCX_INSTALL_VERSION and OCX_INSTALL_CA_BUNDLE.
   - Evidence: ../ocx/website/src/content/docs/reference/environment.md:557-570,694-709,828-844; ../ocx/website/src/content/docs/getting-started/install-ocx.mdx:30-58; ../ocx/website/src/content/docs/guides/install-options.mdx:85-138
   - Verifier: confirmed
18. OCX_BINARY_PIN is the one binary-selection knob an SDK can use. It is an absolute path to the running ocx, set on every spawn so a child ocx runs the same binary, and it may be set by hand to pin a specific ocx. Without it a launcher falls back to the first ocx on PATH.
   - Evidence: ../ocx/website/src/content/docs/reference/environment.md:133-143
   - Verifier: corrected — environment.md:133-143 matches. The fallback is first the ocx recorded in the launcher record (toolchain launchers only), then the first ocx on PATH. 'The one binary-selection knob an SDK can use' is an interpretation. The docs state no SDK use for it. It is also set by ocx itself on every spawn, so an SDK launching ocx may inherit a value from an outer ocx.
19. Config precedence (low to high): system /etc/ocx/config.toml, user XDG config, $OCX_HOME/config.toml, the managed snapshot, OCX_CONFIG list, --config. A config file over 64 KiB exits 78. A system-tier section can be locked (telemetry, records, extra_ca_certs, patch sources). OCX_NO_CONFIG skips discovered tiers but keeps explicit files and system locks.
   - Evidence: ../ocx/website/src/content/docs/reference/configuration.md:8-19; ../ocx/website/src/content/docs/reference/environment.md:463-476
   - Verifier: confirmed

## Added by the verifier

- The Python SDK's _errors.py IntEnum lists exits 82-86, which the taxonomy ADR retired or repurposed. The ADR records a follow-up issue for it. Any Rust or Python SDK that mirrors exit codes has a stale Python reference. Evidence: ../ocx/.claude/artifacts/adr_exit_code_taxonomy.md line 20 (consumers keyed on 82-86 and ocx-mirror's transient set) and 'Downstream consumers' line 197
- The committed contract baseline is behind HEAD. Baseline v0.6.8 has 525 detail slugs, 23 under 75, no error.retryable, and no OCX_BLOB_* env or flags. The current golden files have 586 slugs, 26 under 75, retryable, and the blob flags and env. An SDK generated from the baseline would miss them. Evidence: ../ocx/crates/ocx_schema/contract/baseline/errors.json and cli.json versus ../ocx/crates/ocx_schema/tests/golden/errors.json and cli.json. RELEASE reads v0.6.8.
- error.retryable is computed from the kind only: kind == TempFail. The detail slug is ignored (the parameter is named _detail). An SDK retry rule therefore needs exit 75 or retryable=true and no per-slug table. Evidence: ../ocx/crates/ocx_cli/src/error_document.rs fn retryable (about line 100)
- The error-document and exit schemas are published as JSON Schema for type generation. The baseline carries machine-readable env metadata (125 entries, 54 public) and the retired-name list. This is the existing input for a shared wire layer across SDKs. Evidence: ../ocx/website/src/content/docs/reference/machine-interface.md section 'Schemas'; ../ocx/crates/ocx_schema/contract/baseline/cli.json
- The error.detail slug set for an exit code can grow within a release line, and an unknown status or union variant must not be treated as success or as an error. This is a documented forward-compat rule for consumers: unknown values are legal and a program skips unknown union variants. Evidence: ../ocx/website/src/content/docs/reference/machine-interface.md section 'Schemas' rules table, lines 55-62

## Looked for and not found

- No per-slug retryable or transient flag exists in errors.json. The ErrorDetail enum entries carry only value, description and exit_code. Retry is decided by the kind (temp_fail) alone.
- No documented caller-side backoff schedule: the docs and rule say only 'retry with backoff' (quality-rust-exit-codes.md:181). The only concrete numbers are the CLI's internal transport ladder, and no CLI flag or env var configures it (grep for OCX_RETRY and max_retries found nothing in crates).
- No OCX_* variable or flag for an alternative dist or download URL for the ocx binary itself. Redirection is via [mirrors]/OCX_MIRRORS (registry and index roles) and OCX_DEFAULT_REGISTRY. ocx_cli_identifier() is hard-coded to ocx.sh/ocx/cli, and the only override is a loopback-only test seam, __OCX_TESTING_SELF_IMAGE.
- No --no-config, --no-project, --registry or --mirror CLI flag. These are env-only or config-only (OCX_NO_CONFIG, OCX_NO_PROJECT, OCX_MIRRORS, [mirrors]).
- No self-update subcommand variant for pinning a version. `ocx self update` takes only --check, and a version pin exists only on `ocx self setup [VERSION]`.
- No ocx_exit_derive or Classify reading beyond the README, and the errors.rs in ocx_schema was not read. The families.rs and classify.rs internals were checked only by grep.
- install.sh itself is not in the repo. Only a skill template (.opencode/skills/installer-script/references/install-template.sh) and the docs describe the installer's OCX_INSTALL_* variables.

## Leads

- ../ocx/crates/ocx_sdkgen (src/rust.rs, templates/rust/runtime.rs, tests/golden/rust/*) and ../ocx/packaging/sdkgen: a Rust SDK generator already exists and consumes ErrorDocument. Another lane likely covers it.
- ../ocx/crates/ocx_schema/contract/ (contract.toml, ledger.toml, conformance/, KNOWN-MISSES.md, exemptions.toml, baseline/RELEASE v0.6.8) is the versioned wire contract and conformance corpus an SDK can test against.
- ../ocx/crates/ocx_cli/src/exit/detail_rows.txt and the per-crate classifiers in ../ocx/crates/ocx_cli/src/exit/ are the source of the slug to code table.
- ../ocx/.claude/artifacts/adr_self_setup.md, adr_self_update_handoff.md and adr_managed_config_tier.md are cited by the ADR as the design records for bootstrap, hand-off and managed config.
- The ADR names ocx-sdk-python (_errors.py IntEnum lists 82-86), rules_ocx (repo_utils.bzl hints, _RETRYABLE) and ocx-mirror as downstream consumers whose exit tables need the taxonomy change.
- ../ocx/website/src/content/docs/reference/exit-codes.md (about 700 lines) is the complete slug-by-code table. ../ocx/website/src/content/docs/guides/install-options.mdx lists the installer knobs. ../ocx/website/src/content/docs/guides/corporate-mirror.mdx covers mirror semantics.
