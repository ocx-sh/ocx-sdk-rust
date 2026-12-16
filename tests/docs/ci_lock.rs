// doc: ci_lock
// The CI page runs this against an installed `ocx`, so it lives in a `live` module (nextest profile
// `integration`). The `bootstrap` feature gates the module in `tests/docs.rs`.

// doc-begin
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
// doc-end

mod live {
    use ocx_sdk::{GlobalOptions, LockArgs, Ocx};

    #[test]
    fn the_check_fails_without_a_lock_and_passes_with_one() {
        let project = tempfile::tempdir().expect("a temporary project");
        std::fs::write(project.path().join("ocx.toml"), "[tools]\n").expect("a project file");
        let error = super::check_lock(project.path()).expect_err("no lock exists yet");
        assert!(error.to_string().contains("ocx.lock"), "{error}");

        let globals = GlobalOptions::new().with_project(project.path()).with_offline(true);
        Ocx::discover()
            .expect("an installed ocx")
            .with_globals(globals)
            .lock(&LockArgs::new())
            .expect("an empty project locks");
        super::check_lock(project.path()).expect("the lock is current");
    }
}
