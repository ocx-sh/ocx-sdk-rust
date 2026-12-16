# sdk-family

The family contract of the OCX SDKs: eleven clauses with an ID each, and the
check that enforces each one.

```sh
grim add ghcr.io/ocx-sh/lore/sdk-family
```

Loads on every turn. It has no path filter, because an SDK change can land in
any file.

## What it holds

| Area | IDs | Subject |
|---|---|---|
| Wrapper | SDK-WRAP-01 | Drive the binary, hold no OCX logic |
| Generated layer | SDK-GEN-01 | Never edit it by hand |
| Decode and spawn | SDK-DEC-01, SDK-SPAWN-01 | Follow the shared corpus and spawn cases |
| Version | SDK-VER-01 | Refuse on version skew before spawn |
| Surfaces | SDK-SURF-01, SDK-PROV-01 | Provision and session config stay separate |
| Errors and retry | SDK-ERR-01, SDK-RETRY-01 | Branch on codes, retry only what the wire marks |
| Idiom and API | SDK-IDIOM-01, SDK-API-01 | Thin hand-written layer, stable public API |

A row without a runnable check says `unverified: reading heuristic` and names
what a reviewer looks for. Such a row never blocks.

The rule requires the `sdk-family-reference` skill, which carries the
rationale, per-language notes and the exact check commands.
