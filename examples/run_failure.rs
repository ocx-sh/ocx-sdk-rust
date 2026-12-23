// doc: run_failure
use ocx_sdk::{Error, Ocx, PackageExecArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let packages = ["registry.example.com/tools/hello:1.0.0"];

    // The tool ran and failed: its exit code is part of the result.
    let failing = PackageExecArgs::new(packages, ["sh", "-c", "exit 3"]);
    let run = ocx.package_exec(&failing)?;
    println!("tool exit code: {}", run.exit_code.value());

    // The tool never ran: `ocx` itself failed, so the call returns an error.
    let missing = PackageExecArgs::new(packages, ["no-such-tool"]);
    match ocx.package_exec(&missing) {
        Err(Error::Ocx(document)) => {
            let code = document.exit_code.value();
            println!("ocx exit code: {code}");
        }
        Err(other) => return Err(other),
        Ok(_) => println!("the command ran"),
    }
    Ok(())
}
