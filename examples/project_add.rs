// doc: project_add
use ocx_sdk::{AddArgs, Error, ExecArgs, InitArgs, Ocx};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    ocx.init(&InitArgs::new())?;
    let lock = ocx.add(&AddArgs::new(["registry.example.com/tools/hello:1.0.0"]))?;
    for entry in &lock.items {
        println!("added {} to group {}", entry.name, entry.group);
    }

    let run = ocx.exec(&ExecArgs::new(["hello", "project"]))?;
    print!("{}", String::from_utf8_lossy(&run.stdout));
    Ok(())
}
