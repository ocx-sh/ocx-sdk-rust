// doc: stderr_handler
use ocx_sdk::{Error, Ocx};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?.with_stderr_handler(|command, stderr| {
        eprintln!("ocx {command}: {}", String::from_utf8_lossy(stderr).trim_end());
    });
    println!("ocx {}", ocx.about()?.version);
    Ok(())
}
