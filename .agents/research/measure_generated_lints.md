# Measure: generated lint backlog

Written: 2026-12-15 · Source: a real run at the wave's tip (generator commit `52c768ef073765f2412e347970d2b91c989d3a55`, toolchain 1.95.0).

Command:

```sh
cargo clippy --all-targets --all-features --message-format=json -- --cap-lints warn -W clippy::pedantic \
  -W clippy::unwrap_used -W clippy::expect_used -W clippy::indexing_slicing -W clippy::panic_in_result_fn \
  -W clippy::unwrap_in_result -W clippy::get_unwrap -W clippy::dbg_macro -W clippy::todo -W clippy::unimplemented \
  -W clippy::mem_forget -W clippy::string_slice -W clippy::integer_division -W unreachable_pub
```

`--cap-lints warn` lets every target compile past the `warnings = "deny"` of the manifest, so the count covers lib, lib tests and integration tests. Hits are deduplicated by code, file, line and column, because lib and lib-test builds both compile `src/generated/`. Keys split as the LINT-16 ratchet needs: `generated:<code>` for a hit in `src/generated/`, `<code>` for a hit in hand-written code and tests.

Total: 644 hits, 493 generated and 151 hand-written. Hand-written hits are the stubs of this wave (`unimplemented`) and the `unreachable_pub` and `expect_used` hits of the test support and test files; the stubs disappear as the pipeline steps land.

| Key | Count | Example locations |
|---|---|---|
| `generated:clippy::must_use_candidate` | 170 | `src/generated/contract.rs:180`, `src/generated/contract.rs:185`, `src/generated/contract.rs:221` |
| `generated:clippy::doc_markdown` | 106 | `src/generated/commands.rs:23`, `src/generated/commands.rs:26`, `src/generated/commands.rs:32` |
| `generated:clippy::missing_errors_doc` | 86 | `src/generated/commands.rs:2742`, `src/generated/commands.rs:2750`, `src/generated/commands.rs:2760` |
| `generated:clippy::similar_names` | 76 | `src/generated/commands.rs:2751`, `src/generated/commands.rs:2761`, `src/generated/commands.rs:2770` |
| `unreachable_pub` | 72 | `src/bootstrap/../../tests/support/mod.rs:4`, `src/bootstrap/../../tests/support/mod.rs:5`, `src/bootstrap/../../tests/support/mod.rs:15` |
| `clippy::unimplemented` | 58 | `src/retry.rs:14`, `src/retry.rs:22`, `src/retry.rs:28` |
| `generated:clippy::struct_excessive_bools` | 25 | `src/generated/commands.rs:22`, `src/generated/commands.rs:84`, `src/generated/commands.rs:136` |
| `generated:clippy::match_same_arms` | 18 | `src/generated/exit.rs:20`, `src/generated/exit.rs:27`, `src/generated/exit.rs:43` |
| `clippy::expect_used` | 9 | `tests/docs.rs:125`, `tests/docs.rs:138`, `tests/docs.rs:139` |
| `generated:clippy::too_many_lines` | 5 | `src/generated/exit.rs:41`, `src/generated/types.rs:4639`, `src/generated/types.rs:5232` |
| `clippy::unwrap_used` | 4 | `tests/bootstrap_net.rs:22`, `tests/bootstrap.rs:20`, `tests/bootstrap.rs:26` |
| `clippy::duplicate_mod` | 3 | `src/bootstrap/../../tests/support/mod.rs:4`, `src/bootstrap/tests_local.rs:5`, `src/bootstrap/../../tests/support/mod.rs:5` |
| `generated:clippy::disallowed_methods` | 3 | `src/generated/spawn.rs:122`, `src/generated/spawn.rs:202`, `src/generated/spawn.rs:227` |
| `clippy::format_collect` | 3 | `src/bootstrap/../../tests/support/archive.rs:34`, `src/conformance_tests.rs:220`, `tests/support/archive.rs:34` |
| `generated:clippy::string_slice` | 2 | `src/generated/env.rs:379`, `src/generated/env.rs:388` |
| `generated:clippy::needless_pass_by_value` | 1 | `src/generated/runtime.rs:466` |
| `generated:clippy::indexing_slicing` | 1 | `src/generated/spawn.rs:167` |
| `clippy::redundant_closure_for_method_calls` | 1 | `src/conformance_tests.rs:90` |
| `clippy::indexing_slicing` | 1 | `tests/docs.rs:34` |

## Reading

- Generator-owned fixes (IC `ic-sdkgen-lint`): `must_use_candidate`, `missing_errors_doc`, `doc_markdown`, `match_same_arms`, `similar_names`, `struct_excessive_bools`, `too_many_lines` and the single `needless_pass_by_value`.
- `generated:clippy::disallowed_methods` is `std::thread::sleep` in the spawn poll loop, which `clippy.toml` bans (LINT-09). The generator must wait with `park_timeout`, or the loop carries an item-level `#[expect]` upstream.
- `generated:clippy::string_slice` and `generated:clippy::indexing_slicing` are LINT-05 hits in `env.rs` and `spawn.rs`.
- Not measured: `clippy::missing_panics_doc` (no hit: no generated function panics) and `arithmetic_side_effects` (deferred by LINT-05).
