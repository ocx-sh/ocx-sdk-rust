<!-- doc_type: how-to -->
<!-- doc_tier: integration -->

# Publish a package

Bundle a directory into a package and push it to a registry.
You end with a package that others can pull by its name.

The examples push to `registry.example.com`.
Put a registry you can write to in its place.

## Log in {#login}

`Ocx::login` stores credentials for one registry.
The password goes to `ocx` through stdin, so it is never a command argument:

```rust-run
// doc: publish_login
use ocx_sdk::{LoginArgs, Ocx, Secret};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Ok(password) = std::env::var("REGISTRY_PASSWORD") else {
        return Err("REGISTRY_PASSWORD is not set to a text value".into());
    };

    let ocx = Ocx::discover()?;
    let login = ocx.login(
        &LoginArgs::new()
            .with_registry("registry.example.com")
            .with_username("robot")
            .with_password_stdin(Secret::new(password)),
    )?;
    println!("logged in to {} as {}", login.registry, login.username);
    Ok(())
}
```

<!-- output: publish_login -->
```text
logged in to registry.example.com as robot
```

`Secret` prints as `<redacted>` in debug output.
`ocx` tests the credentials against the registry before it stores them.
`with_probe(false)` skips that test.

`ocx` stores them with the credential helper that Docker uses.
Without a helper the call fails with exit code 78.

In CI you can skip the login and pass a token for each call.
[Name a per-registry variable](session-config.md#registry) shows the variable.
When the registry needs a user name with it, set `OCX_AUTH_{REGISTRY}_USER` too.

## Create and push {#push}

`Ocx::package_create` bundles a directory.
`Ocx::package_push` sends the bundle to the registry.
Run this program in an empty directory, because it creates its own content:

```rust-run
// doc: publish_push
use std::io::Write;

use ocx_sdk::{Ocx, Outcome, PackageCreateArgs, PackagePushArgs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `create_dir` and `create_new` fail when the name exists, so they replace
    // nothing.
    std::fs::create_dir("greeting")?;
    std::fs::write("greeting/greeting.txt", "hello\n")?;
    let mut metadata = std::fs::File::create_new("metadata.json")?;
    metadata.write_all(br#"{"type": "bundle", "version": 1}"#)?;

    let ocx = Ocx::discover()?;
    ocx.package_create(
        &PackageCreateArgs::new("greeting")
            .with_identifier("registry.example.com/tools/greeting:1.0.0")
            .with_platform("any")
            .with_metadata("metadata.json")
            .with_output("greeting.tar.gz"),
    )?;

    let push = PackagePushArgs::new().with_layers(["greeting.tar.gz"]);
    match ocx.package_push(&push)? {
        Outcome::Success(report) => println!("pushed {}", report.identifier),
        Outcome::Failed { exit_code, .. } => {
            let code = exit_code.value();
            return Err(format!("push failed with exit code {code}").into());
        }
        other => return Err(format!("unknown outcome: {other:?}").into()),
    }
    Ok(())
}
```

<!-- output: publish_push -->
```text
pushed registry.example.com/tools/greeting:1.0.0
```

`package_create` writes the metadata and a receipt beside the bundle.
`package_push` reads the name, the platform and the metadata from them.
`package_create` fails when the bundle exists, and `with_force(true)` replaces
it.

## Read the outcome {#outcome}

`package_push` returns an `Outcome`, because it can print a report and still
fail:

- `Outcome::Success` holds the report.
- `Outcome::Failed` holds the report and the exit code.
- `Err` means that `ocx` printed no report.

A push changes the registry, so `retry::run` does not repeat it by default.
[Retry what is safe](errors-and-retry.md#retry) explains how to allow it.

## See also

- [Run a tool](run-a-tool.md): run a command from a package.
- [Configure a session](session-config.md#secrets): keep a token out of logs.
- [Handle errors and retry](errors-and-retry.md): branch on a failed push.
