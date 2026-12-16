<!-- doc_type: explanation -->

# How the crate is layered {#layers}

This page explains how `ocx-sdk` is built, what each layer owns and what the
crate leaves out on purpose.
Knowing the split tells you where a behaviour comes from and why the crate stays
small.

## Why the crate wraps the CLI {#wrap}

The crate runs the `ocx` binary as a child process.
It does not link the `ocx` code.
A call therefore behaves like the same command in a shell, with the same cache,
index and credentials.
The binary stays the only implementation of what `ocx` does.
The crate describes how to call it and how to read the answer.

The contract between the two is the machine interface of `ocx`: JSON reports on
standard output, error documents, exit codes and a version handshake.
The crate rejects a binary whose contract differs from the one it was generated
from.
This turns a silent mismatch into an error you can read.

## Layer one: generated wire and process layer {#generated}

The largest part of the crate is generated from the machine-interface
description of `ocx`.
The generator is `ocx_sdkgen`, and `Cargo.toml` records the published package
the code came from.
The generated layer holds:

- One method per command on `Ocx`, and an argument struct per command.
- A report type per command, decoded from the JSON the command prints.
- The error type `Error`, the exit codes and the public environment variables.
- The process code that starts the binary, caps its output, and handles timeout
  and cancellation.

The code is generated because a hand-written copy of every command would drift
from the binary.
A rename in `ocx` then becomes a compile error instead of a wrong call at run
time.
A check regenerates the code from the recorded package and compares the result
with the files in the crate.
So a hand edit of generated code fails the check.

The argument structs and the report types are `#[non_exhaustive]`, and the
arguments have constructors with setters.
The reason is additive change.
A new optional argument or a new report field then does not break a caller, so
most upstream changes ship as a patch release.

## Layer two: the thin hand-written layer {#handwritten}

Three modules are written by hand.
They hold behaviour that is the same for every command.

`session`
: A list of environment pairs for the child.
  It names variables through generated constants and passes values through
  unparsed, because the grammar of a value is `ocx` logic.
  It hides secret values in `Debug` output, in the session and in the `Ocx`
  it is applied to.
  Environment is the carrier because `ocx` forwards `OCX_*` variables to the
  child `ocx` processes it starts, and flags do not reach them.

`retry`
: A policy with attempts, backoff and jitter.
  It retries only when `ocx` marks a failure as retryable or exits with status
  75.
  It does not retry commands that change state, unless you opt in.
  Cancellation ends a wait early.
  `retry::run` returns the error of the last attempt unchanged, so wrapping a
  call changes no types.

`bootstrap`
: Finds an acceptable `ocx` binary, or downloads and verifies one.
  It lives behind a feature, so the default build carries no HTTP or TLS code.
  A candidate is accepted for compatibility, not only for presence.

## What the crate leaves out {#not-in-the-sdk}

The crate deliberately does not do these things:

- It does not re-implement `ocx`: no registry client, no package resolution, no
  cache logic.
- It does not compute values `ocx` owns, such as the registry slug in a
  per-registry variable name.
- It does not parse or validate the value of an environment variable.
- It does not retry commands that change state unless you ask.
- It does not run `ocx self setup`, edit `PATH` or modify a shell profile.
- It does not block, because it uses no async runtime. Each call is a blocking
  call on a child process.
- It does not hold per-command wrappers beyond the generated ones.

Each exclusion keeps one source of truth.
When `ocx` changes how it names a registry or parses a flag, the crate needs no
change.

## Where the layers meet {#seams}

Every layer returns the generated `Error`, except `bootstrap`, which has its own
error type.
Bootstrap wraps the generated error from the handshake.
The hand-written layers call the generated `Ocx`, and the generated layer never
calls them.
See the [API reference](../reference/api.md#items) for the module list, and
[Handle errors and retry](../guide/errors-and-retry.md#variants) for the error
variants.
