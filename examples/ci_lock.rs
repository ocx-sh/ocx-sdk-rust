// doc: ci_lock
use std::path::Path;

use ocx_sdk::bootstrap::{self, Options};
use ocx_sdk::{GlobalOptions, LockArgs};

/// Fails unless the pinned `ocx` finds `ocx.lock` current in `project`.
fn check_lock(project: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let options = Options::new().with_version(bootstrap::TESTED_OCX);
    let globals = GlobalOptions::new()
        .with_project(project)
        .with_frozen(true)
        .with_offline(true);
    let ocx = bootstrap::discover(&options)?.into_ocx().with_globals(globals);
    ocx.lock(&LockArgs::new().with_check(true))?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    check_lock(Path::new("."))?;
    println!("ocx.lock is current");
    Ok(())
}
