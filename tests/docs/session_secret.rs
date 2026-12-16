// doc: session_secret
// This example needs no `ocx` binary, so the default nextest profile runs it.

// doc-begin
use ocx_sdk::env;
use ocx_sdk::session::Session;

fn main() {
    let token_name = env::OCX_AUTH_REGISTRY_TOKEN.fill("registry_example_com");
    let session = Session::new()
        .var(env::OCX_OFFLINE, "0")
        .secret(token_name, "example-token-value");
    let shown = format!("{session:?}");
    assert!(!shown.contains("example-token-value"));
    println!("{shown}");
}
// doc-end

#[test]
fn the_example_keeps_the_secret_out_of_debug() {
    main();
}
