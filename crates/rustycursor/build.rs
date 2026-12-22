//! Embeds the icon and the version, which comes from the crate.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=rustycursor.rc");
    println!("cargo:rerun-if-changed=../../assets/rustycursor.ico");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    std::fs::create_dir_all(out.join("assets")).unwrap();
    std::fs::copy("../../assets/rustycursor.ico", out.join("assets/rustycursor.ico")).unwrap();
    let text = std::fs::read_to_string("rustycursor.rc").unwrap();
    let text = text
        .replace("0,1,0,0", &format!("{},0", version.replace('.', ",")))
        .replace("0.1.0", &version);
    std::fs::write(out.join("rustycursor.rc"), text).unwrap();
    embed_resource::compile(out.join("rustycursor.rc"), embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
