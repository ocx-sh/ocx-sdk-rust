// doc: session_remove
// The session page runs this against an installed `ocx`, so it lives in a `live` module (nextest profile
// `integration`).

// doc-begin
use ocx_sdk::env::{OCX_IDENTITY_TOKEN, OCX_KEY_PASSWORD};
use ocx_sdk::{Error, Ocx};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?
        .without_env(OCX_IDENTITY_TOKEN.as_str())
        .without_env(OCX_KEY_PASSWORD.as_str());
    println!("ocx {}", ocx.about()?.version);
    Ok(())
}
// doc-end

mod live {
    #[test]
    fn the_example_runs_without_the_signing_credentials() {
        super::main().expect("the removal example succeeds");
    }
}
