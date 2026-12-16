---
name: sdk-family-reference
description: Depth files behind the sdk-family rule, loaded on demand. Use when the sdk-family rule routes you to a depth file, when a task cites an SDK-<AREA>-NN rule ID the index only summarises, or when you add or wire a check for an SDK clause.
license: Apache-2.0
metadata:
  summary: Depth files behind the sdk-family rule
  keywords: sdk,ocx,family-contract,conformance,generated-code,retry,provision,reference
  claude.user-invocable: "false"
---

# sdk-family-reference

Depth for the `sdk-family` rule, installed with it. The rule index says which file fits the task. Read that one file and not the whole set.

| File | Holds |
|---|---|
| [contract.md](contract.md) | the rationale and the verification block of each clause, SDK-WRAP-01 to SDK-API-01 |
| [languages.md](languages.md) | the Rust mapping of every clause to its task or test, and what the Python and Java SDKs lack |
| [gates.md](gates.md) | copy-ready commands for each check, grouped by language |

A command in these files is real only where the text says so. A check marked as created by a later plan step does not exist yet. Treat it as a gap, not as a pass.
