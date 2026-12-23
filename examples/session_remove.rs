// doc: session_remove
use ocx_sdk::env::{OCX_IDENTITY_TOKEN, OCX_KEY_PASSWORD};
use ocx_sdk::{Error, Ocx};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?
        .without_env(OCX_IDENTITY_TOKEN.as_str())
        .without_env(OCX_KEY_PASSWORD.as_str());
    println!("ocx {}", ocx.about()?.version);
    Ok(())
}
