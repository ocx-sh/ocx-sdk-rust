# Goal: "OCX SDK family — layers, bootstrap contract and AI rules"

Source: .agents/discussions/sdk-family-contract.md · Written: 2026-12-15 by /hex-loop
PR: https://github.com/ocx-sh/ocx-sdk-rust/pull/1

## Definition of done

- [x] "The project uses the same stack as the sibling `ocx` project." — evidence: the commit, PR comment or
  artifact that satisfies it.
- [x] "A set of AI rules states how the SDKs are maintained and which values and constraints each SDK holds." — evidence: the commit, PR comment or
  artifact that satisfies it.
- [x] "Every SDK has a native serialization and deserialization layer." — evidence: the commit, PR comment or
  artifact that satisfies it.
- [x] "Every SDK has a bootstrap entry point that supports what the `www-setup` project supports (a mirror, a different dist UR…" — evidence: the commit, PR comment or
  artifact that satisfies it.
- [x] "Language-specific features and higher-level abstractions build on the native layer. Examples: Python's retry strategy th…" — evidence: the commit, PR comment or
  artifact that satisfies it.
- [x] "The Python SDK's existing values are an input, and its bootstrap surface is checked for completeness." — evidence: the commit, PR comment or
  artifact that satisfies it.
- [x] "The design is future-proof: more SDKs and an evolving contract." — evidence: the commit, PR comment or
  artifact that satisfies it.
- [x] "The SDK's API is stable. The owner notes the `ocx` interface was just frozen, and leaves the design details to the agent…" — evidence: the commit, PR comment or
  artifact that satisfies it.
- [x] "The solution is stable and mature and does not break often; a cheap, fast solution is not wanted (said on 2026-12-15)." — evidence: the commit, PR comment or
  artifact that satisfies it.
- [ ] "The project ships documentation built on the website template, integrated into the existing OCX site." — evidence: the commit, PR comment or
  artifact that satisfies it.
- [x] "The project follows the `../conventions` repository." — evidence: the commit, PR comment or
  artifact that satisfies it.
- [x] "An `ocx.toml` loads the `ocx` 0.7.0 canary. The tests use that binary, and the same file later carries several `ocx` ver…" — evidence: the commit, PR comment or
  artifact that satisfies it.
- [x] "The generator is obtained by its OCI address, `ghcr.io/ocx-sh/ocx/sdkgen` (said on 2026-12-15)." — evidence: the commit, PR comment or
  artifact that satisfies it.
- [x] "The lore bundles the owner installed in this repository (`rust-essentials`, `code-docs-essentials`, `ci-essentials`, `do…" — evidence: the commit, PR comment or
  artifact that satisfies it.
- [ ] PR merge-ready (DONE block only) — evidence: the PR URL, and the
  PR is not a draft.
- [ ] CI green per job (DONE block only) — evidence: every check run on
  the PR head SHA with its conclusion; every skipped job states its
  skip reason (its `if:` or path filter).
  A skip with no reason is not green.
- [ ] Deep verify passed (DONE block only) — evidence: the full documented verification result.

## Autonomy

- Prompting: never — no question waits for a human; a doubt runs
  § Issue resolution.
- Granted acts (authority: the pasted prompt): force-push with lease to "hex/sdk-family-contract"; create or update that branch's one PR; flip it draft → ready; dispatch documented release-grade workflows. Also granted: "allow to merge the release of sdkgen to ocx main and merge the index claim".
- Forbidden or narrowed acts: opening issues; changes to CI configuration that exists. The run stops and asks at: running the hex spine; git add and git commit; starting Workflow(hex-drive).

## Issue resolution

Every doubt — an ambiguous requirement, a design question, a failure
with an unclear cause — runs this protocol:

1. Delegate the research to a sub-orchestrator.
2. Record question → research → decision in this file or in the PR.
3. Defer only in hard cases — the research ends with no decision, or the
   decision needs an act outside the grants. Defer to an issue when I9
   grants opening issues, else to a § Would-be issues entry; the issue
   link or the entry is the recorded decision.
4. Every doubt not deferred ends in an action.
5. A pre-existing failure that blocks done is in scope and runs this
   protocol.
6. Findings outside this goal's scope become follow-up issues when I9
   grants opening issues, else § Would-be issues entries.
7. Secrets and credential-bearing logs are never written to any committed
   file, commit message, PR text, PR comment or review comment, or issue.
   Security findings are never filed as issues or would-be issues:
   this file records them by reference only — location and class, no
   secret value or exploit detail — and only the DONE block reports them
   in full.

Open questions:

- "Does the generated module pass the house lint gate (`pedantic`, LINT-05), given LINT-17 forbids a module-level suppressi…" Recommended in the source: "measure it in the plan's first step and fix findings in the generator — a carve-out in this repository would be re-appli…"
- "Where do the retry defaults (attempts, backoff, cap) and the list of mutating commands live as data?" Recommended in the source: "defaults in the family rule, taken from the Python SDK (3 attempts, 1 s base, factor 2, 30 s cap, full jitter); a per-co…"

Decisions:

- D1 (2026-12-15). Question: can one plan carry pipelines in four
  repositories? Research: `../ocx/.agents/memory/hex.md` declares `ocx` a
  federation lead, and this repository has no `hex.md`; a federated plan
  would write a back-pointer into `ocx`. Decision: the plan covers this
  repository only. Work in other repositories is listed in the plan's
  External acts section and run by the meta-orchestrator in a worktree of
  that repository.
- D2 (2026-12-15). Question: the paste grants "allow to merge the release of
  sdkgen to ocx main and merge the index claim" and names no push or pull
  request in `ocx`. Research: a merge to a protected main needs a branch and
  a pull request. Decision: one branch and one pull request in `ocx` that
  carries the sdkgen release are treated as part of that granted merge, and
  nothing else in `ocx` is pushed. `grimoire-lore` and `conventions` have no
  grant: their work is prepared in this repository and listed as would-be
  issues.

- D3 (2026-12-15). Question: the plan review found three settled design
  items unsound. Research: `.agents/reviews/review_plan_ocx_sdk_rust_architect.md`
  findings 1, 2, 4 and 9, checked against the generator code. Decision, each
  a recorded divergence from the source: (a) required arguments are
  constructor parameters and optional ones are `with_<field>` setters, so a
  newly required argument is a compile error and not a run-time failure;
  (b) the session config is typed at the name level, `Session::var` and
  `Session::secret` over generated name constants, because the contract
  states no value grammar; (c) the `ocx` generator batch grows by name
  constants, generated command classes, a timeout with process-tree kill and
  a minimum-toolchain job. The ADR
  `.agents/adrs/adr_ocx_sdk_rust_architecture.md` holds the full record.

- D4 (2026-12-15). Question: contract C-021 refused any group-writable cache
  root, and `~/.cache` is often mode 775. Research: step BOOT.4 reproduced
  the refusal. Decision: the permission check applies to `<root>/ocx-sdk`,
  which the SDK creates owner-only; the parent root is not checked for group
  write. The ADR's C-021 is amended.

- D5 (2026-12-15). Question: the sdkgen package was to export its conformance
  corpus path as `OCX_SDKGEN_CORPUS`, but `ocx` package metadata may not set an
  `OCX_*` variable. Research: `crates/ocx_package/src/error.rs:86` in `ocx`.
  Decision: the variable is `SDKGEN_CORPUS`; this repository's corpus check
  reads that name.

- D6 (2026-12-15). Question: grim refuses the family rule as a path source,
  because its `grim.requires` pointer to the reference skill is relative.
  Research: step FIN.1 ran `grim add` on the rule alone and with the skill.
  Decision: `lore/` keeps the publishable form. Until the bundle is published,
  this repository installs `agent-config/sdk-family.md`, a copy without the
  pointer, and `task family:check` compares the two.

- D7 (2026-12-15). Question: the secret gate blocks on the committed test TLS key,
  and the security seat rates its exposure low (loopback-constrained CA, CA key
  destroyed). Decision: generate the test certificates at test time with a
  dev-dependency and delete the key and its allowlist, because a permanent gate
  block and a scanner allowlist cost more than one dev-dependency.
- D8 (2026-12-15). Question: review call 1 found defects in the generated layer
  that become breaking changes after a first release (secret redaction lost on
  `Ocx`, an unsealed public trait, an exhaustive public enum, two public paths
  per item, error messages without the command). Decision: fix them in the
  generator on the open `ocx` branch now, then regenerate here.
- D9 (2026-12-15). Question: `OCX_INSTALL_*` and `OCX_BINARY_PIN` let the process
  environment choose the download source. Decision: keep it, since it is the
  required installer parity. The guide names the environment as a trust
  boundary and `Options::with_environment` as the caller's control.
- D10 (2026-12-15). Question: when is a shared cache root safe on Unix?
  Decision: refuse a root owned by a uid that is neither the caller nor 0, and
  a world-writable root without the sticky bit. A group-writable root is
  accepted when the caller owns it and refused when uid 0 owns it. The
  `<root>/ocx-sdk` directory gets an owner and mode check, and its device and
  inode are checked again before the binary runs. `discover` skips a refused
  cache silently; `ensure` reports it.
- D11 (2026-12-15). Question: what does the cache check do on Windows?
  Decision: it refuses a reparse point and checks no ACL. The limit is
  recorded in ADR C-021 and in the bootstrap guide.
- D12 (2026-12-15). Question: how does `force` replace an `ocx.exe` that is
  running on Windows? Decision: in place. Delete the source record, rename the
  old binary aside, rename the new one in, write the source record last.
- D13 (2026-12-15). Question: which minimum `ocx` does the crate state?
  Decision: two numbers. 0.7.0 is the support floor in `Cargo.toml`; 0.6.4 is
  the generated `contract::MINIMUM_OCX` that the `Unsupported` error prints.
- D14 (2026-12-15). Question: `python3` is not the interpreter name on
  Windows. Decision: one `PYTHON` task variable, `python` on Windows.
- D15 (2026-12-15). Question: `cargo publish` rebuilds the package and fails
  without the pinned tools. Decision: `release:publish` passes `--locked
  --no-verify`; `rust:package` and `rust:publish-dry-run` verify in the gate.
- D16 (2026-12-15). Question: what does `rust:semver` compare with before the
  first release? Decision: the newest `vX.Y.Z` tag merged into `HEAD` that is
  not `HEAD`, else the first commit on `origin/main` with a `Cargo.toml`, else
  a loud skip line.
- D17 (2026-12-15). Question: two forcing callers race and one handshake hits
  an entry the other replaced. Decision: a caller whose handshake fails on a
  replaced or vanished entry adopts the entry that is there now or installs
  once more, at most three rounds, and does not force again. After three
  rounds it returns a cache error that carries the last handshake reason and
  says to retry (ADR C-041).
- D18 (2026-12-15). Question: the accessibility scan measured two header
  elements in mid colour fade under load. Decision: the scan waits for finite
  transitions to end and fails a page that never settles. The needs-review
  baseline is 336 after every new item was read.
- D19 (2026-12-15). Question: the owner said "include the setup-ocx pin fix in
  #856". Decision: the `ocx` pull request carries the bootstrap `ocx` 0.6.8
  pin, the `setup-ocx` v1.4.1 pin that fetches the Windows archive 0.6.8
  ships, and the two follow-ups its CI showed.
- D20 (2026-12-15). Question: plan scenario S-011 counted nine pages and the
  site has eighteen after review split the troubleshooting entries. Decision:
  the scenario's wording is amended, since the code is right; ADR C-023 lists
  the two error variants added in review.
- D21 (2026-12-15). Question: 71 gate-detector warnings cannot be dropped
  (61 on grim-rendered agent configuration, 10 that read an iterator `.skip()`
  or a platform `skipUnless` as a skipped test). Decision: deferred for the
  owner's review; the seats found no weakened test behind any of them.
- D22 (2026-12-15). Question: plan step X1 deletes the vendored corpus and reads
  it from the generator package. Decision: the vendored copy stays, so that
  `cargo test` needs no network, and `task sdkgen:corpus-check` compares it
  byte for byte with the recorded package's copy. The record pins the image
  index, so every platform resolves its own generator build.

### Would-be issues

Full paste-ready text of each entry: `.agents/goals/would-be-issues-sdk-family.md`, under the same number.

1. ocx-sh/grimoire-lore: feat(lore): publish the sdk-family bundle
2. ocx-sh/conventions: chore(fleet): track ocx-sdk-rust
3. ocx-sh/conventions: feat(template): install a headless browser before the docs gate
4. ocx-sh/website: feat(theme): claim /integrations/rust/ and fix accessibility defects
5. ocx-sh/ocx: docs(website): add the Rust SDK integration page
6. ocx-sh/index: claim cargo-semver-checks and cargo-shear
7. ocx-sh/ocx: sdkgen follow-ups from ADR R4
8. ocx-sh/ocx-sdk-rust: build(sdkgen): move the generator and test pins to the released ocx 0.7.0
9. ocx-sh/ocx: fix(ci): pin the setup action to an ocx version that reads lock version 4 (done: merged with https://github.com/ocx-sh/ocx/pull/856)
10. ocx-sh/conventions: fix(template): keep the changelog declaration and carry the SDK facts in release notes
11. ocx-sh/conventions: fix(baseline-check): accept an accessibility gate as the equivalent of the Lighthouse budget

## Loop shape

- Entry point: Run the /hex-plan skill on "OCX SDK family — layers, bootstrap contract and AI rules, per .agents/discussions/sdk-family-contract.md".
- Refinement rounds: 2 — counts outer cycles: each review ⇄ execute
  pass is one, and so is every failed repair or retry cycle — a red
  gate's fix pass, an execute or finalize retry, a post-finalize CI fix ⇄
  re-finalize pass. Inner review-fix rounds do not count, and their limit
  is untouched.
  Past 2, the DONE block reports every remaining criterion `not met`
  and the run stops.
- Ticks: /hex-loop commits nothing. The session creates or switches to
  the branch the pasted prompt's I9 names and commits this file first on
  it. A box is ticked only between hex-mode runs, never during one, and
  each tick is committed at once; every tick lands before the final
  /hex-finalize, none after it. The `(DONE block only)` criteria are
  evidenced only in the closing DONE block, never ticked.

## Rules

- Run rules:
  - None.

## Emphasis

The source stresses a stable, mature solution over a cheap, fast one, and
a scope of four repositories with `ocx-sdk-rust` as lead. Its
`## Verification` section lists what the finished work shows.

## Context

- .agents/discussions/sdk-family-contract.md — the settled discussion: `## Decisions` (46 settled positions, the
  eleven-clause family rule among them), `## Assumptions`, `## Non-goals`,
  `## Verification`.
- `.agents/research/` — six recon files the discussion lists under `## Research`.
- `../ocx/.claude/artifacts/plan_ocx_interface_contract.md` — this repository is its work package X4 (contract C-038).
- `../ocx`, `../grimoire-lore`, `../conventions` — the sibling repositories the source's scope names.

Assumptions (not done criteria): None.
