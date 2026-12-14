# Research: Bootstrap and install surface across the ocx installers

## Metadata

**Date:** 2026-12-14
**Domain:** packaging
**Triggered by:** the `/hex-discuss` entry wave of `.agents/discussions/sdk-family-contract.md`
**Expires:** 2027-06-14

Recon lane `bootstrap-surface`, read-only. Each finding was re-checked by a second worker; its verdict follows the finding. Evidence paths name their repository.

## Direct Answer

Installing the ocx binary has two different paths. The five shell installers (www-setup), the devcontainer feature and rules_ocx read a self-hosted dist.json manifest and verify each archive against a sha256 stored inline in that manifest. The setup-ocx GitHub Action ignores the manifest. It calls the GitHub API and downloads from GitHub Releases, with a per-archive .sha256 sidecar. No consumer verifies a signature on the ocx binary. Managed config, patches, frozen mode and offline mode are not installer inputs. They are ocx-side settings (OCX_MANAGED_CONFIG, OCX_PATCHES, OCX_FROZEN, OCX_OFFLINE) that the installers forward, or that only the Bazel rules and the devcontainer feature (OCX_EXTRA_CA_CERTS and `--offline` hooks) pass through. ocx-dist is not a distribution manifest or installer host. It is a 3-line bootstrap stub for a future release-pipeline tool.

## Key Findings

1. All 5 www-setup installers (sh, pwsh, nu, fish, elv) run one flow: detect target, fetch dist.json, resolve version, download archive, verify sha256, extract, smoke-test, then run `ocx self setup <version> [--no-modify-path] [--managed-config REF]`. They never write shims or profile blocks themselves.
   - Evidence: ../www-setup/README.md (intro); ../www-setup/src/install.sh main() lines 909-1190
   - Verifier: corrected — Flow is right and no installer writes shims or profile blocks (place_binary only cp's the binary; install.sh 796-803). Corrections: (a) --managed-config is passed only when the value comes from the embedded @OCX_MANAGED_CONFIG@ block and env OCX_MANAGED_CONFIG is empty (install.sh 119-126, 1171); there is no installer flag or OCX_INSTALL_ var for it, and env is read by `ocx self setup` itself. (b) OCX_INSTALL_NO_SETUP=1 skips `ocx self setup` and just copies the binary to the bin dir (1160-1162). (c) The smoke test is warn-only and skippable with OCX_INSTALL_NO_SMOKETEST (1144-1148). Exit-code-level parity across the other four dialects not individually re-read; header comments in each confirm the same hand-off.
2. Download protocol, in order: (1) fetch OCX_INSTALL_DIST_URL (default https://setup.ocx.sh/dist.json), and if the URL ends in <64hex>.json, verify the body against that digest (mismatch exits 4); (2) pick the version (flag, then OCX_INSTALL_VERSION, else the first channel=stable row); (3) if the installed version equals the target and FORCE is not set, exit 0; (4) look up the row for (version, target), where msvc is the fallback for gnullvm; (5) the URL comes from row.url, or `${MIRROR%/}/<tag>/<filename>` when OCX_INSTALL_MIRROR_URL is set; (6) GET the archive, 3 attempts with 1s then 2s backoff, retrying on any failure; (7) compare sha256 from the row (exit 4 on mismatch); (8) safe_extract, then run `ocx version` as a smoke test, then `ocx self setup`.
   - Evidence: install.sh lines 386-540 (download, retry, checksum), 684-760 (fetch_dist, dist_pin_digest, dist_row), 1000-1190 (main); retry text in site/src/content/docs/reference.mdx 'Fixed behaviour'
   - Verifier: corrected — Steps match install.sh main() and reference.mdx 'Fixed behaviour' (3 attempts, 1s then 2s, any failure retried, checksum mismatch not retried). Corrections: step 8's `ocx version` smoke test only warns on failure and can be disabled (OCX_INSTALL_NO_SMOKETEST); OCX_INSTALL_NO_SETUP replaces `ocx self setup` with a binary copy; the idempotent exit in step 3 happens after the manifest fetch, so it still needs network. Also the hard sha256 shape check (64 hex, else exit 3) precedes the mirror rewrite.
3. Integrity model: the sha256 inline in the manifest row is the only check on the archive. A missing or malformed digest exits 3, and a missing hash tool (sha256sum, shasum or openssl) exits 2. The manifest is verified only when OCX_INSTALL_DIST_URL is a dist/<sha256>.json snapshot. dist.json.sha256 comes from the same host, so it only detects truncation. There is no signature, cosign or attestation check in any installer (grep found none).
   - Evidence: install.sh lines 1085-1100; site/src/content/docs/mirrors.mdx 'Pin the manifest...'; grep for signature|cosign|minisign|gpg|attest in install.sh returned nothing
   - Verifier: confirmed
4. The sh installer also refuses non-https URLs before any request (exit 3), including the mirror and snapshot URLs. It passes `--proto =https` and `--tlsv1.2` to curl. It probes wget for --https-only, --secure-protocol and --ca-certificate. It refuses a rolling manifest over a TLS-unvalidated BusyBox wget (exit 4).
   - Evidence: install.sh lines 390-395, 425-520, 707-722
   - Verifier: confirmed
5. dist.json schema 1 is {schema, latest:{version,channel}, latest_next:{version,channel}|null, releases:[{version,channel,tag,target,filename,sha256,url}]}. The leaf objects are FLAT (no nested braces) so the shell installers can parse them with grep -o '{[^{}]*}' and no jq. Releases are newest-first. The manifest is generated from the ocx-sh/ocx GitHub Releases API by gen-dist.sh, in CI with GITHUB_TOKEN.
   - Evidence: install.sh lines 669-683; ../www-setup/scripts/gen-dist.sh header lines 1-40; ../devcontainer-features/src/ocx/dist.json (bundled copy)
   - Verifier: confirmed
6. setup.ocx.sh URL layout: /<shell> (stable), /<shell>/next and /canary, /<shell>/<VERSION> (immutable), /archive/<VERSION>/install.<ext>, /dist and /dist.json and /releases (manifest), /dist.json.sha256, /dist/<sha256>.json (immutable snapshot). These are Bunny CDN edge-rule rewrites. Immutable paths are cached for one year and all others for 300s.
   - Evidence: ../www-setup/site/src/content/docs/reference.mdx 'URL layout'; ../www-setup/deploy/bunny/README.md 'Stored layout' and 'Routing'
   - Verifier: corrected — Layout matches reference.mdx 51-72. But 'These are Bunny edge-rule rewrites' overgeneralises: only /, /dist, /releases, /<shell>, /<shell>/next|canary, /<shell>/<VERSION> are rewrites (deploy/bunny/README.md 'Routing'); /dist.json, /dist.json.sha256, /dist/<sha256>.json and archive/<VERSION>/install.<ext> are stored objects. Also /<shell>/<VERSION> is described as immutable but is cached only 300s (deploy/bunny/README.md 69-72); only /archive/* and /dist/* get the 1-year cache.
7. Exit codes shared by all 5 installers: 0 ok, 1 generic, 2 arg/env or missing hash tool or CA bundle that wget cannot use, 3 network, manifest or non-https, 4 checksum mismatch (also the unvalidated-TLS refusal in sh and fish), 5 extract, 6 `ocx self setup` failed, 7 unsupported platform or undecidable libc. sh and fish also use 129/130/143 for HUP/INT/TERM. nu, elvish and pwsh cannot trap signals.
   - Evidence: ../www-setup/CLAUDE.md 'Exit codes'; site/src/content/docs/reference.mdx
   - Verifier: confirmed
8. Output contract: all messages go to stderr. stdout is silent unless OCX_INSTALL_PRINT_PATH is true, and then the final stdout line is the absolute bin dir ($OCX_HOME/symlinks/ocx.sh/ocx/cli/current/content/bin). When GITHUB_PATH is set the installer appends the bin dir to it. Re-running with the same version and no FORCE exits 0 (idempotent).
   - Evidence: install.sh lines 782-796, 1030-1045, 1170-1190; configuration.mdx 'Installer variables'
   - Verifier: confirmed
9. Embedded-config 'patched installer' mechanism: 4 placeholders (@OCX_INSTALL_DIST_URL@, @OCX_INSTALL_MIRROR_URL@, @OCX_INSTALL_CA_BUNDLE@, @OCX_MANAGED_CONFIG@) are identical across all 5 dialects, so one sed patches every copy. Precedence is env > embedded > default. An unreplaced placeholder is ignored. A value may span lines (a whole PEM block) but may not contain a single quote. ocx-mirror dist sync can bake these in for the mirror operator via dist.yml publish.installers.
   - Evidence: install.sh lines 37-126; mirrors.mdx 'Embed the settings in one patched copy'; ../ocx-mirror/docs/reference/dist-yml.md lines 230-262
   - Verifier: confirmed
10. setup-ocx does not read dist.json and does not call setup.ocx.sh. It resolves 'latest' through GET api.github.com/repos/ocx-sh/ocx/releases/latest with retry, and downloads https://github.com/ocx-sh/ocx/releases/download/v<ver>/ocx-<target>.tar.gz (fallback .tar.xz; Windows .zip, gnullvm first then msvc). It fetches the sibling .sha256 file and compares it with the archive's SHA-256. Only a 404 falls through to the next archive format. It has no mirror or dist-URL input.
   - Evidence: ../setup-ocx/src/version.ts 52-98; src/download.ts 62-160; src/constants.ts getArchiveCandidates and getDownloadUrl; action.yml
   - Verifier: confirmed
11. Beyond the binary, setup-ocx runs `ocx config setup [--managed-config REF]` (needs ocx >= 0.4.3) when the managed-config input or the ambient OCX_MANAGED_CONFIG is non-empty. After that it runs `ocx --project <toml> pull [-g groups]` and `ocx --project <toml> env --ci=github` (needs ocx >= 0.3.5). It always exports OCX_NO_UPDATE_CHECK=1, exports OCX_HOME, and sets OCX_LOG_LEVEL=debug in debug runs. It caches the binary and the object store via @actions/cache.
   - Evidence: ../setup-ocx/src/setup.ts; src/managed-config.ts; src/project.ts; src/cache.ts
   - Verifier: corrected — managed-config.ts and project.ts confirm `ocx config setup [--managed-config]` (>=0.4.3) and `ocx --project pull [-g]` / `env --ci=github` (>=0.3.5). Corrections: OCX_NO_UPDATE_CHECK=1 is exported unconditionally (setup.ts 46) but OCX_HOME is exported only when managed-config adoption or project activation runs (managed-config.ts 50, project.ts 111); project steps run only if the project file exists; the object-store cache only applies with a project. The action also never runs `ocx self setup`: the binary stays in the runner tool cache, not $OCX_HOME.
12. The devcontainer feature is a ported copy of the www-setup installer logic (download, checksum, safe-extract, manifest). It installs system-wide as root and verifies only .tar.gz. By default (version 'pinned') it uses the manifest bundled in the feature, with the digest from dist.json.sha256, which only detects corruption. Version 'latest' fetches https://setup.ocx.sh/dist.json. distUrl replaces that source, and a dist/<sha256>.json URL is digest-verified. It writes /usr/local/share/ocx-feature/{ocx-version,dist-digest} and adds an exit code 7 for a smoke-test failure. It tracks installer drift in installer-parity.json.
   - Evidence: ../devcontainer-features/src/ocx/install.sh lines 1-30, 340-460, 560-640; installer-parity.json; NOTES.md 'Trust'
   - Verifier: corrected — Mostly confirmed: install.sh state files (670-671), .tar.gz-only check (610-620), exit 7 for non-Linux, gnu without glibc, and failed smoke test (210, 219, 644), pinned vs latest vs distUrl (version option, install.sh 90-102, 543-590), NOTES.md 'Trust' 35-38. Correction: it is not only 'a ported copy': it never runs `ocx self setup` or `ocx config setup`. It writes /etc/ocx/config.toml with [managed] source=<ref> required=false, [update] manual, [shell.consent] paths (configure.sh 80-90). It also has many non-installer options (ocxHome, installDir, consentPaths, pull, pullGroups, shellActivation, noUpdateCheck, libc default musl). An invalid row sha256 exits 4 here versus 3 in www-setup.
13. rules_ocx bootstraps the binary with the same manifest protocol: it reads a vendored //dist:dist.json snapshot, or OCX_INSTALL_DIST_URL, which is digest-verified only if the name is <sha256>.json. OCX_INSTALL_MIRROR_URL rewrites the URL to <mirror>/<tag>/<filename>. It enforces row.sha256 through ctx.download_and_extract. It is binary-only and never runs `ocx self setup`. The default pin is 0.6.6 and the floor is 0.6.1.
   - Evidence: ../rules_ocx/ocx/private/download.bzl; ocx/private/manifest.bzl (manifest_sha256, artifact_url); ocx/private/versions.bzl
   - Verifier: confirmed
14. rules_ocx is the only consumer that exposes frozen, offline and patches. It forwards OCX_MIRRORS, OCX_INSECURE_REGISTRIES, OCX_OFFLINE, OCX_FROZEN, OCX_REMOTE, OCX_JOBS, OCX_INDEX, OCX_DEFAULT_REGISTRY, OCX_MANAGED_CONFIG, OCX_PATCHES and OCX_EXTRA_CA_CERTS from the environment. It pins OCX_NO_PROJECT=1, OCX_NO_CONFIG_REFRESH=1, OCX_NO_CONSENT=1, OCX_QUIET=0, OCX_GLOBAL=0, OCX_PROJECT='' and OCX_TOOLCHAIN_DIR=''. It never reads OCX_NO_VERIFY or OCX_ALLOW_YANKED from the ambient environment. Those two are set only from the ocx.policy tag.
   - Evidence: ../rules_ocx/ocx/private/repo_utils.bzl OCX_ENV_CLASSES lines 45-90; docs/reference/environment.md
   - Verifier: corrected — The OCX_ENV_CLASSES list in repo_utils.bzl 45-90 is accurately reported (forwarded, pinned, explicit classes). 'Only consumer' is wrong: the Python SDK exposes offline, frozen, managed_config, mirrors, insecure_registries, jobs, index, toolchain_dir, no_config and PatchCommands (ocx-sdk-python/src/ocx_sdk/_config.py 70-100, _client.py 3460). Among the shell installers, setup-ocx and devcontainer-features, none exposes frozen, offline or patches (grep of OCX_FROZEN|OCX_OFFLINE|OCX_PATCHES found nothing). The recon also omitted the translucent class: OCX_CONFIG, OCX_PATCH_SNAPSHOT, OCX_SIGSTORE_TRUSTED_ROOT and OCX_NO_CONFIG, which rule attributes override.
15. ocx-dist is not a distribution host or manifest. It is a bootstrap-stage Rust binary meant to plan, render and check an OCI-package release pipeline for apps, described as 'what cargo-dist is to cargo'. main.rs only prints its version, and the README says 'Status: bootstrap, not usable yet'. The dist.json 'dist' belongs to www-setup (generates and hosts it) and ocx-mirror (`dist sync` copies it).
   - Evidence: ../ocx-dist/AGENTS.md; ../ocx-dist/src/main.rs; ../ocx-dist/README.md
   - Verifier: confirmed
16. From a consumer's view, ocx-mirror has three mirror kinds. `dist sync` (dist.yml) copies the ocx archives and dist.json into a plain-HTTP store and rewrites each manifest url. It writes dist.json, dist/<sha256>.json and <tag>/<archive>. Digests are copied from upstream, and the manifest is published last, only if every archive landed. `package sync` and `registry sync` copy OCI packages. A dist mirror must allow anonymous reads. Consumers set OCX_INSTALL_DIST_URL, and OCX_INSTALL_MIRROR_URL only if the manifest was not rewritten.
   - Evidence: ../ocx-mirror/docs/reference/dist-yml.md lines 1-90; docs/reference/cli.md 'dist sync' lines 595-626
   - Verifier: confirmed
17. dist-yml.md says the OCX_INSTALL_DIST_URL and OCX_INSTALL_MIRROR_URL consumers are the five shell installers, rules_ocx, `find_ocx` (ocx.cmake) and 'the OCX SDKs'. The Python SDK files reference both variables.
   - Evidence: ../ocx-mirror/docs/reference/dist-yml.md line 26; ../ocx-sdk-python/src/ocx_sdk/_bootstrap.py, _dist.py, _types.py
   - Verifier: confirmed
18. CA and proxy handling: OCX_INSTALL_CA_BUNDLE (a path, or inline PEM detected by '-----BEGIN') goes to curl --cacert or wget --ca-certificate. The sh installer then exports OCX_EXTRA_CA_CERTS (as supplied) and SSL_CERT_FILE (a path) to `ocx self setup`, unless they are already set. The bundle replaces the system trust store for the downloads. `ocx` caps OCX_EXTRA_CA_CERTS at 32 KiB. pwsh 5.1 cannot use the bundle for its own downloads and only hands it over. No installer has a proxy variable; curl and wget read their own HTTPS_PROXY. No installer has a credential or token setting.
   - Evidence: install.sh lines 937-985; mirrors.mdx 'Trust a corporate CA'; grep for proxy found no matches in src/install.*
   - Verifier: confirmed

## Added by the verifier

- The devcontainer feature handles managed config as a file, not through ocx: it writes /etc/ocx/config.toml with a [managed] source=<ref> required=false table (plus [update] manual and [shell.consent] paths) and never invokes `ocx self setup` or `ocx config setup`. So three bootstrap paths exist: self setup (installers), config setup (setup-ocx), and a written config file (devcontainer). Evidence: ../devcontainer-features/src/ocx/configure.sh lines 80-90; no 'self setup' or 'config setup' match in install.sh/configure.sh/lib.sh
- The www-setup installers have no frozen, offline or patches input at all, and no flag or OCX_INSTALL_ variable for managed config. Managed config reaches `ocx self setup` only from the embedded placeholder, or ocx reads ambient OCX_MANAGED_CONFIG itself. The only offline use is the undocumented test hatch (__OCX_TESTING_INSTALL_BINARY runs `--offline self setup`). Evidence: ../www-setup/src/install.sh lines 119-126, 1085-1100 and the OCX_INSTALL_* knob list at 76-82; grep for OCX_FROZEN|OCX_OFFLINE|OCX_PATCHES in www-setup/src returns nothing
- Mirror and installer sidecar contract mismatch: ocx-mirror dist sync deliberately publishes no dist.json.sha256 (Artifactory misreads *.sha256 PUTs), while setup.ocx.sh publishes one and the devcontainer feature ships a bundled dist.json.sha256 and reads it. A dist mirror therefore offers only dist/<sha256>.json pinning for integrity. Evidence: ../ocx-mirror/docs/reference/dist-yml.md lines 92-94; ../devcontainer-features/src/ocx/install.sh lines 543-546; ../www-setup/CLAUDE.md line 32
- The Python SDK already carries the bootstrap grammar the family would reuse, with deliberate departures: it honours OCX_INSTALL_{DIST_URL,MIRROR_URL,CA_BUNDLE,FORCE,VERSION}, ignores OCX_INSTALL_REPO because URLs come from the manifest, and its OcxConfig exposes offline, frozen, managed_config, mirrors, insecure_registries, index, jobs, toolchain_dir, retry and timeout. Evidence: ../ocx-sdk-python/src/ocx_sdk/_bootstrap.py lines 35-37, 150-240; ../ocx-sdk-python/src/ocx_sdk/_config.py lines 70-100
- rules_ocx has two further control surfaces beyond env forwarding. Translucent variables (OCX_CONFIG, OCX_PATCH_SNAPSHOT, OCX_SIGSTORE_TRUSTED_ROOT, OCX_NO_CONFIG) are overridable by rule attributes (config, patch_snapshot, sigstore_trusted_root, no_config). Weakening flags (allow_unverified, allow_yanked) come only from an ocx.policy tag and are written as explicit 0/1 so an ambient value cannot leak in. Evidence: ../rules_ocx/ocx/private/repo_utils.bzl lines 62-76 and 601-615

## Looked for and not found

- No signature, cosign, minisign, gpg or attestation verification of the ocx binary in any installer, setup-ocx, the devcontainer feature, or rules_ocx download.bzl. The only integrity anchor is sha256 (inline in the manifest, or the sidecar .sha256 in setup-ocx).
- No uninstall command or flag in www-setup. print_success only prints 'rm -rf $OCX_HOME' (install.sh ~line 900).
- No proxy-specific input (HTTP_PROXY, HTTPS_PROXY, NO_PROXY, DefaultWebProxy) in any www-setup installer. Proxy handling is whatever curl, wget or PowerShell does by default.
- No auth-token input in the shell installers, and the docs state 'no installer has a credential setting' (mirrors.mdx). setup-ocx has github-token, used only for the GitHub API and release downloads. rules_ocx reaches registry auth only via OCX_AUTH_<REGISTRY>_* forwarded through the environment.
- No frozen, patches or offline input in www-setup, setup-ocx or the devcontainer feature options. The only offline-adjacent items are OCX_INSTALL_NO_SETUP in www-setup (binary only, documented as the air-gapped path), the internal __OCX_TESTING_INSTALL_BINARY hatch that runs `--offline self setup`, and the devcontainer shell-activation hook calling `ocx --offline env`.
- No install-directory input in www-setup. The directory is always $OCX_HOME/symlinks/ocx.sh/ocx/cli/current/content/bin, and OCX_HOME is the only lever. The devcontainer feature adds installDir (default /usr/local/bin).
- setup-ocx has no mirror, dist-URL or CA-bundle input and no frozen or patches input. The managed-config input is its only config-tier hook.
- www-setup has no documented source for a 'managed config' file. It supports only an OCI reference, via OCX_MANAGED_CONFIG, the embedded placeholder, or `--managed-config`.
- The devcontainer feature has no input for OCX_INSTALL_FORCE, OCX_INSTALL_QUIET, OCX_INSTALL_NO_SETUP or OCX_INSTALL_DOWNLOADER, and installer-parity.json marks them 'not-exposed'.
- ocx-dist contains no URL layout, manifest format or installer logic. It is a stub.

## Leads

- ../www-setup/src/install.ps1, install.nu, install.fish and install.elv were not read in full. Their knob parity was checked by grep (same OCX_INSTALL_* set, with DOWNLOADER only in sh and ps1) plus the docs. The ps1 -Quiet/-Force/-PrintPath/-NoSetup/-NoSmoketest/-Version/-NoModifyPath parameters are from install.ps1 lines 61-82.
- ../ocx-sdk-python/src/ocx_sdk/_bootstrap.py, _dist.py and docs/guide/bootstrap.md already implement OCX_INSTALL_DIST_URL, OCX_INSTALL_MIRROR_URL and probably the CA and managed-config knobs. That is the reference for a completeness diff, and it belongs to another lane.
- ../ocx-sdk-python/.agents/worktrees/ocx-0-7-0/ is a worktree copy of the Python SDK. It is probably stale and may be unlanded.
- `ocx self setup` flags and env variables (--managed-config, --offline, OCX_EXTRA_CA_CERTS, OCX_NO_UPDATE_CHECK, OCX_FROZEN, OCX_OFFLINE, OCX_PATCHES, OCX_PATCH_SNAPSHOT, OCX_NO_VERIFY, OCX_ALLOW_YANKED, OCX_SIGSTORE_TRUSTED_ROOT, OCX_MIRRORS) live in ../ocx and were only cited second-hand here.
- `find_ocx` (ocx.cmake), named as a consumer in dist-yml.md line 26, was not located in the scoped repos. There may be a CMake integration elsewhere.
- ../www-setup/AUDIT-phase-a.md is an older historical design doc, with a section 4 'Bazelisk knob contract' and Appendix B. Only its headings were read, and it may predate the current contract.

## Parity matrix

A missing cell means no knob was found or the capability does not apply. The `www-setup` and `python-sdk` columns were opened in source; the other columns rest on the recon input plus spot checks.

### adopt existing binary

- ocx binary: partial — `OCX_BINARY_PIN` (../ocx/website/src/content/docs/reference/environment.md:133 (children run the pinned path))
- www-setup: partial — `__OCX_TESTING_INSTALL_BINARY (internal test hatch only)` (../www-setup/src/install.sh:1014)
- python-sdk: yes — `ensure(...) / discover(exe=, env=); OCX_SDK_EXE; then PATH; then $OCX_HOME stable symlink` (../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:245-291 (OCX_SDK_EXE at 270))
- sdkgen rust runtime: yes — `Ocx::new(path); Ocx::discover() (OCX_BINARY_PIN, then PATH)` (../ocx/crates/ocx_sdkgen/templates/rust/runtime.rs:236-259,532)

### version pin

- ocx binary: yes — `ocx self setup VERSION` (../ocx/website/src/content/docs/reference/command-line/self.md:52-145)
- www-setup: yes — `OCX_INSTALL_VERSION / --version / -Version (flag wins)` (../www-setup/src/install.sh:98,914)
- setup-ocx: yes — `input version` (../setup-ocx/action.yml:8)
- devcontainer-features: yes — `option version (pinned|latest|X.Y.Z)` (../devcontainer-features/src/ocx/devcontainer-feature.json)
- rules_ocx: yes — `ocx.download version` (../rules_ocx/ocx/extensions.bzl)
- python-sdk: yes — `ensure(version=, channel=, min_version=); OCX_INSTALL_VERSION` (../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:147-212)
- sdkgen rust runtime: partial — `handshake() vs contract::MINIMUM_OCX (check only, no install)` (../ocx/crates/ocx_sdkgen/templates/rust/runtime.rs:301-340)

### dist or base URL override

- www-setup: yes — `OCX_INSTALL_DIST_URL (sha256-named URL is verified)` (../www-setup/src/install.sh:90)
- devcontainer-features: yes — `distUrl` (../devcontainer-features/src/ocx/devcontainer-feature.json)
- rules_ocx: yes — `env OCX_INSTALL_DIST_URL; attr dist_manifest (vendored label)` (../rules_ocx/ocx/private/download.bzl:38)
- python-sdk: yes — `ensure(dist=DistSource.url()/path()/data()); OCX_INSTALL_DIST_URL (default source only)` (../ocx-sdk-python/src/ocx_sdk/_dist.py:223-252)

### archive mirror (installer download host)

- www-setup: yes — `OCX_INSTALL_MIRROR_URL` (../www-setup/src/install.sh:94,1110)
- devcontainer-features: yes — `mirrorUrl` (../devcontainer-features/src/ocx/devcontainer-feature.json)
- rules_ocx: yes — `env OCX_INSTALL_MIRROR_URL` (../rules_ocx/ocx/private/manifest.bzl)
- python-sdk: yes — `ensure(mirror_url=); OCX_INSTALL_MIRROR_URL` (../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:204,650)

### registry/index mirror (package traffic)

- ocx binary: yes — `OCX_MIRRORS; [mirrors."<host>"]` (../ocx/website/src/content/docs/reference/environment.md:426)
- www-setup: no
- rules_ocx: yes — `forwarded OCX_MIRRORS; config label` (../rules_ocx/ocx/private/repo_utils.bzl:50-65)
- python-sdk: yes — `OcxConfig.mirrors -> OCX_MIRRORS JSON` (../ocx-sdk-python/src/ocx_sdk/_env.py:279)
- sdkgen rust runtime: partial — `Ocx::with_env("OCX_MIRRORS", json) only` (../ocx/crates/ocx_sdkgen/templates/rust/runtime.rs:266)

### checksum verify of bootstrap download

- ocx binary: partial — `digest-addressed blobs (no knob)` (../ocx/website/src/content/docs/reference/command-line/index.md:8-28)
- www-setup: yes — `always on; no switch (sha256 from manifest row; exit 4)` (../www-setup/src/install.sh:545-560)
- setup-ocx: yes — `always on; <archive>.sha256 sidecar from release` (../setup-ocx/src/download.ts:127-132)
- devcontainer-features: yes — `always on; manifest digest` (../devcontainer-features/src/ocx/install.sh:478)
- rules_ocx: yes — `always on; ctx.download sha256` (../rules_ocx/ocx/private/download.bzl:45)
- python-sdk: yes — `always on; trust_cache=True skips cache re-hash; raises ChecksumMismatchError` (../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:520,589)

### signature verify (sigstore)

- ocx binary: yes — `--verify/--no-verify; OCX_NO_VERIFY; OCX_SIGSTORE_TRUSTED_ROOT; [[trust.policy]]` (../ocx/website/src/content/docs/reference/environment.md:571)
- www-setup: no (../www-setup/src/install.sh (grep sigstore|cosign|signature: no hit))
- setup-ocx: no (../setup-ocx/src (grep: no hit))
- devcontainer-features: no (../devcontainer-features/src/ocx/install.sh (grep: no hit))
- rules_ocx: yes — `ocx.policy allow_unverified, sigstore_trusted_root` (../rules_ocx/ocx/private/repo_utils.bzl:510-535)
- python-sdk: partial — `sigstore_trusted_root; per-call verify=; ambient OCX_NO_VERIFY always stripped; no sigstore check of the bootstrap archive` (../ocx-sdk-python/src/ocx_sdk/_env.py:53-60,298)

### managed config

- ocx binary: yes — `OCX_MANAGED_CONFIG; [managed]; self setup --managed-config` (../ocx/website/src/content/docs/reference/environment.md:412)
- www-setup: yes — `env OCX_MANAGED_CONFIG (read by ocx) or embedded @OCX_MANAGED_CONFIG@ -> --managed-config` (../www-setup/src/install.sh:57,124,1171-1173)
- setup-ocx: yes — `input managed-config -> ocx config setup` (../setup-ocx/action.yml:44)
- devcontainer-features: yes — `managedConfig (writes /etc/ocx/config.toml [managed])` (../devcontainer-features/src/ocx/devcontainer-feature.json)
- rules_ocx: yes — `config label; forwarded OCX_MANAGED_CONFIG` (../rules_ocx/ocx/extensions.bzl)
- python-sdk: partial — `OcxConfig.managed_config (MANAGED_CONFIG_DISABLED=''); client.config.setup(managed_config=); not an ensure() arg` (../ocx-sdk-python/src/ocx_sdk/_env.py:287; ../ocx-sdk-python/src/ocx_sdk/_client.py:3371-3412)

### explicit / hermetic config

- ocx binary: yes — `--config/OCX_CONFIG; OCX_NO_CONFIG` (../ocx/website/src/content/docs/reference/command-line/index.md:39)
- rules_ocx: yes — `config label; no_config` (../rules_ocx/ocx/extensions.bzl)
- www-setup: no
- python-sdk: yes — `OcxConfig.config, no_config` (../ocx-sdk-python/src/ocx_sdk/_env.py:241,261)
- sdkgen rust runtime: yes — `GlobalOptions.config (--config); no_config only via with_env` (../ocx/crates/ocx_sdkgen/tests/golden/rust/commands.rs:24)

### frozen tag resolution

- ocx binary: yes — `--frozen / OCX_FROZEN` (../ocx/website/src/content/docs/reference/command-line/index.md:66)
- www-setup: no (grep OCX_FROZEN: no hit)
- rules_ocx: yes — `ocx.package index (+ --frozen); forwarded OCX_FROZEN` (../rules_ocx/ocx/private/package.bzl:170)
- python-sdk: yes — `OcxConfig.frozen` (../ocx-sdk-python/src/ocx_sdk/_env.py:240)
- sdkgen rust runtime: yes — `GlobalOptions.frozen` (../ocx/crates/ocx_sdkgen/tests/golden/rust/commands.rs:37)

### patches (site companions)

- ocx binary: yes — `OCX_PATCHES; [patches]` (../ocx/website/src/content/docs/reference/environment.md:600)
- www-setup: no (grep OCX_PATCHES: no hit)
- rules_ocx: yes — `forwarded OCX_PATCHES; config label` (../rules_ocx/ocx/private/repo_utils.bzl:50-65)
- python-sdk: partial — `client.patch.sync() only; no config field (ambient OCX_PATCHES inherited)` (../ocx-sdk-python/src/ocx_sdk/_client.py:3461-3490)
- sdkgen rust runtime: partial — `generated patch commands; env via with_env` (../ocx/crates/ocx_sdkgen/templates/rust/runtime.rs:266)

### frozen patches (snapshot)

- ocx binary: yes — `OCX_PATCH_SNAPSHOT; ocx patch freeze` (../ocx/website/src/content/docs/reference/environment.md:608)
- www-setup: no
- rules_ocx: yes — `patch_snapshot attr` (../rules_ocx/ocx/extensions.bzl)
- python-sdk: no (grep OCX_PATCH_SNAPSHOT|freeze in ../ocx-sdk-python/src/ocx_sdk: no hit)

### offline

- ocx binary: yes — `--offline / OCX_OFFLINE` (../ocx/website/src/content/docs/reference/command-line/index.md:139)
- www-setup: partial — `OCX_INSTALL_NO_SETUP=1 (binary place only; still fetches manifest)` (../www-setup/src/install.sh:1159)
- rules_ocx: yes — `vendored dist_manifest; forwarded OCX_OFFLINE` (../rules_ocx/ocx/private/download.bzl:65)
- python-sdk: yes — `OcxConfig.offline; ensure() cache hit needs no network; DistSource.path()/data()` (../ocx-sdk-python/src/ocx_sdk/_env.py:239; ../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:215-218)
- sdkgen rust runtime: yes — `GlobalOptions.offline` (../ocx/crates/ocx_sdkgen/tests/golden/rust/commands.rs:35)

### install or home directory

- ocx binary: yes — `OCX_HOME` (../ocx/website/src/content/docs/reference/environment.md:268)
- www-setup: yes — `OCX_HOME (bin dir derived; validated)` (../www-setup/src/install.sh:292-306,990-1007)
- setup-ocx: yes — `input ocx-home` (../setup-ocx/action.yml:40)
- devcontainer-features: yes — `ocxHome, installDir` (../devcontainer-features/src/ocx/devcontainer-feature.json)
- rules_ocx: yes — `isolated_home` (../rules_ocx/ocx/extensions.bzl)
- python-sdk: partial — `ensure(cache_dir=) for the binary (XDG/LocalAppData cache, not $OCX_HOME); OcxConfig.home for runtime` (../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:321-337; ../ocx-sdk-python/src/ocx_sdk/_env.py:260)

### PATH or profile change

- ocx binary: yes — `self setup --no-modify-path/--no-profile/--profile/--hook/--completion; OCX_NO_MODIFY_PATH` (../ocx/website/src/content/docs/reference/command-line/self.md:52-145)
- www-setup: yes — `OCX_NO_MODIFY_PATH / --no-modify-path (forwarded); GITHUB_PATH append` (../www-setup/src/install.sh:913,1167,784)
- setup-ocx: partial — `adds tool-cache dir to PATH; never runs self setup` (../setup-ocx/src/setup.ts:60-75)
- devcontainer-features: partial — `shellActivation (ocx --offline env in shells); no self setup` (../devcontainer-features/src/ocx/configure.sh)
- python-sdk: no (../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:8 (no self setup, no profile edits, no PATH rewriting); OCX_NO_HOOK/OCX_NO_COMPLETIONS stripped _env.py:58-59)

### skip ocx self setup (binary only)

- www-setup: yes — `OCX_INSTALL_NO_SETUP / -NoSetup` (../www-setup/src/install.sh:108,1159)
- python-sdk: yes — `implicit: ensure() never runs self setup` (../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:8)

### proxy or CA trust

- ocx binary: yes — `OCX_EXTRA_CA_CERTS; HTTP(S)_PROXY, ALL_PROXY, NO_PROXY, SSL_CERT_FILE/DIR` (../ocx/website/src/content/docs/reference/environment.md:238-251)
- www-setup: partial — `OCX_INSTALL_CA_BUNDLE (file or inline PEM; handed on as OCX_EXTRA_CA_CERTS + SSL_CERT_FILE); proxy only via curl env` (../www-setup/src/install.sh:117,945-985)
- setup-ocx: no
- devcontainer-features: yes — `caBundle (build + OCX_EXTRA_CA_CERTS at run time)` (../devcontainer-features/src/ocx/devcontainer-feature.json)
- rules_ocx: partial — `forwarded OCX_EXTRA_CA_CERTS` (../rules_ocx/ocx/private/repo_utils.bzl:61)
- python-sdk: partial — `ensure(ca_bundle=)/OCX_INSTALL_CA_BUNDLE (file, replaces trust store); OCX_EXTRA_CA_CERTS not a config field, ambient only` (../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:176-182,204)

### registry auth

- ocx binary: yes — `OCX_AUTH_<REG>_TYPE/_USER/_TOKEN; DOCKER_CONFIG` (../ocx/website/src/content/docs/reference/environment.md:94)
- www-setup: no — `anonymous only` (../www-setup/src/install.sh (mirror doc: anonymous read))
- setup-ocx: partial — `github-token (GitHub API/release download only)` (../setup-ocx/src/download.ts:103)
- python-sdk: yes — `OcxConfig.auth (per-registry BasicAuth etc.), docker_config; DistSource.auth/headers (origin-bound)` (../ocx-sdk-python/src/ocx_sdk/_env.py:26,73; ../ocx-sdk-python/src/ocx_sdk/_dist.py:239-240)

### telemetry opt-out

- ocx binary: yes — `OCX_TELEMETRY=off; DO_NOT_TRACK; OTEL_SDK_DISABLED` (../ocx/website/src/content/docs/reference/environment.md:742-769)
- www-setup: no (grep telemetry in install.sh: no hit)
- python-sdk: no (grep OCX_TELEMETRY|DO_NOT_TRACK in ../ocx-sdk-python/src/ocx_sdk: no hit; ambient inherited)

### update-check suppression

- ocx binary: yes — `OCX_NO_UPDATE_CHECK; OCX_SELF_UPDATE` (../ocx/website/src/content/docs/reference/environment.md:557)
- www-setup: no (grep OCX_NO_UPDATE_CHECK in install.sh: no hit)
- setup-ocx: yes — `always sets OCX_NO_UPDATE_CHECK=1 (no input)` (../setup-ocx/src/setup.ts:46)
- devcontainer-features: yes — `noUpdateCheck (default true)` (../devcontainer-features/src/ocx/devcontainer-feature.json)
- python-sdk: yes — `OcxConfig.no_update_check (default True; written 1 or 0)` (../ocx-sdk-python/src/ocx_sdk/_env.py:250)

### force reinstall / idempotence

- www-setup: yes — `OCX_INSTALL_FORCE / -Force` (../www-setup/src/install.sh:111,1079)
- python-sdk: partial — `OCX_INSTALL_FORCE env only (no kwarg); trust_cache kwarg` (../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:187,214)

### consent / shell activation

- ocx binary: yes — `OCX_NO_CONSENT, OCX_CONSENT_PATHS, [shell.consent]` (../ocx/website/src/content/docs/reference/environment.md:199-223)
- devcontainer-features: yes — `consentPaths, shellActivation` (../devcontainer-features/src/ocx/devcontainer-feature.json)
- rules_ocx: partial — `pins OCX_NO_CONSENT=1` (../rules_ocx/ocx/private/repo_utils.bzl:45-90)
- python-sdk: yes — `OcxConfig.consent (False writes OCX_NO_CONSENT=1)` (../ocx-sdk-python/src/ocx_sdk/_env.py:257)

### project (ocx.toml) restore

- ocx binary: yes — `--project, OCX_PROJECT, OCX_NO_PROJECT` (../ocx/website/src/content/docs/reference/command-line/index.md:81)
- setup-ocx: yes — `project, groups, working-directory` (../setup-ocx/action.yml:20-28)
- devcontainer-features: yes — `pull, pullGroups` (../devcontainer-features/src/ocx/devcontainer-feature.json)
- rules_ocx: yes — `ocx.project groups/ocx_toml/ocx_lock` (../rules_ocx/ocx/extensions.bzl)
- www-setup: no
- python-sdk: partial — `per-call project args; ambient OCX_PROJECT/OCX_GLOBAL stripped` (../ocx-sdk-python/src/ocx_sdk/_env.py:54-55)
- sdkgen rust runtime: yes — `GlobalOptions.project, global` (../ocx/crates/ocx_sdkgen/tests/golden/rust/commands.rs:27-30)

### platform / libc selection

- www-setup: partial — `autodetect only (msvc fallback for gnullvm)` (../www-setup/src/install.sh:1040)
- setup-ocx: yes — `libc (gnu|musl)` (../setup-ocx/action.yml:16)
- devcontainer-features: yes — `libc (musl|gnu|auto)` (../devcontainer-features/src/ocx/devcontainer-feature.json)
- rules_ocx: yes — `triple` (../rules_ocx/ocx/extensions.bzl)
- python-sdk: partial — `autodetect incl. Rosetta/musl; no override kwarg` (../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:106,295)

### retry / timeout

- www-setup: partial — `fixed 3 attempts, 1s/2s backoff, no knob` (../www-setup/src/install.sh (download_to_file; reference.mdx 'Fixed behaviour'))
- python-sdk: yes — `ensure(retry=RetryPolicy, timeout=); OcxConfig.retry/timeout` (../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:155-156; ../ocx-sdk-python/src/ocx_sdk/_config.py:94-95)
- sdkgen rust runtime: partial — `Limits{max_stdout,max_stderr,cancel_grace}, CancelToken; no retry, no timeout` (../ocx/crates/ocx_sdkgen/templates/rust/runtime.rs:147-186)

### remote routing / blob dirs / default registry / insecure registries / yank override / extra CA (binary caps)

- ocx binary: yes — `--remote, --blob-dir, --blob-cache-dir, OCX_DEFAULT_REGISTRY, OCX_INSECURE_REGISTRIES, OCX_ALLOW_YANKED` (../ocx/website/src/content/docs/reference/environment.md:39,225,314)
- www-setup: no
- python-sdk: partial — `insecure_registries only; no remote/blob_dir/blob_cache_dir/allow_yanked/default_registry field` (../ocx-sdk-python/src/ocx_sdk/_env.py:317)
- rules_ocx: partial — `forwarded OCX_REMOTE, OCX_DEFAULT_REGISTRY, OCX_INSECURE_REGISTRIES; policy allow_yanked` (../rules_ocx/ocx/private/repo_utils.bzl:50-65)
- sdkgen rust runtime: partial — `GlobalOptions.remote, blob_dir, blob_cache_dir, index, jobs, log_level, color; rest via with_env` (../ocx/crates/ocx_sdkgen/tests/golden/rust/commands.rs:22-51)

### What the Python SDK lacks

- self-setup hand-off: no OCX_HOME install, shims, PATH/profile edits, --no-modify-path (by design, ../ocx-sdk-python/src/ocx_sdk/_bootstrap.py:8); binary lands in an XDG cache dir instead
- managed config at bootstrap: ensure() has no managed_config arg; only post-install client.config.setup() or OcxConfig.managed_config; no embedded-config equivalent
- inline PEM for the CA bundle (www-setup accepts file or inline PEM; Python docs say PEM file) and no handoff of the CA to the child as OCX_EXTRA_CA_CERTS/SSL_CERT_FILE
- OCX_INSTALL_NO_SETUP, NO_SMOKETEST, PRINT_PATH, DOWNLOADER, GITHUB_PATH export, OCX_INSTALL_QUIET/REPO (QUIET and REPO accepted but ignored, _bootstrap.py:35-38)
- force reinstall only via env OCX_INSTALL_FORCE, no kwarg
- libc/triple override (www-setup also autodetects only)
- vs the binary: no frozen patches (OCX_PATCH_SNAPSHOT/patch freeze), no OCX_PATCHES field, no --remote, --blob-dir/--blob-cache-dir, OCX_ALLOW_YANKED, OCX_DEFAULT_REGISTRY, OCX_EXTRA_CA_CERTS, OCX_TELEMETRY config fields (ambient env still inherited)

### What only the Python SDK has

- archive hardening: cache root symlink/owner/mode checks, single-member streamed extract, 0o700 binary, digest sidecar re-hash on cache hit (_bootstrap.py:340-430,589-616)
- min_version operator floor; channel selector; trust_cache; cache_dir
- DistSource.path()/data() local manifests, origin-bound auth/headers, sha256 required for off-canonical or mirrored URLs (_dist.py:223-263)
- retry policy and per-attempt timeout on bootstrap; Python-side retry on ocx exit codes
- discover() search order exe -> OCX_SDK_EXE -> PATH -> $OCX_HOME symlink, with trusted-location checks (_bootstrap.py:245-291,467)
- OcxConfig typed session config (25 fields) with with_config derivation, per-registry typed auth, records_dir/name, toolchain_dir, forge tokens, jobs, index, log_level
- _NEUTRALIZED_KEYS: always strips ambient OCX_PROJECT, OCX_GLOBAL, OCX_QUIET, OCX_NO_VERIFY, OCX_NO_HOOK, OCX_NO_COMPLETIONS from every child (_env.py:53-60)
- secret redaction choke point build_spawn_env; consent defaults to off; no_update_check defaults to on

### Passed through to ocx versus implemented natively

- version pin: www-setup/Python/devcontainer/rules_ocx/setup-ocx resolve it themselves from a manifest or GitHub; only `ocx self setup VERSION` hands it to the binary
- dist URL, archive mirror, bootstrap CA bundle, checksum, platform detect, extract: native to each installer/SDK; ocx binary is not yet present
- OCX_MIRRORS, OCX_OFFLINE, OCX_FROZEN, OCX_PATCHES, OCX_PATCH_SNAPSHOT, OCX_MANAGED_CONFIG, OCX_INDEX, OCX_JOBS, OCX_INSECURE_REGISTRIES, OCX_EXTRA_CA_CERTS, OCX_AUTH_*: env passthrough to ocx (rules_ocx forwards ambient; Python writes them from OcxConfig; Rust via with_env or GlobalOptions flags)
- managed config: www-setup forwards to `ocx self setup --managed-config` only when embedded and env empty; setup-ocx runs `ocx config setup`; devcontainer writes /etc/ocx/config.toml itself (native); Python writes env or calls `config setup`
- PATH/profile/shims: always delegated to `ocx self setup` (www-setup); setup-ocx and devcontainer implement their own PATH handling; Python and Rust do none
- signature verification: always inside ocx (--verify/OCX_NO_VERIFY/OCX_SIGSTORE_TRUSTED_ROOT); no installer or SDK verifies a signature on the bootstrap archive
- Rust SDK: GlobalOptions become argv flags (../ocx/crates/ocx_sdkgen/tests/golden/rust/commands.rs:22-56); env is parent env plus caller pairs plus forced OCX_BINARY_PIN (spawn.rs:42-58); no OcxConfig-like layer, no bootstrap

### Naming inconsistencies

- binary location: OCX_BINARY_PIN (ocx, Rust discover) vs OCX_SDK_EXE (Python only; Python does not read OCX_BINARY_PIN) vs exe= argument vs ocx-path output (setup-ocx)
- version: OCX_INSTALL_VERSION / --version / -Version / action version / feature version / rules ocx.download version / ensure(version=)
- dist URL: OCX_INSTALL_DIST_URL / distUrl / dist=DistSource / dist_manifest (label)
- archive mirror: OCX_INSTALL_MIRROR_URL / mirrorUrl / mirror_url, a different thing from OCX_MIRRORS / [mirrors] / OcxConfig.mirrors (package traffic)
- CA: OCX_INSTALL_CA_BUNDLE / caBundle / ca_bundle (bootstrap) vs OCX_EXTRA_CA_CERTS (binary)
- managed config: OCX_MANAGED_CONFIG / managed-config / managedConfig / managed_config / rules config label
- home: OCX_HOME / ocx-home / ocxHome / OcxConfig.home / isolated_home; installDir vs cache_dir
- update check: OCX_NO_UPDATE_CHECK / noUpdateCheck / no_update_check (defaults differ: setup-ocx forced on, devcontainer true, Python True, www-setup unset)
- verify toggle: OCX_NO_VERIFY / --no-verify / allow_unverified / verify=
- frozen patches: OCX_PATCH_SNAPSHOT / patch_snapshot; frozen tags: --frozen / index attr
- skip setup: OCX_INSTALL_NO_SETUP / -NoSetup; Python has no name for it
- consent: OCX_NO_CONSENT / consentPaths / OcxConfig.consent (polarity inverted)
- sha256-invalid manifest row exits 3 in www-setup but 4 in devcontainer-features (per verifier)

### Matrix notes

Cells omitted for a column mean no knob found or not applicable (not unknown). ocx binary, setup-ocx, devcontainer, rules_ocx cells rest on recon input plus spot greps (action.yml inputs, devcontainer option keys, download.ts/download.bzl checksums); not re-read line by line. www-setup and python-sdk cells were opened in source. Line numbers in www-setup install.sh differ by a few lines from recon (OCX_MANAGED_CONFIG block at 124, not 118-123). www-setup pwsh/nu/fish/elv dialects were not re-read. Python proxy handling relies on urllib defaults, unverified. Rust runtime has no bootstrap, no retry, no config struct: only discover, with_env, GlobalOptions, Limits, CancelToken, handshake.
