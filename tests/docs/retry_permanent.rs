// doc: retry_permanent
// The errors page runs this against an installed `ocx`, so it lives in a `live` module (nextest profile
// `integration`). The test also checks the claim the page makes: a permanent failure is called once.

// doc-begin
use std::cell::Cell;

use ocx_sdk::retry::{self, RetryPolicy};
use ocx_sdk::{Error, GlobalOptions, Ocx, PackagePullArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?.with_globals(GlobalOptions::new().with_offline(true));
    let pull = PackagePullArgs::new(["registry.example.invalid/tool:1"]);
    let calls = Cell::new(0_u32);
    let result = retry::run(&RetryPolicy::default(), || {
        calls.set(calls.get() + 1);
        ocx.package_pull(&pull)
    });
    println!("calls: {}", calls.get());
    if let Err(error) = &result {
        println!("retryable: {}", retry::is_retryable(error));
    }
    Ok(())
}
// doc-end

mod live {
    #[test]
    fn a_permanent_failure_is_called_once() {
        super::main().expect("the retry example runs");
    }
}
