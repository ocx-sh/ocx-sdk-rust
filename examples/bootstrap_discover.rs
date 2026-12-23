// doc: bootstrap_discover
use ocx_sdk::bootstrap::{self, Options};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let found = bootstrap::discover(&Options::new())?;
    println!(
        "ocx {} from {:?} at {}",
        found.version(),
        found.source(),
        found.path().display()
    );
    let ocx = found.into_ocx();
    println!("{}", ocx.about()?.version);
    Ok(())
}
