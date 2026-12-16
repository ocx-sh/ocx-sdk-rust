// doc: quickstart
// The quickstart page runs this against an installed `ocx`, so it lives in a `live` module (nextest profile
// `integration`).

// doc-begin
use ocx_sdk::{Error, Ocx};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let about = ocx.about()?;
    println!("ocx {}", about.version);
    Ok(())
}
// doc-end

mod live {
    #[test]
    fn the_example_runs_against_an_installed_ocx() {
        super::main().expect("the quickstart example succeeds");
    }
}
