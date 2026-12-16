# sdk-family-essentials

The OCX SDK family contract in one install, for every SDK repository.

```sh
grim add ghcr.io/ocx-sh/lore/sdk-family-essentials
```

| Member | Kind | Covers |
|---|---|---|
| [`sdk-family`](https://github.com/ocx-sh/grimoire-lore/blob/main/docs/sdk-family.md) | rule | Eleven clauses with IDs `SDK-<AREA>-NN`, each with its check, loaded on every turn |
| `sdk-family-reference` | skill | Rationale, per-language notes and check commands. The rule requires it, so the bundle does not list it |

## Members carry no tag

The bundle names its members without a tag. The consumer's `grimoire.lock`
freezes the digests, so a fix to one member does not re-release the bundle.
