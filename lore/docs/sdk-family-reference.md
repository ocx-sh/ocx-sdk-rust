# sdk-family-reference

The support skill of the `sdk-family` rule. It carries the rationale, the per-language notes and the check commands the rule's index routes to, so the rule itself stays short.

It installs automatically with the rule. Add the rule, not the skill.

```sh
grim add ghcr.io/ocx-sh/lore/sdk-family
```

The skill is not user-invocable. The agent loads it when the rule points at one of its files.
