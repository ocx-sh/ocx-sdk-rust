<!-- doc_type: how-to -->
<!-- doc_tier: everyday -->

# Manage a project

Declare the tools a repository needs, lock them to digests and run them.
You end with an `ocx.toml` and an `ocx.lock` that your program wrote.

Both programs work in the current directory, so run them in an empty one.
The examples use the package `registry.example.com/tools/hello:1.0.0`.
Put a package of your own registry in its place.

`ocx` also puts the rendered tools into a `.ocx/` directory there.
These calls record your consent, which lets the shell integration of `ocx` apply
the project in your terminal.
Set `OCX_NO_CONSENT` to `1` with `Ocx::with_env` to leave that out.

## Create a project and add a tool {#add}

`Ocx::init` writes an `ocx.toml`.
`Ocx::add` adds a tool to it and locks the tool in `ocx.lock`.
`Ocx::exec` then runs a command with the tools of the project on its `PATH`:

```rust-run
// doc: project_add
use ocx_sdk::{AddArgs, Error, ExecArgs, InitArgs, Ocx};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    ocx.init(&InitArgs::new())?;
    let lock = ocx.add(&AddArgs::new(["registry.example.com/tools/hello:1.0.0"]))?;
    for entry in &lock.items {
        println!("added {} to group {}", entry.name, entry.group);
    }

    let run = ocx.exec(&ExecArgs::new(["hello", "project"]))?;
    print!("{}", String::from_utf8_lossy(&run.stdout));
    Ok(())
}
```

<!-- output: project_add -->
```text
added hello to group default
hello project
```

The tool is named after the last part of its repository.
`AddArgs::with_group` adds it to a named group instead.

## Lock and download the tools {#lock}

Use this in a repository that has an `ocx.toml`.
`Ocx::lock` resolves each tag to a digest, and `Ocx::pull` downloads the locked
tools:

```rust-run
// doc: project_lock
use std::io::Write;

use ocx_sdk::types::{LockReport, WarmedPaths};
use ocx_sdk::{LockArgs, Ocx, PullArgs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `create_new` fails when the file exists, so it replaces nothing.
    let mut project = std::fs::File::create_new("ocx.toml")?;
    writeln!(project, "[tools]")?;
    writeln!(project, r#"hello = "registry.example.com/tools/hello:1.0.0""#)?;

    let ocx = Ocx::discover()?;
    let lock: LockReport = ocx.lock(&LockArgs::new())?.decode("LockReport")?;
    println!("locked {} tool", lock.items.len());

    let pulled: WarmedPaths = ocx.pull(&PullArgs::new())?.decode("WarmedPaths")?;
    for item in &pulled.items {
        println!("{} is {}", item.identifier, item.digest);
    }
    Ok(())
}
```

<!-- output: project_lock -->
```text
locked 1 tool
registry.example.com/tools/hello:1.0.0 is sha256:<digest>
```

The program writes its own `ocx.toml` first, so that it runs in an empty
directory.
Leave those lines out in a repository that has the file.

`lock` and `pull` return a `Raw` value, because their output depends on the
flags.
`Raw::decode` turns it into a report type from `ocx_sdk::types`.
Pass the name of that type as the argument.

Commit both files.
[Reproduce a toolchain in CI](reproducible-ci.md#lock) fails a job when they no
longer match.

## Work in another directory {#directory}

`GlobalOptions::with_project` names the project for every call of one `Ocx`.
Set it through `Ocx::with_globals`.

## See also

- [Run a tool](run-a-tool.md): run a package without a project.
- [Reproduce a toolchain in CI](reproducible-ci.md): check the lock in a job.
- [Handle errors and retry](errors-and-retry.md): branch on a failed call.
