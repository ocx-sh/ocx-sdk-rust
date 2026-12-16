<!-- doc_type: troubleshooting -->

# Fix a call that stops early

Use this page when a call ends on a limit, a deadline or a cancel.
Each entry starts with the message as the crate prints it.

## Error: passed the limit of {#output-limit}

<!-- error: Error::OutputTooLarge -->

The message reads:

```text
ocx <stdout|stderr> passed the limit of <n> bytes and the process was killed;
raise `Limits::max_<stream>` or narrow the command
```

It comes from `Error::OutputTooLarge`.

This issue occurs when a call prints more than the output cap.
The defaults are 64 MiB of standard output and 4 MiB of standard error.

Raise the limits with `Ocx::with_limits`, or narrow the command.

## Error: did not finish within {#timeout}

<!-- error: Error::TimedOut -->

The message reads:

```text
ocx <command> did not finish within <duration> and was ended; raise
`Limits::timeout` or find out why it is slow
```

It comes from `Error::TimedOut`.

This issue occurs when a call outlasts `Limits::timeout`.
The default sets no deadline.

Raise `timeout`, or call again yourself: `retry::run` never retries a timeout.

## Error: the call was cancelled and the ocx process was ended {#cancelled}

<!-- error: Error::Cancelled -->

It comes from `Error::Cancelled`.

This issue occurs when the `CancelToken` attached to the `Ocx` handle or the
retry policy fired.
The running process was interrupted and killed after the grace period.

This is the requested outcome, not a fault.
