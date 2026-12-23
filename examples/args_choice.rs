// doc: args_choice
use ocx_sdk::{Error, LazyModeChoice, Ocx, PackageExecArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let packages = ["registry.example.com/tools/hello:1.0.0"];

    let hello = PackageExecArgs::new(packages, ["hello", "choice"]);

    // Sends `--lazy-mode=never`.
    let hello = hello.with_lazy_mode(LazyModeChoice::Never);
    let run = ocx.package_exec(&hello)?;
    print!("{}", String::from_utf8_lossy(&run.stdout));
    Ok(())
}
