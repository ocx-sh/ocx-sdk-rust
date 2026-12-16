//! Builds, pushes and pulls a tiny package against the local registry, through `new` and the `with_` setters.

use ocx_sdk::env;
use ocx_sdk::session::Session;
use ocx_sdk::{Ocx, PackageCreateArgs, PackagePullArgs, PackagePushArgs};

use crate::{Expect, binary, expectation, registry};

#[test]
fn a_package_round_trips_through_the_registry() {
    if expectation() != Expect::Accept {
        eprintln!("skipped: this binding is expected to be refused");
        return;
    }
    let work = tempfile::tempdir().expect("a temp dir");
    let home = work.path().join("ocx-home");
    std::fs::create_dir(&home).expect("the isolated OCX_HOME");
    let registry = registry();
    let ocx = Session::new()
        .var(env::OCX_HOME, &home)
        .var(env::OCX_INSECURE_REGISTRIES, &registry)
        .apply(Ocx::new(binary()).expect("the binding's binary exists"));

    let content = work.path().join("content");
    std::fs::create_dir_all(content.join("share")).expect("the content tree");
    std::fs::write(content.join("share/hello.txt"), "hello from the sdk\n").expect("a content file");
    let metadata = work.path().join("metadata.json");
    std::fs::write(&metadata, r#"{"type":"bundle","version":1}"#).expect("the metadata");

    let identifier = format!("{registry}/sdk-roundtrip:1.0.0");
    let bundle = work.path().join("bundle.tar.gz");
    ocx.package_create(
        &PackageCreateArgs::new(&content)
            .with_identifier(&identifier)
            .with_platform("any")
            .with_output(&bundle)
            .with_metadata(&metadata),
    )
    .expect("the bundle is created");

    let pushed = ocx
        .package_push(
            &PackagePushArgs::new()
                .with_identifier(&identifier)
                .with_platform("any")
                .with_metadata(work.path().join("bundle-metadata.json"))
                .with_layers([bundle.to_string_lossy().into_owned()]),
        )
        .expect("the push runs");
    assert!(matches!(pushed, ocx_sdk::Outcome::Success(_)), "{pushed:?}");

    let pulled = ocx
        .package_pull(&PackagePullArgs::new([identifier.as_str()]).with_platform("any"))
        .expect("the pull runs");
    let item = pulled.items.first().expect("one pulled package");
    let file = std::path::Path::new(&item.path).join("content/share/hello.txt");
    assert_eq!(
        std::fs::read_to_string(&file).expect("the pulled file"),
        "hello from the sdk\n"
    );
}
