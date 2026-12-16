// doc: errors_branch
// The errors page runs this against an installed `ocx`, so it lives in a `live` module (nextest profile
// `integration`). The failure is real: an offline `ocx` refuses to resolve an unpinned tag.

// doc-begin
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
// doc-end

mod live {
    use super::{Error, GlobalOptions, Ocx, PackagePullArgs};

    #[test]
    fn the_example_branches_on_a_real_failure() {
        super::main().expect("the errors example handles the failure itself");
    }

    #[test]
    fn the_failure_the_page_describes_carries_exit_code_81_and_permission_denied() {
        let ocx = Ocx::discover()
            .expect("an installed ocx")
            .with_globals(GlobalOptions::new().with_offline(true));
        let pull = PackagePullArgs::new(["registry.example.invalid/tool:1"]);
        let Err(Error::Ocx(document)) = ocx.package_pull(&pull) else {
            panic!("an offline pull of an unpinned tag must fail with an error document");
        };
        assert_eq!(document.exit_code.value(), 81);
        assert_eq!(document.error.kind.as_str(), "permission_denied");
        assert!(!document.error.retryable);
    }
}
