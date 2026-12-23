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
