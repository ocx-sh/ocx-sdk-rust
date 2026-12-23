<!-- doc_type: how-to -->
<!-- doc_tier: everyday -->

# Configure a session

Pass offline mode, frozen mode and registry credentials to every `ocx` call.
You end with an `Ocx` handle whose children run with the variables you chose.

A `Session` is an ordered list of environment variables.
`Session::apply` copies them onto an `Ocx` in insertion order: `with_secret_env`
for a secret, `with_env` for the rest.
The child gets them on top of your own environment.

## Set variables by name {#names}

Name every variable through the `env` constants.
Each constant is a public variable of `ocx`, so a typo is a compile error.

```rust-run
// doc: session_offline
use ocx_sdk::env::{OCX_FROZEN, OCX_OFFLINE};
use ocx_sdk::session::Session;
use ocx_sdk::{Error, Ocx};

fn main() -> Result<(), Error> {
    let session = Session::new().var(OCX_OFFLINE, "1").var(OCX_FROZEN, "1");
    let ocx = session.apply(Ocx::discover()?);
    println!("ocx {}", ocx.about()?.version);
    Ok(())
}
```

<!-- output: session_offline -->
```text
ocx 0.7.0
```

`OCX_OFFLINE` stops all network access.
`OCX_FROZEN` keeps tag resolution on the local index and never fetches an
unknown tag.
`env::PUBLIC` lists every public variable with a summary.

The same settings exist as command-line options.
`GlobalOptions::with_offline` and `with_frozen` pass them through
`Ocx::with_globals`.
A session sets the environment instead, so it also reaches variables that have
no option.

Two details of order matter:

- When a name appears twice, the later pair replaces the earlier one, and the
  child sees that one.
- A call to `Ocx::with_env` after `apply` replaces the session's value for that
  name, and the replacement is not secret.

`apply` takes `&self`, so one session configures many `Ocx` handles.

## Remove an inherited variable {#remove}

The child inherits every variable of your process, credentials included.
`Ocx::without_env` removes one, so `ocx` never sees it:

```rust-run
// doc: session_remove
use ocx_sdk::env::{OCX_IDENTITY_TOKEN, OCX_KEY_PASSWORD};
use ocx_sdk::{Error, Ocx};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?
        .without_env(OCX_IDENTITY_TOKEN.as_str())
        .without_env(OCX_KEY_PASSWORD.as_str());
    println!("ocx {}", ocx.about()?.version);
    Ok(())
}
```

<!-- output: session_remove -->
```text
ocx 0.7.0
```

The last call for a name wins.
A later `with_env`, or a session that sets the name, puts the variable back.
`OCX_BINARY_PIN` cannot be removed, because every child gets the path of the
binary the `Ocx` runs.

## Name a per-registry variable {#registry}

Some variables carry a placeholder, such as `OCX_AUTH_{REGISTRY}_TOKEN`.
`EnvPattern::fill` builds the name for one registry.
`ocx` reads the registry name with every character outside `A-Z`, `a-z` and
`0-9` replaced by `_`.
The case stays.
So `registry.example.com` becomes `registry_example_com`, and computing that is
your job.

## Keep secrets out of logs {#secrets}

`Session::secret` sets a variable whose value `Debug` always redacts, under any
name, in the `Session` and in the `Ocx` it is applied to.
`Session::var` also redacts, when the name is a secret public variable such as
`OCX_AUTH_{REGISTRY}_TOKEN`.
The child still gets the real value in both cases.

```rust-run
// doc: session_secret
use ocx_sdk::env;
use ocx_sdk::session::Session;

fn main() {
    let token_name = env::OCX_AUTH_REGISTRY_TOKEN.fill("registry_example_com");
    let session = Session::new()
        .var(env::OCX_OFFLINE, "0")
        .secret(token_name, "example-token-value");
    let shown = format!("{session:?}");
    assert!(!shown.contains("example-token-value"));
    println!("{shown}");
}
```

<!-- output: session_secret -->
```text
[("OCX_OFFLINE", "0"), ("OCX_AUTH_registry_example_com_TOKEN", "<redacted>")]
```

The output shows the names, and `<redacted>` in place of the token.
`Session` does not implement `Display`, so `{session}` does not compile.

`Session::apply` hands a secret to `Ocx::with_secret_env`, so logging the `Ocx`
shows `<redacted>` too.
Call `with_secret_env` yourself for a secret you set on an `Ocx` directly,
because `Ocx::with_env` redacts only the names `env::is_secret` knows.

Redaction covers `Debug` only.
A secret that the child itself prints on stderr is not scrubbed from the
`stderr` of `Error::Exited`.
Do not log that field for a command that may echo its environment.
The same holds for the bytes a
[stderr handler](errors-and-retry.md#stderr) receives.

## Combine with bootstrap {#bootstrap}

`Found::into_ocx` returns an `Ocx`, so a session applies to it the same way.
See [Provide an ocx binary](bootstrap.md#ensure) for how to obtain the `Found`
value.

## See also

- [Provide an ocx binary](bootstrap.md): adopt or download `ocx`.
- [Reproduce a toolchain in CI](reproducible-ci.md): frozen and pinned runs.
- [Handle errors and retry](errors-and-retry.md): what a failed call returns.
