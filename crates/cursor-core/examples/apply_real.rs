//! Puts packs in use on this PC for a moment, compares what Windows shows with the packs' files, and puts the user's
//! cursors back. The first state is also written to a file.
//! usage: cargo run --example apply_real -- BACKUP_FILE FILE...

use std::path::PathBuf;
use std::time::Duration;

use cursor_core::registry::{CursorKey, Snapshot};
use cursor_core::{library::Library, pack, render, role::Role};

/// Puts the cursors back whatever happens.
struct Back(CursorKey, Snapshot);

impl Drop for Back {
    fn drop(&mut self) {
        match self.0.restore(&self.1) {
            Ok(()) => println!("restored"),
            Err(e) => println!("NOT RESTORED: {e:?}"),
        }
    }
}

fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let backup = args.next().expect("a file for the backup");
    let key = CursorKey::real();
    let before = key.snapshot().expect("the cursor settings");
    std::fs::write(backup, serde_json::to_vec_pretty(&before).unwrap()).expect("the backup is written");
    let _back = Back(key.clone(), before);

    let root = std::env::temp_dir().join(format!("apply-real-{}", std::process::id()));
    let lib = Library::open(root.clone(), key.clone()).expect("a temporary folder");
    for path in args {
        let found = lib.inspect(&path).expect("a pack");
        let pack = lib
            .import(&found[pack::preferred(&found).unwrap_or(0)])
            .expect("an import");
        lib.apply(&pack.id).expect("applied");
        std::thread::sleep(Duration::from_secs(3));
        let differs = |r: &&Role| {
            let file = pack.files.get(r).and_then(|p| render::render_file(p, 32));
            file.is_some() && render::render_in_use(**r) != file
        };
        let wrong: Vec<_> = Role::ALL.iter().filter(differs).collect();
        println!(
            "{}: {} files, different {wrong:?}, active {}",
            pack.name,
            pack.files.len(),
            lib.active().is_some()
        );
        lib.remove(&pack.id).expect("removed");
    }
    let _ = std::fs::remove_dir_all(root);
}
