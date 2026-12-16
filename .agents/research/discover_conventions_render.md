# Research: conventions template render for a Rust library

Written: 2026-12-15 · Source: repo reading

Extends `research_governance_and_stack.md` (not repeated). Paths `../conventions/...` are siblings in the same parent directory. A real render ran into a scratch directory (succeeded, 25 files). Latest conventions tag is `v0.3.7`; the render used `--vcs-ref HEAD` (recorded `_commit: v0.3.7-1-g944cd31`); the real adoption should use `v0.3.7` or `scripts/adopt.sh`.

## 1. Render command and answers

- `copier` is NOT installed on this machine (`which copier` empty). `uvx` exists. Template requires `_min_copier_version: "9.18.2"` (`../conventions/copier.yml:4`). Baseline taskfile pins `COPIER_VERSION: "9.18.2"` (`../conventions/template/taskfiles/baseline.taskfile.yml:11`, rendered line 11).
- No `_tasks`/`_migrations`/`_jinja_extensions`, so no `--trust` (`copier.yml:1-2`).
- Command that worked (answers in a YAML file; `--data k=v` works too, `--data-file` is what I used):
  `uvx --from copier==9.18.2 copier copy --defaults --data-file <answers.yml> --vcs-ref v0.3.7 https://github.com/ocx-sh/conventions.git <dest>`
  Supported route: `../conventions/scripts/adopt.sh <dest> <fleet-key>` (reads answers from `fleet.toml`, adds `repo_owner` from the entry's `repo`, refuses a dirty tree, default ref = latest `v*` tag, stages and never commits; `adopt.sh:1-35`). So the fleet entry must exist first, which makes it the real entry point.
- Questions (`../conventions/copier.yml`), type / default / allowed:

| Key | Line | Type | Default | Allowed / note |
|---|---|---|---|---|
| `repo_name` | 21 | str | none (required) | free |
| `repo_owner` | 25 | str | `ocx-sh` | free |
| `profile` | 30 | str choice | `full` | `full`, `mirror` |
| `maintainers` | 38 | yaml list | `["michael-herwig"]` | non-empty list of logins (validator) |
| `bazel` | 51 | bool | false | when profile full |
| `languages` | 57 | multiselect | `[]` | bazel cmake dotnet go jvm nix python rust shell swift typescript; validator rejects others |
| `site` | 82 | yaml | null | null or `{dir, dist, deploy:bool, path?, paths?: [globs]}`; dir/dist/deploy required |
| `deep_os` | 116 | multiselect | `[ubuntu-latest]` | ubuntu-latest, ubuntu-24.04-arm, macos-latest, macos-15-intel, macos-26, windows-latest, windows-11-arm |
| `bazel_cache_write` | 138 | str | `main` | `main`/`trusted`; only asked when bazel true |
| `submodules` | 149 | bool | false | |
| `repo_workflows` | 155 | yaml | false | false or `{secrets: [NAME,...]}` |
| `zizmor_ignore` | 182 | yaml list | `[]` | `.github/workflows/<name>.yml` paths of tool-generated workflows |
| `theme_bundle` | 198 | bool | `site is not none` | |

- Answer set that fits (rendered fine):
```yaml
repo_name: ocx-sdk-rust
repo_owner: ocx-sh
profile: full
bazel: false
languages: [rust]
site: {dir: site, dist: site/dist, deploy: true, path: /integrations/rust, paths: ["docs/**", "src/**", "CHANGELOG.md"]}
deep_os: [ubuntu-latest, macos-latest, windows-latest]
theme_bundle: true
maintainers: [michael-herwig]
repo_workflows: false
submodules: false
zizmor_ignore: []
```
- Keys with no obvious value and what `../ocx-sdk-python/.copier-answers.yml` uses: `maintainers` `[michael-herwig]`; `repo_workflows: false`; `submodules: false`; `zizmor_ignore: []`; `site.paths` = `[docs/**, src/**, CHANGELOG.md]`; `repo_owner: ocx-sh`. `bazel_cache_write` is never asked (bazel false). Decision needed for Rust: `zizmor_ignore` stays `[]` unless a tool-generated release workflow (cargo-dist) is adopted; `site.paths` for a Rust repo is probably `docs/**`, `src/**`, `CHANGELOG.md` (src holds rustdoc), unverified whether more is wanted (e.g. `Cargo.toml`).
- `fleet.toml` answers differ from the answers file only by omitting `maintainers`, `repo_workflows`, `submodules`, `zizmor_ignore` and `paths` (see 6); defaults fill them.

## 2. What is rendered (real render, 25 files)

```
.agents/skills/.gitattributes        .claude/rules/.gitattributes   .claude/skills/.gitattributes
.opencode/rules/.gitattributes       .opencode/skills/.gitattributes
.copier-answers.yml  .gitleaks.toml  .pre-commit-config.yaml  AGENTS.md  CLAUDE.md
cliff.toml  grimoire.toml  ocx.toml  renovate.json  taskfile.yml  taskfiles/baseline.taskfile.yml
.github/ISSUE_TEMPLATE/{config,report}.yml  .github/renovate-local.json  .github/zizmor.yml
.github/workflows/{claude,deploy-site,issues,verify-basic,verify-deep}.yml
```
- NOT rendered: no licence, no editor config (`.editorconfig`), no `.gitignore`/`.gitattributes` at root, no `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `deny.toml`, `Cargo.toml`, no release workflow, no `.github/actions/setup` (it is referenced remotely as `ocx-sh/conventions/.github/actions/setup@<sha>`), no `site/` content, no `ocx.lock` (must be generated with `ocx lock`), no `.agents/memory/hex.md`. Hex file, licence, `.gitignore`, `LICENSE` are all repo work.
- Collisions with the target repo today: `grimoire.toml` exists and is in `_skip_if_exists` (`copier.yml:9-19`), so it is NOT overwritten. It differs from the rendered one: existing has `rust-essentials, code-docs-essentials, ci-essentials, docs-essentials, ux-essentials`, clients order claude/opencode/codex; rendered seed has `docs-essentials, code-docs-essentials, rust-essentials, ocx-theme`. Missing `ocx-theme` must be added by hand (baseline:check expects bundles docs-essentials, code-docs-essentials, `<lang>-essentials`, and `ocx-theme` when `theme_bundle`, `contract.md` "ocx.toml and grimoire.toml"). No `.gitattributes` files exist in `.claude/skills`, `.claude/rules`, `.opencode/*`, `.agents/skills` today (checked), so those five render without collision and do not touch `.claude/rules/*.md` or skills. `AGENTS.md`, `CLAUDE.md` do not exist yet (no collision; `adopt.sh` would move an existing CLAUDE.md into AGENTS.md). `opencode.json` and `grimoire.lock` are not template files. Copier wants a clean git tree: untracked `.claude/state/` is the only status entry; `adopt.sh` demands `git status --porcelain` empty (`adopt.sh:12`), so `.claude/state/` must be committed, ignored or removed, and the repo's "no commits on main" state matters (grimoire files are committed on branch `hex/sdk-family-contract`).
- Rendered stubs: `taskfile.yml` has only `verify` (lint, test, docs), `ci:lint`, `ci:test`, `ci:build`, `ci:docs`, `ci:deep` as `echo` stubs; `AGENTS.md` is a TODO skeleton.

## 3. Rust specifics

- Template gives a Rust repo exactly ONE language-specific thing: `rust-essentials` in `grimoire.toml` (`../conventions/src/grimoire.toml.jinja:12-15`), i.e. lore rules rust-quality, rust-cargo, code-docs. `ocx.toml.jinja` has only a python special case (uv under `[group.test.tools]`); grep for `rust|cargo` in `../conventions/src` outside taskfiles finds only a Bazel comment, the zizmor note about cargo-dist `release.yml` and renovate's `rust` "cargo (non-major)" group (`contract.md`, Renovate presets).
- Not given (plan must add): `Cargo.toml` (+workspace), `rust-toolchain.toml` (ocx uses 1.95.0, ocx-dist too), `rustfmt.toml` (max_width 120), clippy config and `ci:lint` body, `deny.toml`, nextest config and `ci:test` body with JUnit to `target/reports/junit/` (nextest `--message-format`/junit config needed), MSRV declaration (`rust-version`) and an MSRV CI job, `cargo-semver-checks`, `cargo-deny`, `cargo doc` + rustdoc gate, doctest wiring for docs examples, release/publish flow (release-plz, cargo-release or manual) and crates.io trusted publishing (OIDC, needs `id-token: write` in a hand-written workflow), a `release:bump-files` hook (bump `Cargo.toml`), a `release:validate`/`release:verify`, `.gitignore` (`target/`; note `target/reports` is the template's JUnit/docs-reports path), LICENSE, Rust toolchain provisioning in `ocx.toml` (tools like `rust`, `cargo-nextest`, `cargo-deny`, `cargo-semver-checks` must be published ocx.sh packages; unverified which exist), Windows/macOS cross handling for the three-OS deep tier.
- Reference for tasks to copy: `../ocx-dist/taskfile.yml` (`ci:lint` = `cargo fmt --check` + `cargo clippy --locked --all-targets -- -D warnings`; `ci:test` = `cargo test --locked`) and `../ocx/taskfiles/rust.taskfile.yml`. Not re-read here.
- Template trusted-publishing support: none. zizmor config (`../conventions/src/.github/zizmor.yml.jinja:14`) lists audits incl. `use-trusted-publishing`; a hand-written crates.io release workflow stays subject to zizmor and the all-SHA-pinned `uses:` rule.
- `ci:docs` comment says "Docs site build and Lighthouse gate" and the template provides no Lighthouse script; Python repo hand-wrote `site:lighthouse` (see 8).

## 4. CI

All workflows: `permissions: {}`, SHA-pinned `uses`, `persist-credentials: false`, no path filters (`contract.md` "Workflows").
- `verify-basic.yml` (pull_request, push main, merge_group, dispatch): `lint` (`task ci:lint`, `task lock:check`, `task baseline:check`, `task secrets`, `task workflows:lint` = actionlint + zizmor; setup groups `default,lint`), `test` (`default,test`; `task ci:test`, JUnit telemetry + `mikepenz/action-junit-report` reading `target/reports/junit/*.xml`), `docs` (since site set; `default,docs`; `task ci:docs`; uploads `target/reports/` as artifact `docs-reports`), `basic-gate` (single required check, `needs: [lint, test, docs]`). No `build` job because bazel false: `ci:build` is NOT run in CI at all (only `verify-basic` build job when bazel).
- `verify-deep.yml`: triggers cron `33 3 * * *` (minute = hash of repo name), `workflow_dispatch`, `workflow_call`, `pull_request: [labeled]` with label `run-deep`. Matrix `deep_os` (ubuntu/macos/windows), `fail-fast: false`; each leg installs groups `default,test` ONLY (not lint/docs/build/release) and runs `task ci:deep`, uploads `junit-<os>`. `nightly-red` job opens/updates/closes issue labelled `nightly-red` on scheduled runs. Dispatch: `gh workflow run verify-deep.yml --ref <branch>` (permitted by the owner's CI rules). Note: Windows runs `task ci:deep` through the runner default shell (bash on GitHub Windows runners, `ocx exec` must work there); unverified for Rust tools.
- `release:prepare` refuses unless the latest completed scheduled/dispatched verify-deep on the default branch is green (`contract.md` `release:prepare`).
- `claude.yml` PR review + @claude; `issues.yml` issue form relay; `deploy-site.yml` (push main on `site/**`, `ocx.toml`, `ocx.lock`, `docs/**`, `src/**`, `CHANGELOG.md`; env `ocx.sh`; builds with `task ci:docs`, deploys with `ocx-sh/website/.github/actions/deploy@v0.7.0` using `dist: site/dist`, `path: /integrations/rust/`).
- Secrets/settings expected: `OTEL_OTLP_AUTH` (optional, empty is fine), `CLAUDE_CODE_OAUTH_TOKEN` (empty = jobs skip green), `OCX_ISSUES_HOOK` (issues.yml), `BUNNY_STORAGE_KEY` + GitHub environment `ocx.sh` (deploy), labels `nightly-red` (auto-created), `run-deep` (must exist). Per-repo ruleset at rollout: `pull_request` 0 approvals, `non_fast_forward`, required check `basic-gate`, bypass OrganizationAdmin only. Renovate runs self-hosted from conventions against repos in `fleet.toml`; GitHub App access needed.

## 5. Drift

- Local: `task baseline:check` (`taskfiles/baseline.taskfile.yml` `baseline:check`) clones `_src_path` at `_commit`, runs `../conventions/scripts/baseline_check.py --template ... --repo .`, re-renders with recorded answers and diffs the template-owned paths (`MANIFEST.toml`), plus checks: required root tasks exist (`verify`, `ci:lint`, `ci:test`, `ci:build`, `ci:docs`, `ci:deep`), `ocx.toml` exact `X.Y.Z` pins and groups, `grimoire.toml` bundles/clients, Bazel rules, pnpm pin equals ocx's (`baseline_check.py:95-250`). Fleet-wide: `../conventions/drift/check.py` daily (status.yml cron `17 5`), flags listed in the prior research; `adopted` in `fleet.toml` is a flag the repo has the file; unreadable repo = `unreachable`.
- Template-owned (never hand-edit; from `../conventions/MANIFEST.toml`): `.copier-answers.yml`, `taskfiles/baseline.taskfile.yml`, `.pre-commit-config.yaml`, `cliff.toml`, `renovate.json`, `CLAUDE.md`, `.github/workflows/{verify-basic,verify-deep,claude,issues,deploy-site}.yml`, `.github/zizmor.yml`, `.github/ISSUE_TEMPLATE/{config,report}.yml`, the five `.gitattributes` under client skill/rule dirs.
- Seeded-once (repo-owned afterwards): `taskfile.yml`, `ocx.toml`, `grimoire.toml`, `AGENTS.md`, `.gitleaks.toml`, `.github/renovate-local.json`, `.github/workflows/{basic,deep}-repo.yml` (only with `repo_workflows`), `.bazelrc`, `MODULE.bazel`.
- Deliberate deviation: I found NO per-file waiver mechanism (grep `deviat|waiv|exempt` in baseline_check.py and docs finds none). Escape hatches that exist: `zizmor_ignore` (tool-generated workflows), `repo_workflows` (repo-owned `basic-repo.yml`/`deep-repo.yml` jobs called from verify-*), repo-owned hooks (`hooks:pre-commit`, `hooks:repo-commit-msg`, `release:gate`, `release:bump-files`, `release:validate`, `release:verify`), `.github/renovate-local.json`, `.gitleaks.toml` allowlist. A change to a template-owned file means a change in `ocx-sh/conventions` then `task copier:update`. `excluded = true` + `reason` in fleet.toml excludes a whole repo from drift. Anything beyond that is `unverified`.
- Consequence for a release workflow: a hand-written `.github/workflows/release.yml` is not in MANIFEST, so it is repo-owned and allowed (ocx-sdk-python has one). If generated by a tool, list it in `zizmor_ignore`.

## 6. `fleet.toml`

Python entry verbatim (`../conventions/fleet.toml:38-52`):
```toml
[repos.ocx-sdk-python]
repo = "ocx-sh/ocx-sdk-python"
path = "ocx-sdk-python"
iteration = 1
adopted = false
excluded = false

[repos.ocx-sdk-python.answers]
repo_name = "ocx-sdk-python"
profile = "full"
bazel = false
site = { dir = "site", dist = "site/dist", deploy = true, path = "/integrations/python" }  # Astro base /integrations/python/
languages = ["python", "typescript"]
deep_os = ["ubuntu-latest", "macos-latest", "windows-latest"]
theme_bundle = true
```
Proposed Rust entry (insert after it; iteration 1 as canary sibling, `adopted = false` until the first render lands, drift script keys `adopted` off the remote `.copier-answers.yml`):
```toml
[repos.ocx-sdk-rust]
repo = "ocx-sh/ocx-sdk-rust"
path = "ocx-sdk-rust"
iteration = 1
adopted = false
excluded = false

[repos.ocx-sdk-rust.answers]
repo_name = "ocx-sdk-rust"
profile = "full"
bazel = false
site = { dir = "site", dist = "site/dist", deploy = true, path = "/integrations/rust" }  # Astro base /integrations/rust/
languages = ["rust"]
deep_os = ["ubuntu-latest", "macos-latest", "windows-latest"]
theme_bundle = true
```
Caveats: `adopt.sh` passes only the `answers` table plus `repo_owner`, so `site.paths` is omitted unless added to the entry (python's own `.copier-answers.yml` has `paths` while its fleet entry does not, i.e. python's rendered answers were set by hand: the two diverge, unverified which wins on `copier update`; copier update reuses `.copier-answers.yml`). The fleet URL root `/integrations/rust` also needs a claim in the theme's `nav.json` (comment in python's astro config line 1: "a claim in the theme's nav.json", repo `ocx-sh/website`/theme, unverified where). `contract.md` also says a non-empty `path` is rendered with a trailing slash "as the nav claims expect".

## 7. Tool pins

- `ocx.toml` (seeded, rendered above): `[tools] task = ocx.sh/go-task/task:3.53.1`; `[group.lint.tools]` prek 0.5.5, gitleaks 8.30.1, actionlint 1.7.12, grim `ocx.sh/grimoire/cli:0.17.0`, uv 0.13.0; `[group.test.tools]` EMPTY (comment: "The repo adds its runtimes and test tools here"; CI test and deep jobs install `default,test`); `[group.docs.tools]` node 24.21.0, pnpm 11.22.0 (only with site); `[group.release.tools]` git-cliff 2.14.2. No `build` group (bazel false). Form: `ocx.sh/<org>/<pkg>:X.Y.Z`, exact, no `latest`, no major/minor tags (`baseline_check.py` `check_ocx` enforces; only profile mirror floats `:0.6`). `ocx.lock` tracked, made with `ocx lock`; Renovate regex manager matches `ocx.sh/<org>/<pkg>:X.Y.Z` with versioning `regex:^(\d+)\.(\d+)\.(\d+)$` and postUpgrade `ocx lock`.
- Rust tools: NONE pinned. A Rust repo gets no rust toolchain, nextest, deny or semver-checks entries; they go in `[group.test.tools]` (and `[group.lint.tools]`).
- Binding `ocx = "ocx.sh/ocx/cli:0.7.0-canary_20261214191621"`: the seeded `[group.test.tools]` is the right place (empty and repo-owned). BUT the exact-pin check requires `X.Y.Z`; the regex in the Renovate manager and (probably) `check_ocx` reject a `-canary_...` build tag. I did not read `baseline_check.py` `check_ocx` (lines 126-150) in detail: marked `unverified`, must be tested by running `task baseline:check` with that pin. Python repo has no ocx binding in `ocx.toml`; it provisions the binary in code at `TESTED_OCX_VERSION` (`taskfile.yml` `test:contract`). Also the `ocx` binary running `ocx exec -g test` already comes from setup-ocx in CI (pinned in the conventions setup action), so an extra `ocx` pin in the test group is a second copy.
- Python `ocx.toml` shows adopters add `lychee` (lint) and extra tool pins freely, and grim is `0.14.3` there vs `0.17.0` in a fresh render (drift is detected as stale-pin by `drift/check.py`, not by baseline:check).

## 8. Docs site scaffold (`../ocx-sdk-python/site/`)

- Template-provided: NOTHING under `site/`. Template gives only: `docs` job in verify-basic, `deploy-site.yml`, `node`/`pnpm` in `[group.docs.tools]`, the `ocx-theme` bundle, and the stub `ci:docs`. Contract only says "With a site: `ci:docs` runs the repo's Lighthouse gate" (`contract.md`) and `baseline_check.py` `check_pnpm` ties `packageManager` to the ocx pnpm pin.
- Hand-written in ocx-sdk-python (all repo-owned): `site/package.json` (Astro 7.3.5, `@astrojs/starlight` 0.42.4, `@ocx-sh/theme` 0.5.0, `starlight-pydocs` 0.3.0 for the API reference via griffe, dev deps lighthouse, @lhci/cli, playwright-core; scripts `gen`, `dev`, `build` = `pnpm gen && astro build`, `check` = `ocx-site check --dist dist && node scripts/check-reference.mjs`, `lighthouse`, `test`), `astro.config.mjs` (`base: '/integrations/python/'`, `trailingSlash: 'always'`, Starlight plugin `ocxTheme()` from `@ocx-sh/theme/starlight`, sidebar), `scripts/gen-content.mjs` (copies `../docs/**/*.md` and CHANGELOG into `site/src/content/docs`, `docs/` stays the source), `scripts/lighthouse.mjs` + `lighthouse.budgets.mjs` + tests, `scripts/check-reference.mjs`, `reference-groups.mjs`, components (`ClassDoc`, `ModuleDoc`, `Signature`), `plugins/group-titles*`, `src/content.config.ts`, `src/styles/site.css`, `tsconfig.json`, `pnpm-lock.yaml`, `pnpm-workspace.yaml`. Content lives in `../ocx-sdk-python/docs/` (`index.md`, `guide/`, `reference/`, `contributing/`, `changelog.md`), pages carry `<!-- doc_type -->` / `<!-- doc_tier -->` comments per the docs-quality rule.
- The `@ocx-sh/theme` package provides `ocx-site check` (layout check); the theme bundle from lore is `ocx-theme` (not present in `grimoire-lore` per the prior research, the grim bundle may not resolve; `unverified`, verify with `grim install` before adding).
- Example testing is Python-specific: root `conftest.py` uses Sybil to run every fence in `docs/**/*.md` and `README.md` as pytest items; fence languages `python`, `python-contract`, `python-acceptance`, `python-no-run`; docstrings in `src/` compile-checked. For Rust, no equivalent is rendered: a Rust repo must use rustdoc doctests plus a runner for the Markdown (`include_str!`-style doctests, `skeptic`, or `mdbook test`-like); docs-quality rule DOC-EX-01/02/20 asks for a test bound to each example and a fence-tier suffix. API reference: Python uses starlight-pydocs; a Rust equivalent is `unverified` (rustdoc JSON to Markdown, or link out to docs.rs).
- Deploy: template `deploy-site.yml` (see 4) builds via `task ci:docs` and pushes `site/dist` to Bunny under `/integrations/rust/`. The Python site's `ci:docs` = `docs:build` (pnpm install --frozen-lockfile, `pnpm build`, `pnpm check`) then `site:lighthouse` (playwright chromium + `pnpm lighthouse`), with `LH_HTML=1` env.

## Surprises and gaps (compact)

- copier missing locally; use `uvx --from copier==9.18.2`.
- The template does nothing for Rust beyond a lore bundle; every Rust task body is stubbed `echo`.
- `ci:build` never runs in CI without bazel; a publishable crate's build/package check must live in `ci:lint`, `ci:test` or `ci:deep`.
- Deep tier legs install only `default,test`: Rust toolchain, nextest, etc. must be in the test group.
- Existing `grimoire.toml` is kept (skip-if-exists) and lacks `ocx-theme`; `baseline:check` will demand it.
- Canary-tagged `ocx` pin vs the exact `X.Y.Z` rule: `unverified`, likely fails baseline:check and Renovate regex.
- No deviation/waiver file; only the listed hooks and `zizmor_ignore`.
- `site/` is wholly hand-written; Starlight + `@ocx-sh/theme` + `ocx-site check` + Lighthouse is the Python recipe to copy, `starlight-pydocs` and Sybil have no Rust analogue.
