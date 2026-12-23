// doc: quickstart
use ocx_sdk::{Error, Ocx, PackageExecArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let run = ocx.package_exec(&PackageExecArgs::new(
        ["ocx.sh/shellcheck/shellcheck:0.11.0"],
        ["shellcheck", "--version"],
    ))?;
    print!("{}", String::from_utf8_lossy(&run.stdout));
    Ok(())
}
