# Review: spec review of the ocx-sdk plan

Written: 2026-12-15 · Reviewer: reviewer (spec, post-stub) · Scope: plan-artifact

Block · SITE.1 · Acceptance runs `task docs:build`, but no SITE step defines it. `taskfiles/docs.taskfile.yml` is outside SITE.1's file set, and CW.4 leaves it a failing stub. SITE.2 and SITE.3 add other tasks, not `docs:build` · Add `docs:build` to SITE.1's files and details, or move the shell acceptance to SITE.2.

Block · Parallelization GEN row / GEN.1 · Key Decisions says IDIOM and BOOT land before GEN regenerates, and GEN.1's acceptance reruns BOOT tests. GEN's `Depends on` lists only GATE and IDIOM, so GEN branches without BOOT · Add BOOT to GEN's `Depends on` and redraw the graph.

Block · GATE.3 vs CI.1 · GATE.3 runs `cargo semver-checks`, which `scripts/install_tool.py` and `taskfiles/tools.taskfile.yml` install. Both files belong to CI, a parallel wave-1 pipeline · Move the semver-checks and shear install into the contract wave (CW.4), or make GATE depend on CI.

Warn · Shippable-after-wave-3 / FIN.2 · `Cargo.toml` keeps the S0 sdkgen record until FIN.2. After GEN.1 regenerates from E1, plain `task sdkgen:check` and `ci:lint` are red through waves 2 and 3. The claim that the crate ships after wave 3 with all gates in git-source mode is false · Let GEN own the record line, or say shippable only after FIN.2.

Warn · FIN.6 / Parallelization · FIN.6 waits for E1 merge, canary publish and E2, all outside this run. As a step of FIN, it keeps FIN from merging and blocks the integration gate · Split FIN.6 into a final pipeline (FIN2) that the plan allows to stay pending, and let FIN.1 to FIN.5 gate the PR.

Warn · Critical path · The stated chain GATE → GEN → DOCS → FIN is wrong. BOOT has 8 serial steps and gates DOCS (and GEN, once fixed). The longest chain is BOOT → GEN → DOCS → FIN · Restate it, and consider splitting BOOT into two pipelines along `src/bootstrap/{http,manifest,archive}` and `{cache,discover}`.

Warn · IDIOM.2 / E1.5 · E1.5 generates `contract::PASSTHROUGH`, but IDIOM owns the hand list in `src/retry.rs` and GEN may not edit it. No step swaps the hand list for the generated one, which ADR D5 expects · Add a GEN step that deletes the hand `PASSTHROUGH` and keeps the membership test, or drop E1.5 from this batch.

Warn · C-004, C-025 / GEN.2 · This repo has no test for "required argument unset gives `InvalidArgument` and spawns nothing" or for timeout expiry giving `TimedOut`. GEN.2 checks only `Limits::default().timeout == None` and `is_retryable(TimedOut) == false`. Both behaviours are tested only upstream (E1.1, E1.4) · Add GEN.2 tests using a shim on `OCX_BINARY_PIN`: an unset required argument with no spawn, and a sleeping shim with `timeout = Some(100ms)`.

Warn · CW.5 · One step writes the tests for 27 ids across 6 test files, plus the fixture server and archive-builder stubs. That is too much for one small brief · Split by pipeline: session and retry; bootstrap; integration, docs and conformance.

Warn · BOOT.4, BOOT.7, CI.1 · Each packs several concerns. BOOT.4 is TLS, CA replace, manifest, mirror, digest-pinned snapshot, size caps and retries. BOOT.7 is a rustls server, a test CA, an archive builder and six cases. CI.1 is the ratchet, the sha-checked tool installer, MSRV and package tasks · Split each into two steps.

Warn · BOOT.7 · Acceptance needs `OCX_SDK_TEST_BINARY=<canary>`, but the resolver (`ocx package which` in `test:integration`) arrives in INTEG.1, wave 3 · Give BOOT.7 a documented one-line resolution command, or have CW.4 supply a `task test:binary` helper.

Warn · CI.4 / FIN.4 · `scripts/wintest.sh` hard-codes the owner's host path `C:\Users\ecom\...` and runs only under WSL. The goal does not request it, and neither the CI.4 nor the FIN.4 acceptance can be checked by another executor · Parametrize the path through an env var and skip with a printed reason when `cmd.exe` is absent. Mark FIN.4 as an owner-machine step.

Warn · Key Decisions / Traceability · The table never says which rows depart from the ADR, so a reader cannot find the nine departures. Row 7 (wrapper script, where ADR D9(f) edits the `RUNNERS` table) and row 10 (semver skip, against ADR D8) contradict ADR text, yet the preamble says none reopens an ADR decision. The ADR R0 order "`fleet.toml` entry first" is dropped silently, and E1.4 timeout joins the E1 batch although ADR R1 and R4 place it after publish · Add a Departs-from-ADR column with the ADR section for each row.

Warn · Traceability rows 2, 10, 11, 13 · Verification lines "`fleet.toml` lists it", "bundle published from `../grimoire-lore`", "reachable under `/integrations/rust`" and "`rust.mdx` links to it" rest on ungranted acts (E3 to E6). The plan does not say these criteria end open as would-be issues · State that those lines stay `not met` and what evidence replaces them.

Info · SITE.3 · The Lighthouse budget is in no goal criterion or decision. It is ported from the Python SDK but not requested · Cut it, or cite the conventions or family requirement.

Info · FIN.5 / FIN.1 · FIN.5 edits `.agents/goals/sdk-family-contract.md`, which the loop ticks and commits itself. LORE.1 acceptance only passes after LORE.2 and hard-codes `--forbid /home/mherwig` · Write the would-be issues to a draft file, and make LORE.1 independently checkable.

Info · GATE.3 / C-036 · GATE.3 asserts that the additive case is red at S0, which is a failing-by-design acceptance. C-036's git-source and `SDKGEN_SOURCE` modes have no named test, only the digest, one-byte and extra-file tests · Mark the additive-red as an xfail with an asserted break reason. Add a git-mode record-parse test.

Info · C-013 · A 50 ms cancel bound is flaky on loaded or Windows deep-tier runners · Keep the 50 ms contract but test with a margin, for example 250 ms.

Info · E2 · The claim file copied from `p/ocx/cli.json` is missing required keys: `deprecated_message: null` and `desc`. The plan lists only `tags {}` · Spell out the full key set from `schema/root.schema.json`.

Info · CW.4 · `ocx-previous = ocx.sh/ocx/cli:0.6.8_20261115222333` appears in no sibling repo. `../ocx/ocx.toml` pins `0.6.6_20261112175442`. Existence is unverified · Resolve it from `ocx --remote index list` at CW.4, as is done for the canary.

Verified claims: 18 checked, 0 wrong (the CW.4 `ocx-previous` tag could not be confirmed; the E2 field list is incomplete, not wrong). Confirmed:
- `baseline_check.py:28` `REF` accepts the canary suffix.
- The theme throws at build on a non-claim base (`index.mjs:219-221`).
- The conformance and spawn test files exist.
- `tests/golden/{reports,errors,cli}.json` are the sdkgen inputs.
- The `--lang`, `--out` and `--contract` flags exist.
- `rust-toolchain.toml` pins 1.95.0 and `LICENSE` is Apache.
- `check-artifacts.py` supports `--forbid`.
- `release:sdkgen:package` and its dry-run exist.
- `test_workflows.py` guards `_RELEASE_ONLY`.
- The index `p/ocx/cli.json` shape matches.
- The conventions task hooks `release:bump-files`, `release:validate` and `workflows:lint` exist.
- The Python SDK `site:lighthouse` and `gen-content.mjs` exist.
- The `fleet.toml` python entry exists.

Not checked: crates.io versions (`tar` ≥ 0.4.45, `zip` ≥ 9.0.5), whether GitHub rebase-merge satisfies the `ocx` signed-commits ruleset, and the exact `release.yml` job names in E1.10.
