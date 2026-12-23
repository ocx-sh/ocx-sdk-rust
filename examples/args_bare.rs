// doc: args_bare
use ocx_sdk::{Error, Ocx, PackageEnvArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let packages = ["registry.example.com/tools/hello:1.0.0"];

    // Sends `--shell` with no value, so `ocx` detects your shell.
    let env = ocx.package_env(&PackageEnvArgs::new(packages).with_shell_bare())?;
    let script = String::from_utf8_lossy(&env.stdout);
    println!("sets PATH: {}", script.contains("PATH="));
    Ok(())
}
