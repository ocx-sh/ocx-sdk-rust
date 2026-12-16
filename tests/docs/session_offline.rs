// doc: session_offline
// The session page runs this against an installed `ocx`, so it lives in a `live` module (nextest profile
// `integration`).

// doc-begin
use ocx_sdk::env::{OCX_FROZEN, OCX_OFFLINE};
use ocx_sdk::session::Session;
use ocx_sdk::{Error, Ocx};

fn main() -> Result<(), Error> {
    let session = Session::new().var(OCX_OFFLINE, "1").var(OCX_FROZEN, "1");
    let ocx = session.apply(Ocx::discover()?);
    println!("ocx {}", ocx.about()?.version);
    Ok(())
}
// doc-end

mod live {
    #[test]
    fn the_example_runs_offline_against_an_installed_ocx() {
        super::main().expect("the offline example succeeds");
    }
}
