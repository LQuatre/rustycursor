//! Imports zips or folders into a throwaway library and prints what was recognised.
//! usage: cargo run --example try_pack -- FILE...

use cursor_core::{library::Library, pack, registry::CursorKey, role::Role};

fn main() {
    let root = std::env::temp_dir().join(format!("try-pack-{}", std::process::id()));
    let lib = Library::open(root.clone(), CursorKey::at(r"Software\rustycursor-unused")).expect("a temporary folder");
    for arg in std::env::args_os().skip(1) {
        let path = std::path::PathBuf::from(arg);
        let result = lib.inspect(&path).and_then(|found| {
            let pack = &found[pack::preferred(&found).unwrap_or(0)];
            lib.import(pack).map(|p| (found.len(), p))
        });
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        match result {
            Ok((n, p)) => {
                let missing: Vec<_> = Role::ALL.iter().filter(|r| !p.files.contains_key(r)).collect();
                println!(
                    "{file}: {n} packs, took {:?}, {} roles, missing {missing:?}",
                    p.name,
                    p.files.len()
                );
            }
            Err(e) => println!("{file}: ERROR {e:?}"),
        }
    }
    let _ = std::fs::remove_dir_all(root);
}
