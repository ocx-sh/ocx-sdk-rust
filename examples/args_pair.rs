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
