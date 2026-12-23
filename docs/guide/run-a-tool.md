<!-- doc_type: how-to -->
<!-- doc_tier: everyday -->

# Run a tool

Run a command from a package and read its output and exit code.
You end with code that tells a failed tool from a failed `ocx`.

The examples use the package `registry.example.com/tools/hello:1.0.0`.
Its `hello` command prints a greeting.
Put a package of your own registry in its place.

## Run a command from a package {#package}

`Ocx::package_exec` runs `ocx package exec`.
Give it the packages to put on `PATH`, then the command and its arguments:

```rust-run
// doc: run_package
use ocx_sdk::{Error, Ocx, PackageExecArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let packages = ["registry.example.com/tools/hello:1.0.0"];
    let hello = PackageExecArgs::new(packages, ["hello", "world"]);
    let run = ocx.package_exec(&hello)?;
    print!("{}", String::from_utf8_lossy(&run.stdout));
    println!("exit code: {}", run.exit_code.value());
    Ok(())
}
```

<!-- output: run_package -->
```text
hello world
exit code: 0
```

A package that is not in the local store is downloaded first.
The result is a `Raw` value.
It holds `stdout` and `stderr` as bytes, and `exit_code`.
The text `ocx` writes itself, such as download progress, is in `stderr`.

To run a tool of a project instead, use `Ocx::exec`.
[Manage a project](projects.md#add) shows it.

## Tell a failed tool from a failed ocx {#exit-code}

A tool that exits with an error is a normal result.
A call returns `Err` when `ocx` could not run the tool:

```rust-run
// doc: run_failure
use ocx_sdk::{Error, Ocx, PackageExecArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let packages = ["registry.example.com/tools/hello:1.0.0"];

    // The tool ran and failed: its exit code is part of the result.
    let failing = PackageExecArgs::new(packages, ["sh", "-c", "exit 3"]);
    let run = ocx.package_exec(&failing)?;
    println!("tool exit code: {}", run.exit_code.value());

    // The tool never ran: `ocx` itself failed, so the call returns an error.
    let missing = PackageExecArgs::new(packages, ["no-such-tool"]);
    match ocx.package_exec(&missing) {
        Err(Error::Ocx(document)) => {
            let code = document.exit_code.value();
            println!("ocx exit code: {code}");
        }
        Err(other) => return Err(other),
        Ok(_) => println!("the command ran"),
    }
    Ok(())
}
```

<!-- output: run_failure -->
```text
tool exit code: 3
ocx exit code: 65
```

Check `run.exit_code.is_success()` when a failed tool must stop your program.
[Handle errors and retry](errors-and-retry.md#failure) shows what the error
document holds.

`retry::run` never repeats `package_exec` or `exec`, because a second run could
repeat what the first one did.

## Control the environment {#environment}

The tool inherits the environment of your process.
Three setters of `PackageExecArgs` and `ExecArgs` change that:

- `with_env(["KEY=value"])` sets a variable for the tool.
- `with_isolate(true)` removes what an outer `ocx` added to your environment.
- `with_clean(true)` starts the tool with only the variables of its packages.

## See also

- [Pass command arguments](arguments.md): how setters map to flags.
- [Manage a project](projects.md): lock the tools a repository needs.
- [Handle errors and retry](errors-and-retry.md): branch on a failed call.
