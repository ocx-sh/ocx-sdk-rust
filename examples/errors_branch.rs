// doc: errors_branch
use ocx_sdk::types::ErrorDetail;
use ocx_sdk::{Error, GlobalOptions, Ocx, PackagePullArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?.with_globals(GlobalOptions::new().with_offline(true));
    let pull = PackagePullArgs::new(["registry.example.invalid/tool:1"]);
    match ocx.package_pull(&pull) {
        Ok(paths) => println!("pulled {paths:?}"),
        Err(Error::Ocx(document)) => {
            println!("command: {}", document.command);
            println!("exit code: {}", document.exit_code.value());
            println!("category: {}", document.error.kind.as_str());
            match document.error.detail {
                Some(ErrorDetail::IndexResolutionBlocked) => {
                    println!("pin a digest or go online");
                }
                Some(detail) => println!("detail: {}", detail.as_str()),
                None => println!("no detail: {}", document.error.message),
            }
            println!("retryable: {}", document.error.retryable);
        }
        Err(other) => return Err(other),
    }
    Ok(())
}
