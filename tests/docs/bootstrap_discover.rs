// doc: bootstrap_discover
// The bootstrap page runs this against an installed `ocx`, so it lives in a `live` module (nextest profile
// `integration`). The `bootstrap` feature gates the module in `tests/docs.rs`.

// doc-begin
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
// doc-end

mod live {
    #[test]
    fn the_example_adopts_an_installed_ocx() {
        super::main().expect("the discover example succeeds");
    }
}
