use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"))
        .join("Cargo.toml");
    let contents = fs::read_to_string(&manifest).expect("read Hermes Native Cargo.toml");
    let dependency = contents
        .lines()
        .find(|line| line.trim_start().starts_with("doofusdock-core ="))
        .expect("doofusdock-core dependency pin is declared");
    let revision = dependency
        .split("rev = ")
        .nth(1)
        .and_then(|value| value.trim().strip_prefix('"'))
        .and_then(|value| value.split('"').next())
        .expect("doofusdock-core dependency has a quoted rev");
    assert!(
        revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit()),
        "DoofusDock revision must be a full 40-character commit SHA"
    );
    println!("cargo:rustc-env=HERMES_NATIVE_DOOFUSDOCK_SHA={revision}");
}
