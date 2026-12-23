// doc: session_offline
use ocx_sdk::env::{OCX_FROZEN, OCX_OFFLINE};
use ocx_sdk::session::Session;
use ocx_sdk::{Error, Ocx};

fn main() -> Result<(), Error> {
    let session = Session::new().var(OCX_OFFLINE, "1").var(OCX_FROZEN, "1");
    let ocx = session.apply(Ocx::discover()?);
    println!("ocx {}", ocx.about()?.version);
    Ok(())
}
