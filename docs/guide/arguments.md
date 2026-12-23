<!-- doc_type: how-to -->
<!-- doc_tier: everyday -->

# Pass command arguments

Turn the flags of an `ocx` command into calls on its argument struct.
You end knowing which setter sends which flag.

Each command has one struct, named after it.
`ocx package pull` takes a `PackagePullArgs`.
Required arguments go into `new`, and each optional flag is a `with_` setter.
Options that every command takes, such as `--offline`, are on `GlobalOptions`.

## Turn a flag on or off {#pair}

Many flags come as a pair, such as `--verify` and `--no-verify`.
One setter covers both:

```rust-run
// doc: args_pair
use ocx_sdk::{Error, Ocx, PackagePullArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let pull = PackagePullArgs::new(["registry.example.com/tools/hello:1.0.0"]);

    // No call: neither flag is sent, and `ocx` decides.
    ocx.package_pull(&pull)?;

    // `true` sends `--verify`, and `false` sends `--no-verify`.
    ocx.package_pull(&pull.clone().with_verify(true))?;
    let pulled = ocx.package_pull(&pull.with_verify(false))?;
    println!("pulled {} package", pulled.items.len());
    Ok(())
}
```

<!-- output: args_pair -->
```text
pulled 1 package
```

Without a call, neither flag is sent.
That differs from `false`, which sends the negative flag and overrides your
configuration.
Here `with_verify(false)` turns the signature check off for that call.

A flag without a positive form keeps its name, as in `with_no_cache(true)`.
There `false` sends nothing.

## Choose one of several values {#choice}

A flag that accepts a fixed set of values takes an enum.
Its name ends in `Choice`, so a wrong value does not compile:

```rust-run
// doc: args_choice
use ocx_sdk::{Error, LazyModeChoice, Ocx, PackageExecArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let packages = ["registry.example.com/tools/hello:1.0.0"];

    let hello = PackageExecArgs::new(packages, ["hello", "choice"]);

    // Sends `--lazy-mode=never`.
    let hello = hello.with_lazy_mode(LazyModeChoice::Never);
    let run = ocx.package_exec(&hello)?;
    print!("{}", String::from_utf8_lossy(&run.stdout));
    Ok(())
}
```

<!-- output: args_choice -->
```text
hello choice
```

The enums are `#[non_exhaustive]`, because a later `ocx` can accept more values.
A `match` on one needs a catch-all arm.

## Send a flag without its value {#bare}

Some flags have an optional value, such as `--shell` and `--shell=bash`.
The setter that ends in `_bare` sends the flag alone:

```rust-run
// doc: args_bare
use ocx_sdk::{Error, Ocx, PackageEnvArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let packages = ["registry.example.com/tools/hello:1.0.0"];

    // Sends `--shell` with no value, so `ocx` detects your shell.
    let env = ocx.package_env(&PackageEnvArgs::new(packages).with_shell_bare())?;
    let script = String::from_utf8_lossy(&env.stdout);
    println!("sets PATH: {}", script.contains("PATH="));
    Ok(())
}
```

<!-- output: args_bare -->
```text
sets PATH: true
```

`with_shell(ShellChoice::Bash)` sends the value.
The last call wins when you use both.

## See also

- [Run a tool](run-a-tool.md): the calls these examples build on.
- [Upgrade from 0.1](upgrade.md): what changed in these setters.
- [API reference](../reference/api.md#items): where to find every struct.
