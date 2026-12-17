// doc: stderr_handler
// The errors page runs this against an installed `ocx`, so it lives in a `live` module (nextest profile
// `integration`).

// doc-begin
use ocx_sdk::{Error, Ocx};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?.with_stderr_handler(|command, stderr| {
        eprintln!("ocx {command}: {}", String::from_utf8_lossy(stderr).trim_end());
    });
    println!("ocx {}", ocx.about()?.version);
    Ok(())
}
// doc-end

mod live {
    #[test]
    fn the_example_runs_with_a_handler() {
        super::main().expect("the stderr example succeeds");
    }
}
