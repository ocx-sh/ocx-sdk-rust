<!-- doc_type: troubleshooting -->

# Fix a call that fails

Use this page when a call fails, whether `ocx` ran or not.
Each entry starts with the message as the crate prints it.

## Error: ocx failed {#ocx-failed}

<!-- error: Error::Ocx -->

The message is `ocx failed: <message>`.
It comes from `Error::Ocx`.

This issue occurs when `ocx` ran and refused the command, and printed an error
document.
The message is the one `ocx` wrote.

Read `document.exit_code`, `document.error.kind` and `document.error.detail`
instead of the message text.
See [Read a failure](../errors-and-retry.md#failure).
When `document.error.retryable` is true, retry the call.

## Error: exited with status {#exited}

<!-- error: Error::Exited -->

The message takes one of these forms, from `Error::Exited`:

```text
ocx <command> exited with status <n> and printed no error document; stderr:
<stderr>
ocx <command> was ended by a signal and printed no error document; stderr:
<stderr>
ocx <command> exited with status <n> and printed no error document or stderr;
run it by hand to see why
```

The first form ends with `(cut, <n> bytes in all)` when stderr is longer than
2000 bytes.
The error keeps all of it.
The second form means a signal ended `ocx`, so no status exists.
The third form means `ocx` wrote nothing to stderr.

This issue occurs when `ocx` failed without printing an error document.
Status 75 marks a temporary failure.

Read the stderr text in the message.
Retry status 75 through `retry::run`.
See [Retry what is safe](../errors-and-retry.md#retry).

## Error: refused before ocx ran {#invalid-argument}

<!-- error: Error::InvalidArgument -->

The message reads:

```text
argument `<name>` refused before ocx ran: <reason>
```

It comes from `Error::InvalidArgument`.

This issue occurs when an argument fails a check before `ocx` starts, so no
process ran.

Fix the value named in the message.

## Error: cannot run ocx {#spawn}

<!-- error: Error::Spawn -->

The message reads:

```text
cannot run ocx: <io error>
```

It comes from `Error::Spawn`, and `Ocx::new` returns it too.

This issue occurs when the path to the binary does not exist, is not a file or
cannot be started.
It also occurs when the output stays open after the process exited.

Check the path and its permissions.
