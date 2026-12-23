<!-- doc_type: how-to -->
<!-- doc_tier: everyday -->

# Upgrade from 0.1

Move code from `ocx-sdk` 0.1 to 0.2.
The compiler finds the removed setters and the strings.
It does not find the new meaning of `false`, so check that first.

## Check every setter called with false {#false}

**This change compiles and behaves differently.**
In 0.1, a setter of a flag pair sent nothing for `false`.
In 0.2, `false` sends the negative flag.
So `with_verify(false)` sends `--no-verify` and turns signature checks off.

This command lists the setter calls that pass `true`, `false` or a variable.
Check each one whose flag has a `--no-` form:

```sh
grep -rnE '\.with_[a-z_]+\([!A-Za-z0-9_.()]+\)' src
```

To send neither flag, leave the call out.

## Replace the removed setters and the strings {#setters}

A flag pair had two setters in 0.1, and it has one in 0.2.
The 43 `with_no_` setters that had a positive twin are gone.
Pass `false` to the positive setter instead.
Where 0.1 passed a variable, make the call only when the variable is `true`.
`with_verify(!flag)` is not the same, because it sends `--verify` for `false`.

A setter for a fixed set of values took any string in 0.1.
In 0.2 it takes an enum.
38 setters changed this way.
The enum has the name of the flag and ends in `Choice`.

<!-- doc-norun: 0.1 code, which does not compile with 0.2 -->
```rust
// 0.1
PackagePullArgs::new(["jq:1.8"]).with_no_verify(true);
EnvArgs::new().with_lazy_mode("never");
```
<!-- /doc-norun -->

In 0.2 the same two calls look like this:

```rust-run
// doc: upgrade_setters
use ocx_sdk::{EnvArgs, LazyModeChoice, PackagePullArgs};

fn main() {
    // 0.1: .with_no_verify(true)
    let pull = PackagePullArgs::new(["jq:1.8"]).with_verify(false);
    println!("{pull:?}");

    // 0.1: .with_lazy_mode("never")
    let env = EnvArgs::new().with_lazy_mode(LazyModeChoice::Never);
    println!("lazy mode set: {}", env != EnvArgs::new());
}
```

<!-- output: upgrade_setters -->
```text
PackagePullArgs { platform: None, verify: Some(false), packages: ["jq:1.8"] }
lazy mode set: true
```

A flag that exists only in the negative, such as `--no-cache`, keeps its setter.

## Check your ocx version {#ocx}

Version 0.2 needs `ocx` 0.7.0 or later, as 0.1.1 did.
The constant `contract::MINIMUM_OCX` said 0.6.4 in 0.1.1, and 0.2 corrects it.

## See also

- [Pass command arguments](arguments.md): the setters of 0.2 in detail.
- [Find an error message](troubleshooting.md): when a call fails after the
  upgrade.
