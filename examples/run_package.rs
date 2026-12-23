// doc: run_package
use ocx_sdk::{Error, Ocx, PackageExecArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let packages = ["registry.example.com/tools/hello:1.0.0"];
    let hello = PackageExecArgs::new(packages, ["hello", "world"]);
    let run = ocx.package_exec(&hello)?;
    print!("{}", String::from_utf8_lossy(&run.stdout));
    println!("exit code: {}", run.exit_code.value());
    Ok(())
}
