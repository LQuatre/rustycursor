//! Embeds the icon, the version, which comes from the crate, and the pictures of the listed packs.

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
    previews(&out);
}

/// `previews/<id>.png` as `BUILT_IN: &[(id, bytes)]`.
fn previews(out: &std::path::Path) {
    let folder = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../previews");
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
    files.retain(|p| p.extension().is_some_and(|e| e == "png"));
    files.sort();
    let line = |p: &PathBuf| {
        let id = p.file_stem().unwrap().to_str().unwrap();
        format!("    ({id:?}, include_bytes!({:?})),\n", p.to_str().unwrap())
    };
    let lines: String = files.iter().map(line).collect();
    std::fs::write(
        out.join("previews.rs"),
        format!("static BUILT_IN: &[(&str, &[u8])] = &[\n{lines}];\n"),
    )
    .unwrap();
}
