# Would-be issues for the sdk-family run

Paste-ready drafts for work in other repositories that this run may not do. Nothing here is opened or sent.
Pull request references point at the real repositories. Each entry has a target, a title, a body and one acceptance line.

## 1. ocx-sh/grimoire-lore: feat(lore): publish the sdk-family bundle

Target: `ocx-sh/grimoire-lore`

Context: `ocx-sh/ocx-sdk-rust` authored the SDK family rule, its reference skill and a bundle. They live under `lore/` there and are installed by path source. Publishing them here lets every SDK repository install one bundle.

Files, from `ocx-sh/ocx-sdk-rust` `lore/` to this repository:

| Source in ocx-sdk-rust | Destination here |
|---|---|
| `lore/rules/sdk-family.md` | `rules/sdk-family.md` |
| `lore/skills/sdk-family-reference/` (`SKILL.md`, `contract.md`, `gates.md`, `languages.md`) | `skills/sdk-family-reference/` |
| `lore/bundles/sdk-family-essentials.toml` | `bundles/sdk-family-essentials.toml` |
| `lore/docs/sdk-family.md`, `sdk-family-reference.md`, `sdk-family-essentials.md` | `docs/` with the same names |
| a logo, for example a copy of `assets/lore.svg` | `assets/lore-sdk.svg` |

Add these entries to `publish.toml`, from `lore/publish.toml`, each with the logo key the neighbouring entries use:

```toml
[rules.sdk-family]
version = "0.1.0"
description = { readme = "docs/sdk-family.md", logo = "assets/lore-sdk.svg" }

[skills.sdk-family-reference]
version = "0.1.0"
description = { readme = "docs/sdk-family-reference.md", logo = "assets/lore-sdk.svg" }

[bundles.sdk-family-essentials]
version = "0.1.0"
description = { readme = "docs/sdk-family-essentials.md", logo = "assets/lore-sdk.svg" }
```

Add one `check-artifacts.py` line for the new rule and bundle to the `artifacts` task in `taskfile.yml`, in the form of the `rust-essentials` line.
The rule has no `paths:` glob, so it needs no `--root` consumer.

After the publish, `ocx-sh/ocx-sdk-rust` replaces its three path sources in `grimoire.toml` (`[skills] sdk-family-reference`, `[rules] sdk-family`) with `sdk-family-essentials = "ghcr.io/ocx-sh/lore/sdk-family-essentials:latest"` under `[bundles]`. It also deletes `agent-config/sdk-family.md`.

Acceptance: `ocx exec task -- task verify` passes in `ocx-sh/grimoire-lore` and `grim publish --dry-run` lists the three new artifacts.

Unconfirmed: the logo file name, the exact form of the `artifacts` task line, and the dry-run flag.

## 2. ocx-sh/conventions: chore(fleet): track ocx-sdk-rust

Target: `ocx-sh/conventions`

Context: `ocx-sdk-rust` is rendered from the template at `v0.3.7` but `fleet.toml` has no entry, so the drift check skips it. Add the entry from its `.copier-answers.yml`.

Add to `fleet.toml`, after `repos.ocx-sdk-python`:

```toml
[repos.ocx-sdk-rust]
repo = "ocx-sh/ocx-sdk-rust"
path = "ocx-sdk-rust"
iteration = 1
adopted = true
excluded = false

[repos.ocx-sdk-rust.answers]
repo_name = "ocx-sdk-rust"
profile = "full"
bazel = false
site = { dir = "site", dist = "site/dist", deploy = true, path = "/integrations/rust", paths = ["docs/**", "src/**", "CHANGELOG.md"] }  # Astro base /integrations/rust/
languages = ["rust"]
deep_os = ["ubuntu-latest", "macos-latest", "windows-latest"]
theme_bundle = true
```

Acceptance: the drift check in `ocx-sh/conventions` (`drift/check.py`) lists `ocx-sdk-rust` and reports no drift against `v0.3.7`.

Unconfirmed: the `iteration` value, and whether `maintainers` and `repo_workflows = false` belong in `answers`.

## 3. ocx-sh/conventions: feat(template): install a headless browser before the docs gate

Target: `ocx-sh/conventions`

Context: the docs job of `src/.github/workflows/verify-basic.yml.jinja` and `src/.github/workflows/deploy-site.yml.jinja` runs `task ci:docs` with no step that installs a browser. The accessibility gate needs Chromium. `ocx-sdk-rust` works around it in `site/a11y/run.sh`, which runs `npx playwright-core install --with-deps chromium-headless-shell` when `CI` is set. The workflow files are template-owned, so the repository cannot add a step.

Proposal: add a copier question `site.browser` (default `false`). When true, both docs jobs gain a step before `task ci:docs`:

```yaml
- name: Install the headless browser
  run: npx playwright-core install --with-deps chromium-headless-shell
  working-directory: site/a11y
```

Acceptance: render the template with `site.browser: true`, run `actionlint` on both workflows, and run `task baseline:check` in a rendered repository with no drift.

Unconfirmed: the copier question file name and the exact job layout.

## 4. ocx-sh/website: feat(theme): claim /integrations/rust/ and fix accessibility defects

Target: `ocx-sh/website`

Context: `ocx-sdk-rust` serves its docs under `/integrations/rust/` and patches the theme package locally in `site/patches/@ocx-sh__theme.patch`. Each patch hunk carries a `shortcut:` comment that points here.

Part (a), navigation: add a Rust entry to `packages/theme/src/nav.json` under the integrations section, next to the Python entry, and its hub entry. Update the test twins that assert the nav entries. Take the exact entry from the `nav.json` hunk of the patch.

Part (b), defects the local patch fixes, found with axe 4.14.1 and `page_structure.py`:

- `label-content-name-mismatch` (WCAG 2.5.3, serious) on `#dialog\:search\:trigger` in `src/starlight/Search.astro`. The label is "Search" but the visible text is "search Ctrl K". Render the key labels as generated content (`data-key` with `::before { content: attr(data-key) }`). Keep `aria-keyshortcuts`.
- UX-A11Y-33, links "all integrations" and "integrations" both point at `/integrations/`. Source: `src/nav.json` hub `all`, shown by `src/components/EcosystemMenu.astro`. Make `all` read "integrations →".
- UX-A11Y-33, "all apps" and "apps" both point at `/apps/`. Make `all` read "apps →". The hub `more` and the mobile label "learn" share the same shape for `/learn/`.
- UX-A11Y-33, "GitHub" points at two targets: `src/components/SiteHeader.astro` (`.ocx-header__tool`, org page) and Starlight's `social` link. Label the header link "ocx-sh on GitHub".
- UX-A11Y-33, "Overview" (first "On this page" entry, `#_top`) shares each page URL with the sidebar title. Set its text to the page title in the theme's route middleware.

Then cut a theme release. `ocx-sh/ocx-sdk-rust` drops its patch when it raises the theme version.

Acceptance: the theme test suite in `ocx-sh/website` passes and the axe run on a stub site reports none of the five findings.

Unconfirmed: the test twin file names, and the Python entry shape in `nav.json`.

## 5. ocx-sh/ocx: docs(website): add the Rust SDK integration page

Target: `ocx-sh/ocx`

Context: the Rust SDK has a site at `/integrations/rust/`. The ocx website needs a short page that links to it, as for the Python SDK.

Files:

- `website/src/content/docs/integration/rust.mdx`: the full content is `.agents/drafts/ocx-website-integration-rust.mdx` in `ocx-sh/ocx-sdk-rust`. Copy it unchanged.
- The website sidebar config: add a line for `integration/rust`, after `python`.
- `website/src/content/docs/integration/index.md`: add a line that lists the Rust SDK, in the form of the Python line.

This is not part of the sdkgen release grant.

Acceptance: `task website:build` (or the repository's website build task) passes and `/integration/rust/` renders.

Unconfirmed: the sidebar config path, the build task name, and the form of the `index.md` line.

## 6. ocx-sh/index: claim cargo-semver-checks and cargo-shear

Target: `ocx-sh/index`

Context: `ocx-sdk-rust` installs both tools with `task tools:install` (`scripts/install_tool.py`), which fetches pinned release archives and checks their sha256. No index packages exist, so `ocx.toml` cannot list them. Neighbouring entries are `p/embarkstudios/cargo-deny.json` and `p/nextest-rs/cargo-nextest.json`.

Files: two claims, each with the keys of `p/ocx/cli.json` that a first claim needs (`name`, `repository`, `owners`, `status`, `deprecated_message`, `created`, `desc`, `tags`, plus `upstream` and `source`):

- `p/obi1kenobi/cargo-semver-checks.json`, name `ocx.sh/obi1kenobi/cargo-semver-checks`. Upstream release `v0.52.0`, as pinned in `scripts/install_tool.py`.
- `p/boshen/cargo-shear.json`, name `ocx.sh/boshen/cargo-shear`. The version is the pin in `scripts/install_tool.py`.

The packages themselves must be published to the registry the claim names. When both exist, `ocx-sdk-rust` binds them in `ocx.toml` and deletes `scripts/install_tool.py` and `task tools:install`.

Acceptance: the required checks `schema-validate`, `bot-test`, `bot-audit`, `workflows-lint` and `schema-validate-pr` pass on the claim pull request.

Unconfirmed: the upstream owner of cargo-shear, the `upstream` and `source` key forms, and where the packages are published.

## 7. ocx-sh/ocx: sdkgen follow-ups from ADR R4

Target: `ocx-sh/ocx`

Context: the Rust SDK ADR lists three additive follow-ups, each a patch release. This run did not do them.

- `ic-sdkgen-kept-required`: in the generator, an argument that the contract marks required keeps its place as a `new` parameter when an optional one is added later, so a later contract change does not break callers. See ADR line 225 of `.agents/adrs/adr_ocx_sdk_rust_architecture.md` in `ocx-sh/ocx-sdk-rust`.
- `cli.json` mutating marker: add a per-command `mutating` field to `cli.json`. The generator derives `contract::MUTATING` from it and drops its generator-owned table (ADR line 550).
- `ic-corpus-cases`: new conformance cases in the corpus (ADR line 787).

Acceptance: `cargo test -p ocx_sdkgen` passes with a generator test that lists `package push` as mutating from `cli.json` alone.

Unconfirmed: the precise meaning of `ic-sdkgen-kept-required` and `ic-corpus-cases`. Read ADR lines 225 and 787 before work.

## 8. ocx-sh/ocx-sdk-rust: build(sdkgen): move the generator and test pins to the released ocx 0.7.0

Target: `ocx-sh/ocx-sdk-rust`

Context: `ocx.toml` binds `sdkgen` and `ocx` to the tag `0.7.0-canary_20261215193821`. The registry keeps only the newest canary builds, so this tag will be pruned and `ocx lock` will then fail.

Steps, once `ocx` 0.7.0 is released: set both bindings in `ocx.toml` to the released `0.7.0_<timestamp>` tag and run `ocx lock`. Put `<ref>:<tag>@<index digest>` in the `sdkgen` record of `Cargo.toml` and in the `generator:` line of `tests/conformance/PROVENANCE` and `tests/fixtures/contract/PROVENANCE`. The index digest is `pinned_digest` in `ocx --format json package inspect <ref>:<tag>`.

Acceptance: `task scripts:records`, `task sdkgen:check`, `task sdkgen:corpus-check` and `task test:integration` pass.

## 9. ocx-sh/ocx: fix(ci): pin the setup action to an ocx version that reads lock version 4

Done: merged with [ocx-sh/ocx pull request 856](https://github.com/ocx-sh/ocx/pull/856). Do not open it.

## 10. ocx-sh/conventions: fix(template): keep the changelog declaration and carry the SDK facts in release notes

Target: `ocx-sh/conventions`

Context: `release:prepare` in the template taskfile regenerates `CHANGELOG.md` with `git-cliff --tag X -o CHANGELOG.md`. The `cliff.toml` header has no `doc_type: changelog` declaration, so the docs gate that wants it fails on the generated file, and the regeneration drops every hand-written Unreleased entry. `ocx-sdk-rust` hand-adds the declaration and Unreleased entries today, and the first release removes both.

Proposal: put the `<!-- doc_type: changelog -->` declaration in the `cliff.toml` header. Add the generator commit, the minimum and tested `ocx` versions and the MSRV to the release notes the template renders, so a release page states what the crate was built and tested against. Keep a Documentation group so docs-only commits show.

Acceptance: `git-cliff --tag 0.1.0` on a rendered repository starts with the declaration, and `docs:check` passes on the generated `CHANGELOG.md`.

Unconfirmed: where the SDK facts are read from (`Cargo.toml` metadata or the version records) and whether the template may carry repo-specific fields.

## 11. ocx-sh/conventions: fix(baseline-check): accept an accessibility gate as the equivalent of the Lighthouse budget

Target: `ocx-sh/conventions`

Context: `scripts/baseline_check.py` (C-014) reads `task --summary ci:docs` and fails unless the text contains `lighthouse`. `ocx-sdk-rust` runs the accessibility gate (`docs:a11y`, UX-VERIFY-07) in `ci:docs` and has no Lighthouse budget (UX-VERIFY-24). The repository carries one `echo` command in `ci:docs` that names Lighthouse to satisfy the check, which proves nothing about the site.

Proposal: C-014 accepts a task named `docs:a11y` or `site:a11y` in the `ci:docs` summary as the equivalent, and still demands Lighthouse when neither is present.

Acceptance: `task baseline:check` passes in a rendered repository whose `ci:docs` runs `docs:a11y` and never names Lighthouse, and fails when `ci:docs` runs neither.

Unconfirmed: whether the template wants the equivalent to be configurable by a copier question.

## Owner acts

These are not issues. Only the owner can do them.

- Create the Bunny storage zone `sh-ocx-ocx-sdk-rust` with its edge rule, and add `BUNNY_STORAGE_KEY` to the `ocx.sh` environment of `ocx-sh/ocx-sdk-rust`. The docs deploy needs both. This also covers the CDN zone.
- Add the `run-deep` label and the `basic-gate` ruleset.
- Publish the first release to crates.io with a one-time token, because crates.io registers a trusted publisher only for an existing crate.
- Then register `ocx-sh/ocx-sdk-rust` and `release.yml` as the trusted publisher. The workflow keeps `id-token: write`, `rust-lang/crates-io-auth-action@v1` and the optional environment.
- Add a `0.7.0` row to `dist.json` for `TESTED_OCX` before the first publish.
- Merge the pull request of `ocx-sh/ocx-sdk-rust`.
- Release `ocx` 0.7.0.
