# Research: docs site and lore bundle authoring

Written: 2026-12-15 · Source: repo reading

Read-only discovery for two deliverables of the SDK family plan: a Starlight docs site mounted at `/integrations/rust`, and an `sdk-family` rule bundle in `../grimoire-lore`. Extends `research_governance_and_stack.md` and the `## Decisions` of `../discussions/sdk-family-contract.md`. Line numbers are as read on 2026-12-15. Anything not checked is marked `unverified`.

## Direct answer

- The mount is claimed in a third repo, `../website` (`packages/theme/src/nav.json`), not in `../ocx`. A new site needs a claim there plus a theme release, then a Bunny storage zone and secret, before `/integrations/rust/` can deploy.
- The Python site is a thin Starlight shell over markdown that lives in `docs/` at the repo root. A script copies it into `site/src/content/docs/` at build time.
- Rust has no `.rs` row in the docs-quality harness `RUNNERS` table, and no Sybil equivalent for markdown fences. The binding needs a small project config edit and a test file per page.
- Grimoire-lore has no unscoped rule today. "Always-on" means omitting `paths:`. The rule body cap is 200 lines, and the rule plus its reference skill pair is the established shape.

## Part A: docs site

### A1. The Python SDK site (`../ocx-sdk-python`)

| Item | Finding | Evidence |
|---|---|---|
| Framework | Astro 7.3.5 with Starlight 0.42.4, pnpm, ESM | `../ocx-sdk-python/site/package.json` (dependencies) |
| Theme | npm package `@ocx-sh/theme` 0.5.0, used as the Starlight plugin `ocxTheme()` from `@ocx-sh/theme/starlight`. Source is `../website/packages/theme`. Pinned in `minimumReleaseAgeExclude` so the 7-day release-age gate does not block the exact pin | `site/astro.config.mjs:3`, `site/pnpm-workspace.yaml`, `../website/HANDOVER.md:127` |
| Theme bundle | `theme_bundle: true` in copier answers installs the `ocx-theme` grim bundle (the `ocx-theme-*` skills), `ghcr.io/ocx-sh/lore/ocx-theme:latest` | `../ocx-sdk-python/grimoire.toml:7`, `.copier-answers.yml:28`. The bundle file is not in `../grimoire-lore/bundles/`, so its source is `unverified` (the website repo has `skills/ocx-theme-*`) |
| Config | `site/astro.config.mjs`. `base: '/integrations/python/'`, `trailingSlash: 'always'`, title `ocx-sdk`, `editLink` to `docs/`, explicit hand-written sidebar | `astro.config.mjs:10-14,17-20,45-85` |
| Extra plugins | `starlight-pydocs` 0.3.0 builds the API reference with griffe. A local `ocxGroupTitles` plugin. Not needed for Rust, where docs.rs holds the API | `astro.config.mjs:6,25-47` |
| Content source | `docs/` at the repo root is the source of truth. `site/scripts/gen-content.mjs` generates `site/src/content/docs/` from `../docs` and `../CHANGELOG.md`, and splits over-budget pages at named `##` headings | `site/scripts/gen-content.mjs:1-3,28-42` |
| Content config | stock `docsLoader()` plus `docsSchema()` | `site/src/content.config.ts` |
| Fence aliases | Shiki `langAlias` maps the tier fences (`python-contract`, `python-no-run`, `pycon`) to `python` | `astro.config.mjs:22` |
| Example testing | Sybil, wired in the root `conftest.py`, collects `docs/**/*.md` and `README.md`. Tiers by fence language: `python` runs, `python-contract` needs `OCX_SDK_CONTRACT=1`, `python-acceptance` needs a compose stack, `python-no-run` is `ast.parse` only | `../ocx-sdk-python/conftest.py:1-37,87`, `pyproject.toml:81-84` |
| Build | `pnpm build` = `pnpm gen && astro build`. `pnpm check` = `ocx-site check --dist dist && node scripts/check-reference.mjs`. `pnpm lighthouse`, `pnpm test` (node:test). Tasks: `task docs:build` (install, build, check), `task site:lighthouse`, `task ci:docs` | `site/package.json` scripts, `../ocx-sdk-python/taskfile.yml:53-60,151-185` |
| Layout check | `ocx-site check` is a theme binary: `ocx-site check [--dist <dir>] [--repo <owner/name>] [--path <p>]`, exit 0 ok, 1 failure, 2 usage | `../website/packages/theme/bin/ocx-site.mjs:14` |
| Deploy | `.github/workflows/deploy-site.yml`, "ocx-baseline: template-owned" (copier). Trigger: push to `main` on `site/**`, `ocx.toml`, `ocx.lock`, `docs/**`, `src/**`, `CHANGELOG.md`, plus `workflow_dispatch`. Environment `ocx.sh` (main only). Steps: checkout, `ocx-sh/conventions/.github/actions/setup` with groups `default,docs`, `task ci:docs`, then `ocx-sh/website/.github/actions/deploy@v0.3.0` with `dist: site/dist`, `path: /integrations/python/`, secret `BUNNY_STORAGE_KEY` | `../ocx-sdk-python/.github/workflows/deploy-site.yml:1-49` |
| How it lands under `/integrations/python` | The deploy action uploads `dist` to the repo's own Bunny storage zone `sh-ocx-<repo>`. The prod pull zone routes the claimed path to that zone with an `OriginStorage` edge rule derived from the `nav.json` claim | `../website/HANDOVER.md:175-181,198-205`, `infra/bunny/__snapshots__/plan-prod.json:345-357`, `match-golden.txt:10` |

Content tree of `../ocx-sdk-python/docs/` (27 pages). Declarations read from the first lines of each page.

| Page | doc_type | doc_tier |
|---|---|---|
| `index.md` | landing | first-steps |
| `changelog.md` | changelog | none |
| `guide/quickstart.md` | tutorial | first-steps |
| `guide/bootstrap.md` | how-to | everyday |
| `guide/run-pinned-tools.md`, `pytest-fixture.md`, `cross-platform.md`, `async.md`, `from-subprocess.md`, `projects.md`, `authoring.md`, `troubleshooting.md` | how-to | everyday |
| `guide/reproducible-ci.md`, `hermetic-ci.md`, `vendoring.md` | how-to | integration |
| `guide/concepts/why-a-wrapper.md`, `compatibility.md`, `concurrency.md`, `errors-and-security.md` | explanation | none |
| `reference/api.md`, `command-map.md`, `environment.md`, `compatibility-checklist.md` | reference | none |
| `contributing/index.md`, `setup.md`, `docs.md` | how-to | everyday |
| `contributing/releasing.md` | runbook | none |

Notes: the Python `troubleshooting.md` is typed `how-to`, not `troubleshooting`. Sidebar groups are Home, Start, Guides, Concepts, Reference, Contributing, then Changelog (`astro.config.mjs:45-85`). Declarations are `<!-- doc_type: x -->` comments, so the generated pages keep them (carriers for MDX would be `{/* */}`).

### A2. The main-site side

The mount is claimed in three places, in two repos.

`../website` (the theme and the root site owner):

- `packages/theme/src/nav.json:62` holds the claim `{ "path": "/integrations/python/", "repo": "ocx-sh/ocx-sdk-python", "search": true }`. Rust needs `{ "path": "/integrations/rust/", "repo": "ocx-sh/ocx-sdk-rust", "search": true }`. The Astro build stops if `base` is not a claim (`skills/ocx-theme-setup/SKILL.md:25-26`). The claim reaches consumers only through a theme release (SKILL.md:37-39).
- `packages/theme/src/nav.json:125-133` holds the hub entry `python` (hub `integrations`, category `sdks`, `href` `/integrations/python/`). `java` at 134-141 is `planned: true`. There is no Rust entry. Rust needs `{ id: rust, hub: integrations, category: sdks, label: Rust, meta: ocx-sdk, desc: ..., href: /integrations/rust/ }`. The description is capped at 60 characters (fixture `C-006--desc-over-60`). Fixtures in `packages/theme/test/fixtures/nav-invalid/` list the validation rules (path grammar, no version or reserved slugs, no nesting under another claim).
- Test and snapshot sites that name Python and need a Rust twin: `packages/theme/test/registry.test.ts:257,269`, `site/src/landing.test.ts:85`, `infra/bunny/__snapshots__/{plan-dev,plan-prod}.json`, `match-golden.txt`. The snapshots are generated, so `unverified` which command regenerates them.
- `scripts/previews/sites.mjs:36-42` lists preview sites (optional, one entry per repo). `site/src/fragments/landing-tab-python.mdx` is a landing tab for Python (optional for Rust).
- Infra, owner-gated: a Bunny storage zone `sh-ocx-ocx-sdk-rust` (name rule from `HANDOVER.md:175` and `ocx-theme-deploy/SKILL.md:33`: `ocx-sh/rules_ocx` becomes `sh-ocx-rules-ocx`), one `OriginStorage` edge rule (budget is 40 of 50 per pull zone), and the secret `BUNNY_STORAGE_KEY` in the `ocx.sh` environment of the Rust repo. `task bunny:onboard` sets the secret (HANDOVER.md:182). Whether `infra/bunny` derives the rule from the claim alone is stated in HANDOVER.md:171-173, but the zone creation step is `unverified`.

`../ocx/website` (the CLI docs, at `/docs/`):

- `src/content/docs/integration/python.mdx`: 131 lines. Frontmatter `title`, `description`. Declarations `{/* doc_type: how-to */}` and `{/* doc_tier: integration */}`. One import (`ShellSession` from `@ocx-sh/theme/components/ShellSession.astro`). Sections: intro (2 paragraphs), `## Drive OCX from Python {#python-sdk}` (what the SDK is, the three calls, a bullet list of 4 links into `/integrations/python/guide/...`, a pointer to the unattended-ci and scripts-and-json pages), then `## Run a locked Python application as an OCX package {#python-app}` with 2 subsections (the second half is about `ocx-mirror`, Python-specific). Reference-style link definitions at the foot, grouped by comment: external, commands, guides, pages. Cross-site links are root-relative (`/integrations/python/guide/quickstart/`), in-site links are relative file paths (`./unattended-ci.mdx`, `../reference/command-line/commands.md#exec`).
- `src/content/docs/integration/index.md:24` lists "Use OCX with Python" under "Connect other tools". Line 33 is the "Other integrations" sentence naming `[ocx-sdk (Python)][p-integrations-python]`. Link definitions at lines 44 (`[p-python]`) and 48 (`[p-integrations-python]`).
- `astro.config.mjs:149` holds the sidebar entry `page('Use OCX with Python', '/integration/python/')`, inside the group at lines 140-150 (Docker, Bazel, editors, scripts-and-json, Python, publisher-ci).
- No redirect, proxy or rewrite config mentions the Python site in `../ocx/website` (`redirects.d/*.json` only carries old docs URLs). The mount lives wholly in `../website`.

What a Rust page and sidebar entry need in `../ocx/website`:

1. `src/content/docs/integration/rust.mdx`, same frontmatter keys, `{/* doc_type: how-to */}` and `{/* doc_tier: integration */}` declarations. Shape: one intro paragraph, one `## Drive OCX from Rust {#rust-sdk}` section (what the `ocx-sdk` crate is, `cargo add ocx-sdk`, the three calls, 3-4 links into `/integrations/rust/...`, pointers to `./unattended-ci.mdx` and `./scripts-and-json.mdx`), and the reference link blocks. Target 40 to 60 lines, because the Rust page has no half about publishing an application. The Python page's length is mostly the `pylock` half.
2. Sidebar: `page('Use OCX with Rust', '/integration/rust/')` after the Python entry at `astro.config.mjs:149`.
3. `integration/index.md`: one bullet under "Connect other tools" (after line 24), extend line 33 with `[ocx-sdk (Rust)][p-integrations-rust]`, add `[p-rust]: ./rust.mdx` and `[p-integrations-rust]: /integrations/rust/` definitions.
4. The decision file already lists this page as a `../ocx` work item (`## Decisions`, "a `website/src/content/docs/integration/rust.mdx` page").
5. Link check: the cross-site targets resolve only once the Rust site is deployed. How `../ocx` checks root-relative cross-site links is `unverified`; Python's page uses the same pattern, so whatever passes there passes here.

### A3. Rules a page must pass

The rule is `../ocx-sdk-rust/.claude/rules/docs-quality.md`, the depth is in `.claude/skills/docs-quality-reference/` and the scripts in `checks/`. All scripts are Python 3.11, stdlib only, exit 0 clean, 1 findings, 2 usage error. Source of the order and commands: `docs-quality.md:105-125` and `checks.md:50-60`. `--self-test` exists on each. Run from the repo root as `python3 .claude/skills/docs-quality-reference/checks/<script>` (the rule writes `checks/<script>` relative to the skill).

| Script | Rows | Command |
|---|---|---|
| `doc_declaration.py` | DOC-TYPE-01, 02, 28, 29, 30, DOC-DISC-13 | `python3 checks/doc_declaration.py --root .` (`--seed` to propose a retrofit, `--built DIST` for the built meta) |
| `prose.py` | DOC-PLAIN-01, 02, 03, 05, 08, 10-13 | `python3 checks/prose.py --root .` |
| `page_type.py` | DOC-TYPE-03, 04, 07, 08, 09, 22, 32, 33, 37, 41, DOC-DISC-16, 17 | `python3 checks/page_type.py --root .` |
| `landing_check.py` | DOC-TYPE-10 to 15 | `python3 checks/landing_check.py --root .` |
| `doc_examples.py` | DOC-EX-01, 02, 05, 06, 07, 20, 21 | `python3 checks/doc_examples.py --root . --changed-only`; also `--tests DIR`, `--harness DIR`, `--bindings` |
| `nav_depth.py` | DOC-NAV-01 to 06 | `python3 checks/nav_depth.py --root .` (prints "not applicable" for an Astro tree, `unverified` that it reads Starlight config) |
| `links_raw.py` | DOC-OBS-02, DOC-NAV-07 | `python3 checks/links_raw.py --root docs docs` |
| `strip_prose.py` | DOC-PLAIN-04 | helper imported by the others |
| markdownlint | style | `npx markdownlint-cli2 --config checks/markdownlint.jsonc 'docs/**/*.md'` |

Rollout: error on changed files from the first commit, warn whole tree until backfill (docs-quality.md:127-131). Dead internal links must fail the build in built output (row 18, DOC-OBS-01): `ocx-site check` plus `links_raw.py` cover it, an explicit built-link crawl is `unverified`.

Per-type requirements for a small SDK site (page-types.md rows; those read, cut to the limits):

- Every page: a declaration comment in the first 12 lines, never as front matter, `{/* */}` in MDX (DOC-TYPE-01, 28, 29, 30). A `.md` page uses `<!-- -->`. One H1, no skipped heading levels (DOC-PLAIN-13). Sentences at most 25 words (DOC-PLAIN-02). No placeholder text, no uncited adoption claim (DOC-TYPE-14, 15). The punctuation ban (DOC-PLAIN-01) means no em dashes and a limit on semicolons.
- landing: tier required. Lead-in at most one sentence (DOC-TYPE-10). A runnable command or a link menu before word 150 (DOC-TYPE-11). At most 2 button calls to action (DOC-TYPE-12). Task-phrased link labels or one sentence naming the reader (DOC-TYPE-13).
- tutorial: tier first-steps. No branches: no tabs, no "or, with", "alternatively" (DOC-DISC-17). Under about 100 prose words before the first command (DOC-DISC-16). For a `library` product shape, more than 4 fences is flagged (DOC-DISC-15; measured ceiling 2). Each step shows a visible result (DOC-DISC-18, heuristic). Declare a tutorial only when two or more concepts interact (DOC-DISC-19, CONSIDER). So the Rust quick-start may be a how-to if it only installs and calls one command. The Python site declares its quickstart a tutorial.
- how-to: tier required. Goal stated in prose before the first `##` (DOC-TYPE-22). At most one 150-word concept paragraph before its own content (DOC-TYPE-07). Close with a `See also`, `Next steps`, `What's next` or `Related` heading (DOC-TYPE-25). No opinions or recommendations (DOC-TYPE-05, explanation only).
- reference: description-only prose, no first person (DOC-TYPE-04). For a pointer page to docs.rs, a short page is enough; per-entry syntax block plus parameter table (DOC-TYPE-17) applies to entries it lists. A generated reference needs framing prose (DOC-TYPE-20) and an item set derived from code (DOC-TYPE-18).
- explanation: opens with one sentence saying what it explains and why (DOC-TYPE-26, warn). No numbered action sequences (DOC-TYPE-27, heuristic).
- troubleshooting: each entry heading starts `Error:` or `Warning:`, cause paragraph starts "This issue occurs when" (DOC-TYPE-08). Entries last on the page, split to their own page at 5 or more (DOC-TYPE-09).
- changelog: Keep a Changelog headings (DOC-TYPE-37), credit keepachangelog.com if the template sentence is used (DOC-TYPE-41), migration path on every breaking entry (DOC-TYPE-39).

Binding a tested Rust example to a doc fence:

- DOC-EX-01 (`examples.md:30`): every runnable fence has one automated test in the same required gate. The fence is runnable when its info string carries a tier suffix in `RUNNABLE_TIERS = ("run", "runnable", "tested")`, so the fence is ` ```rust-run `. The checker requires a binding key `<comment> doc: <slug>` in the first 3 lines of the fence body, or on the line directly above it (`checks/doc_examples.py:56,158-178`, the regex accepts `#`, `//`, `<!--`, `/*`).
- DOC-EX-02 (`examples.md:31`): bind through a declared key in the test header, never a mirrored path. The test file carries `// doc: <slug>` within its first 10 lines (`doc_examples.py:196-201`). `--tests DIR` diffs cited keys against declared keys in both directions, and both diffs must be empty.
- DOC-EX-20 (`examples.md:62`): the tier suffix is one hyphen-joined token, `rust-run` and never `rust run`. A space makes SuperFences-style generators swallow the next fence.
- DOC-EX-06: a snippet that must not run sits between `<!-- doc-norun: reason -->` and `<!-- /doc-norun -->`, with a stated reason (config names `NORUN_OPEN`, `NORUN_CLOSE`, `doc_examples.py:39-40`). A fence tier `norun`, `no-run`, `ignore` or `skip` is also a known tier word (`TIER_WORDS`).
- Mechanism gap for Rust: `RUNNERS` (`doc_examples.py:42-50`) has no `.rs` row, and `--tests` and `--harness` both filter test files by that table. `examples.md:126` names `cargo test --doc` as the Rust runner, but that tests doc comments and not markdown pages (DOC-EX-03 prefers the language's own runner). A workable shape, `unverified` until tried: one test file per page example under a tests directory (`tests/docs/<slug>.rs`, header `// doc: <slug>`), compiled as part of `cargo test`, plus a project edit adding a `.rs` row to `RUNNERS` so the key diff sees them. The `--harness` mode runs a file as `RUNNERS[suffix] + [path]`, which does not fit `cargo`. Only the key-diff mode would be used, and the cargo test is the real runner.
- Site-side: Shiki needs `langAlias` for `rust-run`, `rust-no-run` and similar (`astro.config.mjs:22` is the Python precedent).
- DOC-EX-30 (SHOULD): set `#![doc(html_playground_url = "https://play.rust-lang.org/")]` on the published crate when doc comments carry runnable examples.
- Examples that need a real `ocx` binary follow the Python split: a gated tier, as `python-contract` skips unless `OCX_SDK_CONTRACT=1`. A Rust twin would be an ignored or env-gated test. Name and gate are `unverified`; the decision file pins the binary through `ocx.toml` `[group.test.tools]`.

### A4. Proposed page inventory (9 pages)

The `docs-plan` skill must produce the final inventory before pages are written (Decisions line 89). This is the input to it. Path is under `docs/`, like the Python tree. Tiers apply only to landing, tutorial, how-to.

| # | Path | Title | doc_type | doc_tier | Purpose |
|---|---|---|---|---|---|
| 1 | `index.md` | ocx-sdk for Rust | landing | first-steps | What the crate is, install command, links to the quick-start and the how-tos |
| 2 | `guide/quickstart.md` | Run your first pinned tool | tutorial | first-steps | `cargo add ocx-sdk`, adopt a binary, run one command, see its output (one linear path, no branches) |
| 3 | `guide/bootstrap.md` | Provide an ocx binary | how-to | everyday | Adopt an existing binary, or download and verify one with the `bootstrap` feature; pin, mirror, CA bundle, sha256 |
| 4 | `guide/session-config.md` | Configure a session | how-to | everyday | Offline, frozen, managed config, patches, registry mirrors, auth: pass-through settings |
| 5 | `guide/errors-and-retry.md` | Handle errors and retry | how-to | everyday | Branch on exit code and detail slug, retry only `retryable`, never a mutating command |
| 6 | `guide/reproducible-ci.md` | Reproduce a toolchain in CI | how-to | integration | Pin `ocx` by canary or release tag, pull the lock, fail on drift |
| 7 | `reference/api.md` | API reference | reference | none | Pointer to docs.rs, the feature flags table, the environment variables the crate reads (`OCX_BINARY_PIN`, `OCX_INSTALL_*`) |
| 8 | `concepts/layers.md` | How the crate is layered | explanation | none | Generated wire and process layer versus the hand-written provision and idiom layers; version refusal; why a wrapper |
| 9 | `guide/troubleshooting.md` | Troubleshooting | troubleshooting | none | `Error:` entries: binary not found, version refused, checksum mismatch, offline failure |

Not in the list on purpose: a changelog page (CHANGELOG.md is the source, optional as `changelog` type), a contributing group (the Python site has four, the Rust site can link to GitHub), an async guide (no async in the crate yet per the Assumptions section). Adding a changelog page brings the count to 10.

Sidebar groups, mirroring Python: Home; Start (quickstart, bootstrap); Guides (session-config, errors-and-retry, reproducible-ci, troubleshooting); Concepts (layers); Reference (api).

Docs sources live in `docs/` and the site in `site/` (`site = { dir = "site", dist = "site/dist", deploy = true, path = "/integrations/rust" }` per Decisions line 88). The `starlight-pydocs` plugin and the `gen-content` split script are dropped. A `gen-content` copy step stays useful so one source tree feeds both the checks and the site; whether to keep `docs/` outside `site/src/content` is a choice, `unverified` which is less friction.

## Part B: lore bundle

### B5. How a bundle is authored in `../grimoire-lore`

Closest existing model: `docs-essentials` (one rule, one reference skill the rule requires, plus three skills) and `rust-essentials` (three rules, one skill) in `../grimoire-lore/bundles/`. The reference skill is pulled in through the rule, so the bundle lists only the rule. Neither lists `*-reference` skills.

Layout of the pair for one rule (taken from `docs-quality` and `rust-cargo`):

```
../grimoire-lore/rules/<name>.md                       # the index rule, one file
../grimoire-lore/skills/<name>-reference/SKILL.md      # support skill, required by the rule
../grimoire-lore/skills/<name>-reference/<depth>.md    # depth files, one level deep
../grimoire-lore/skills/<name>-reference/checks/       # runnable check scripts (optional)
../grimoire-lore/bundles/<bundle>.toml                 # member set
../grimoire-lore/docs/<name>.md                        # readme, one per published entry
../grimoire-lore/docs/<bundle>.md                      # readme of the bundle
../grimoire-lore/assets/lore-<x>.svg                   # logo
../grimoire-lore/publish.toml                          # entry with version and readme/logo
../grimoire-lore/taskfile.yml                          # one `artifacts` line per rule set
```

Evidence: `../grimoire-lore/README.md` Layout table; `publish.toml:237-259` (docs-quality entry, bundle entry); `skills/rust-cargo-reference/{SKILL.md,gates.md,crates-of-record.md}`.

Manifest files and fields:

- Bundle file `bundles/<name>.toml`. Top-level keys only: `summary`, `keywords` (one comma-separated string, an array is rejected), `description`, `license`, `repository` (https), `deprecated`, `replaced-by`. Parser is strict (`deny_unknown_fields`). Member tables `[rules]`, `[skills]`, `[agents]` map a binding name to a reference. Members are same-directory relative (`"./docs-quality"`) and carry no tag, no digest, no `latest`. A bundle is not pinned (`--pin` not passed). No nested `[bundles]` table. Sources: `bundles/docs-essentials.toml`, `bundles/rust-essentials.toml` (comment block), `.claude/skills/grim-authoring/references/bundle-spec.md:14-70`.
- Rule file frontmatter (top-level, unlike skills): `paths` (list, absent means always active), `summary`, `keywords` (string), `license`, `repository`, `deprecated`, `replaced-by`, and `metadata` for vendor keys only. A rule requires its reference skill through `metadata: { grim.requires.skills.<skill>: "./<skill>:0" }`. Sources: `.claude/skills/grim-authoring/references/rule-spec.md:19-50`; `rules/docs-quality.md:1-18`; `rules/rust-cargo.md:1-17`.
- Skill file frontmatter: `name`, `description` (at most 1024 characters, begins with when to load it, not a workflow verb), `license`, and a `metadata` map holding `summary`, `keywords`, and `claude.user-invocable: "false"` for a reference skill. Source: `skills/rust-cargo-reference/SKILL.md:1-10`; limits at `check-artifacts.py:29-33`.
- `publish.toml` entry: `[rules.<name>]`, `[skills.<name>-reference]`, `[bundles.<bundle>]`, each with its own `version` and `description = { readme = "docs/<name>.md", logo = "assets/<x>.svg" }`. No catalog-wide version. Bump a version to release; `grim publish` skips versions already in the registry. A bundle's version bumps only when its member set changes. Source: `publish.toml` header comments, lines 237-259. New entries must carry a `version` or the manifest fails.

Naming and IDs:

- Name rules: `^[a-z0-9]+([.-][a-z0-9]+)*$` (`check-artifacts.py:33`). Rule name equals file stem, skill name equals directory and the `name:` field (name parity is checked). Support skill is `<rule>-reference`. Bundles are `<topic>-essentials` (for example `rust-essentials`, `docs-essentials`).
- Rule IDs match `[A-Z][A-Z0-9]*(?:-[A-Z][A-Z0-9]*)*-\d+` (`check-artifacts.py:44-45`). Prefix is a topic and area, for example `DOC-TYPE-01`, `DOC-EX-02`, `SH-EMIT-n`, `LINT-01`, `TOOL-04`, `RTE-01`. ID counts per prefix reach 30 to 50. The check flags an ID cited in prose that no rule table defines (`check-artifacts.py:681-690`).
- Required rule sections, taken from `rules/docs-quality.md`, `rules/rust-cargo.md`, `rules/code-docs.md` (a house pattern, whether `check-artifacts.py` enforces each is `unverified`): an intro paragraph and a Contents line, `Non-negotiables` (a `| # | Rule | ID |` table), `The gate` (commands), `Where the depth is` (a file-to-task table pointing into the reference skill), `Severity` (MUST/SHOULD/CONSIDER, "unverified: reading heuristic" marker), `Siblings`. Depth rows live in the reference skill as `| ID | Rule | Rationale | Verification | Severity |`, and the verification cell is a command or `see block ID` (blocks in `gates.md`).
- Length: rule body at most 200 lines, skill body at most 500, a table of contents required over 100 lines, description at most 1024 characters (`check-artifacts.py:29-31,606-610`). `rules/docs-quality.md` is 215 lines in total, which is within the cap because the cap counts the body below the frontmatter, `unverified` for the exact count.
- Existing rules all carry `paths:` (grep for rules without it returned none). Always-on is supported: `paths` is optional and "absent = always active" (`rule-spec.md:23`), and Claude Code renders it verbatim. Other clients differ: Cursor emits `alwaysApply: true`, Codex, Gemini and others decline path-scoped rules (`rule-spec.md:82-86`). `ocx-sdk-python` installs for `claude, codex, opencode`, so Codex support of an unscoped rule is `unverified`. The always-on cost argument is in `.claude/skills/ai-config-authoring/references/choosing-types.md:26,61`.

Checks a new bundle must pass:

- `ocx exec task -- task verify` runs `ci` (lint, format:check, test, selftest, artifacts) then `build` (`grim publish --dry-run`). Source: `taskfile.yml:423-436,405-409`.
- Each rule set needs a line in the `artifacts` task, `python3 .claude/skills/research-lang/scripts/check-artifacts.py [--forbid STR ...] rules/<name>.md skills/<name>-reference`. The pattern for a non-glob rule is the docs-quality line (no `--root`, glob liveness skipped; `taskfile.yml:120`). With no `paths:` there is no glob to check, so the rootless form fits. `--forbid '/home/mherwig'` and `--forbid '.agents/research'` are used by recent entries.
- If the reference skill ships scripts: a `--self-test` loop like `for s in skills/docs-quality-reference/checks/*.py` (`taskfile.yml`, near line 140). Rule prose can be run through `prose.py` as for docs-quality.
- `tests/test_scripts.py` is the unit suite (`task test`). `ruff` lints and formats the Python (`task lint`, `format:check`).
- Contents of `check-artifacts.py`: name parity, context budgets, link resolution, table-of-contents presence, description hygiene (workflow verbs banned at the start), rule-table completeness, dead cited IDs (`check-artifacts.py:1-12`).

Publish path:

- `.github/workflows/publish.yml`: trigger push to `main` and `workflow_dispatch`; installs `grim` from the latest release; logs in to ghcr.io with `GITHUB_TOKEN`; runs `grim publish --announce`. Announce opens a PR into this repo's own `index/<host>/<ns>/<pkg>/metadata.json`. Destination is `ghcr.io/ocx-sh/lore/<name>` flat (`repository_prefix = "ocx-sh/lore"`, `publish.toml:15-22`), so the rule is `ghcr.io/ocx-sh/lore/sdk-family`, the skill `.../sdk-family-reference`, the bundle `.../sdk-family-essentials`. Names must be unique across kinds because the path does not carry the kind.
- `validate.yml` is the PR gate (steps not read; `unverified` that it equals `task ci`). `pages.yml` renders the index site at `lore.ocx.sh`. `.github/workflows/python.yml` runs the Python checks.
- Docs per entry: `docs/<name>.md` readme and `assets/lore-<x>.svg` logo are referenced from `publish.toml`. Whether the build fails when the readme is missing is `unverified`.

### B6. Consuming a bundle

- Entry in the consumer's `grimoire.toml` under `[bundles]`: `sdk-family-essentials = "ghcr.io/ocx-sh/lore/sdk-family-essentials:latest"`, the form used by every consumer (`../ocx-sdk-python/grimoire.toml:6-10`). Members are never pinned in the bundle; the consumer's `grimoire.lock` freezes digests. `ocx-sdk-rust/grimoire.toml` currently has the lore bundles minus `bazel-essentials`. Add the new one beside them, and later via copier (`../conventions/src/grimoire.toml.jinja` loops `{{ lang }}-essentials`; a family bundle has no copier answer, so it is a hand edit in each repo or a template change in conventions).
- Local path install for testing before publish: yes, for rules and skills. A `[rules]` or `[skills]` value that starts with `./`, `../` or is absolute is a local path source (`../ocx-sdk-python/grimoire.toml:12-24` uses `./agent-config/...`; `.claude/skills/grim-usage/SKILL.md:110-115`). `grim update` refreshes path sources (`consume.md:221`). So the test entries are `[rules] sdk-family = "../grimoire-lore/rules/sdk-family.md"` and `[skills] sdk-family-reference = "../grimoire-lore/skills/sdk-family-reference"`. The rule's `grim.requires.skills.sdk-family-reference: "./sdk-family-reference:0"` is a registry-style relative id and may not resolve for a local-path rule, `unverified`. If it does not, declare both members directly as above.
- A local bundle file (`[bundles] x = "./bundles/x.toml"`) is allowed, but `grim lock` rejects relative members in it, so it cannot test the bundle before the members are published (`consume.md:401-406`).
- `grim publish --dry-run` in `../grimoire-lore` builds every artifact without a push (`taskfile.yml:405-409`), the nearest check of the bundle itself.
- grim version on this machine: 0.17.2 (`grim --version`).

### B7. Proposed `sdk-family` bundle

File list (all under `../grimoire-lore/`):

| File | Purpose |
|---|---|
| `rules/sdk-family.md` | The always-on index rule. No `paths:`. Frontmatter `summary`, `keywords`, `license: Apache-2.0`, `repository`, `metadata: { grim.requires.skills.sdk-family-reference: "./sdk-family-reference:0" }` |
| `skills/sdk-family-reference/SKILL.md` | Routing table to the depth files, `claude.user-invocable: "false"` |
| `skills/sdk-family-reference/contract.md` | Rationale and the verification block for each clause (`see block ID` target) |
| `skills/sdk-family-reference/languages.md` | Per-language notes: Rust (now), Python (rework, exemptions), Java (later) |
| `skills/sdk-family-reference/gates.md` | Copy-ready check commands per clause, the regenerate-and-diff, corpus, dependency and API-diff gates |
| `skills/sdk-family-reference/checks/` | Optional scripts, for example the dependency gate; start without, add when a clause needs it |
| `bundles/sdk-family-essentials.toml` | `[rules] sdk-family = "./sdk-family"`; no tags. The reference skill rides in through the rule, as in `rust-essentials` |
| `docs/sdk-family.md`, `docs/sdk-family-reference.md`, `docs/sdk-family-essentials.md` | Per-entry readmes |
| `assets/lore-sdk.svg` | Logo |
| `publish.toml` | Three entries at `version = "0.1.0"`; `taskfile.yml` gets one `artifacts` line |

Names: bundle `sdk-family-essentials` follows the `*-essentials` convention. The decision file calls it "the family bundle" with one rule and one reference skill (Decisions, "settled · human"); whether the bundle name is `sdk-family` or `sdk-family-essentials` is the owner's, since a bare `sdk-family` is the better rule name and cannot also be the bundle name (names must be unique across kinds). Recommendation: rule `sdk-family`, skill `sdk-family-reference`, bundle `sdk-family-essentials`.

Rule ID prefix: `SDK-<AREA>-NN` (matches `SH-EMIT-`, `DOC-TYPE-` style). Areas: `WRAP`, `GEN`, `DEC`, `SPAWN`, `VER`, `SURF`, `PROV`, `ERR`, `RETRY`, `IDIOM`, `API`. The always-on table holds one row each, so the numbers start at 01 and grow in the skill.

Split between rule (always loaded, short, checkable) and skill (depth, language notes, commands). The rule carries a table of 11 one-line rows with ID, the imperative, and the check name. All eleven clauses are checkable or named "none yet", so none needs to stay out of the rule; what moves to the skill is the rationale, per-language variance and the exact command. Target rule body about 60 lines, far under the 200 cap, because an unscoped rule costs context on every turn (`choosing-types.md:26`).

| # | Clause | ID | Rule (always-on) | Skill (depth) | Runnable check to name |
|---|---|---|---|---|---|
| 1 | Wrapper only | SDK-WRAP-01 | One line: drive the `ocx` binary, no OCX logic | Examples of logic that must not be reimplemented; the two Python carve-outs (`[env]` merge, registry slug) | review, no command. Mark `unverified: reading heuristic` |
| 2 | Generated wire and process layer | SDK-GEN-01 | Never hand-edit generated code; Python exempt until a backend exists | How to regenerate, digest pin and trust policy (`../ocx/packaging/sdkgen/trust-policy.toml`) | Regenerate then `git diff --exit-code <generated dir>` (Rust: the module path is not yet decided, `unverified`) |
| 3 | Decode by the corpus | SDK-DEC-01 | Unknown enum values kept, unknown properties ignored, ints exact to 2^53-1, schema mismatch refused | The decode cases and how each language consumes them | Run `../ocx/crates/ocx_schema/contract/conformance/` cases in CI (Rust: `cargo test --test conformance`, test name `unverified`) |
| 4 | Spawn by the table | SDK-SPAWN-01 | No shell, environment per cases, secrets on stdin, bounded output, cancellation | The spawn cases and what each asserts | Cases in `../ocx/crates/ocx_schema/contract/conformance/spawn/cases.json` (path from the decision file, not checked here, `unverified`) |
| 5 | Refuse on version skew | SDK-VER-01 | Refuse before spawn on contract mismatch or binary below minimum | Rust today, Python floor-only gap | A handshake test, Rust-only; language-neutral cases are planned in `../ocx` (Decisions line 85) |
| 6 | Two surfaces | SDK-SURF-01 | Provision and session config are separate APIs; session names pass through unparsed | The knob lists on each side | The generated environment manifest compared with the session settings |
| 7 | Provision rules | SDK-PROV-01 | Adopt first, download only on an explicit call, sha256, https, `OCX_INSTALL_*`, never edit PATH or run `ocx self setup` | The `www-setup` parity matrix (`research_bootstrap_surface.md`) | A parity file against the `../www-setup` knob list; a `grep` for `self setup` and PATH or profile writes is a cheap addition, `unverified` |
| 8 | Errors by code and slug | SDK-ERR-01 | Branch on exit code and detail slug, never on the message; tolerate unknowns | Error table handling | Corpus error cases (the `captured_error_*` dirs) |
| 9 | Retry | SDK-RETRY-01 | Retry only `retryable` (exit 75); no mutating command; no exec or spawn child | Shared default schedule | none yet. Cases are planned in `../ocx` (Decisions line 85), name the check `none yet` until they exist |
| 10 | Thin idiom layer | SDK-IDIOM-01 | Hand-written code is cross-cutting only and uses the generated public API; no third-party runtime dependency in the default build | Documented exceptions (serde, serde_json; `bootstrap` feature crates) | Dependency gate on the default-features build. Rust: `cargo tree -e normal --no-default-features` diffed against an allowlist, or `cargo deny check bans`, `unverified` which; Python: dependency list in `pyproject.toml` is empty |
| 11 | Stable API | SDK-API-01 | Additive contract change is a non-breaking release, a ledgered break is major; small public surface | Non-exhaustive types, defaults and setters; deprecation window | Rust: `cargo semver-checks` against the last release. Python and Java: tool `unverified` (not chosen) |

Notes that shape the rule text:

- Eleven clauses are in the decision file, although its heading says "ten clauses". The research brief for this task says eleven. Clause 11 was added after the heading.
- Several checks point into `../ocx` paths. A rule installed in other repos cannot rely on a sibling path, so each row should name the check by its job (the conformance run, the spawn cases) and give the path in the skill only.
- Rows that say "none yet" or "review" must carry the `unverified: reading heuristic` wording that `rules/docs-quality.md` uses, so they stay honest and do not count as gated.
- The `ID` cell must match the ID regex and every cited ID must be defined in a table in the same rule set, or `check-artifacts.py` flags a dead pointer.
- The bundle is installed by every SDK repo, so its checks have to run for Python, Rust and Java alike. Where a gate is language-specific (clause 2 exempt for Python, clause 11 tool per language), the rule says the language and the skill names the command.

## Not verified

- `ocx-theme` bundle source and whether `theme_bundle` affects anything beyond grim skills.
- Regeneration command for `../website/infra/bunny/__snapshots__/` and whether claim-derived edge rules are created by a task or by hand.
- Bunny zone creation for a new repo (who runs it, under what grant).
- Whether `check-artifacts.py` fails on an unscoped rule, a rule without a `Siblings` section, or a missing `docs/<name>.md`.
- Whether Codex renders an unscoped rule at all (the matrix says Codex declines path-scoped rules; unscoped behaviour was not read).
- Whether a `grim.requires` pointer to `./sdk-family-reference:0` resolves when the rule is a local path source.
- Whether `nav_depth.py` reads Starlight config (prints "not applicable" without a recognised generator).
- Whether `validate.yml` in `../grimoire-lore` equals `task ci`.
- Rust test layout for page-bound examples (`tests/docs/*.rs`) and the `RUNNERS` extension; the plan is untried.
