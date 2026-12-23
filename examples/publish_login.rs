// doc: publish_login
use ocx_sdk::{LoginArgs, Ocx, Secret};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Ok(password) = std::env::var("REGISTRY_PASSWORD") else {
        return Err("REGISTRY_PASSWORD is not set to a text value".into());
    };

    let ocx = Ocx::discover()?;
    let login = ocx.login(
        &LoginArgs::new()
            .with_registry("registry.example.com")
            .with_username("robot")
            .with_password_stdin(Secret::new(password)),
    )?;
    println!("logged in to {} as {}", login.registry, login.username);
    Ok(())
}
