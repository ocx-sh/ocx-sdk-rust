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
