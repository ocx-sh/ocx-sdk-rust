// doc: upgrade_setters
use ocx_sdk::{EnvArgs, LazyModeChoice, PackagePullArgs};

fn main() {
    // 0.1: .with_no_verify(true)
    let pull = PackagePullArgs::new(["jq:1.8"]).with_verify(false);
    println!("{pull:?}");

    // 0.1: .with_lazy_mode("never")
    let env = EnvArgs::new().with_lazy_mode(LazyModeChoice::Never);
    println!("lazy mode set: {}", env != EnvArgs::new());
}
