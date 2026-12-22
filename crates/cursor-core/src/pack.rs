//! Finds cursor packs in a folder and tells which file plays which role.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use crate::inf::{self, Inf};
use crate::role::Role;

/// Folders inside folders are searched this deep.
const MAX_DEPTH: usize = 6;

/// A pack found in a folder, not installed yet.
#[derive(Clone, Debug, PartialEq)]
pub struct FoundPack {
    pub name: String,
    pub dir: PathBuf,
    pub files: BTreeMap<Role, PathBuf>,
    /// Cursor files without a role.
    pub unmatched: Vec<PathBuf>,
}

/// The packs in `root` and its folders: each folder that holds cursor files, one of them for the arrow.
pub fn discover(root: &Path) -> io::Result<Vec<FoundPack>> {
    let mut out = Vec::new();
    visit(root, 0, &mut out)?;
    Ok(out)
}

/// The pack to propose when an archive has one per size: the regular size, else the first.
pub fn preferred(packs: &[FoundPack]) -> Option<usize> {
    let regular = |p: &FoundPack| {
        let folder = p
            .dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        folder.split(|c: char| !c.is_alphanumeric()).any(|w| w == "regular")
    };
    packs.iter().position(regular).or((!packs.is_empty()).then_some(0))
}

fn visit(dir: &Path, depth: usize, out: &mut Vec<FoundPack>) -> io::Result<()> {
    let (mut folders, mut cursors, mut infs) = (Vec::new(), Vec::new(), Vec::new());
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let (path, kind) = (entry.path(), entry.file_type()?);
        if kind.is_dir() {
            folders.push(path);
        } else if kind.is_file() {
            match path
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .as_deref()
            {
                Some("cur" | "ani") => cursors.push(path),
                Some("inf") => infs.push(path),
                _ => {}
            }
        }
    }
    for list in [&mut folders, &mut cursors, &mut infs] {
        list.sort();
    }
    let inf = match infs.first() {
        Some(p) if std::fs::metadata(p)?.len() <= inf::MAX_FILE => inf::parse(&inf::decode(&std::fs::read(p)?)),
        _ => Inf::default(),
    };
    out.extend(assign(dir, cursors, inf));
    if depth < MAX_DEPTH {
        for f in folders {
            visit(&f, depth + 1, out)?;
        }
    }
    Ok(())
}

/// Gives each role its file: what the `.inf` declares, then the files' names, then the scheme line's order.
fn assign(dir: &Path, cursors: Vec<PathBuf>, inf: Inf) -> Option<FoundPack> {
    let name_of = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let find = |name: &str| {
        cursors
            .iter()
            .find(|p| name_of(p).to_lowercase() == name.to_lowercase())
            .cloned()
    };

    let mut files: BTreeMap<Role, PathBuf> = BTreeMap::new();
    for (role, name) in &inf.declared {
        if let Some(p) = find(name) {
            files.insert(*role, p);
        }
    }
    for p in &cursors {
        if let Some(role) = Role::from_file_name(&name_of(p)) {
            files.entry(role).or_insert_with(|| p.clone());
        }
    }
    for (role, name) in Role::ALL.into_iter().zip(&inf.positional) {
        if let Some(p) = find(name)
            && !files.values().any(|used| *used == p)
        {
            files.entry(role).or_insert(p);
        }
    }
    if !files.contains_key(&Role::Arrow) {
        return None;
    }
    let unmatched = cursors
        .iter()
        .filter(|p| !files.values().any(|used| used == *p))
        .cloned()
        .collect();
    Some(FoundPack {
        name: inf.name.unwrap_or_else(|| name_of(dir)),
        dir: dir.to_owned(),
        files,
        unmatched,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(files: &str, inf: Option<&[u8]>) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for f in files.lines() {
            fs::write(d.path().join(f), b"").unwrap();
        }
        if let Some(i) = inf {
            fs::write(d.path().join("install.inf"), i).unwrap();
        }
        d
    }

    fn only(d: &tempfile::TempDir) -> FoundPack {
        let mut v = discover(d.path()).unwrap();
        assert_eq!(v.len(), 1);
        v.remove(0)
    }

    fn file(p: &FoundPack, r: Role) -> &str {
        p.files[&r].file_name().unwrap().to_str().unwrap()
    }

    macro_rules! fixture {
        ($n:literal) => {
            folder(
                include_str!(concat!("../tests/fixtures/", $n, ".files.txt")),
                Some(include_bytes!(concat!("../tests/fixtures/", $n, ".inf"))),
            )
        };
    }

    #[test]
    fn incomplete_inf_is_completed_by_file_names() {
        for d in [fixture!("breezex"), fixture!("macos"), fixture!("fuchsia")] {
            let raw = fs::read(d.path().join("install.inf")).unwrap();
            assert!(!inf::parse(&inf::decode(&raw)).declared.contains_key(&Role::No));
            let p = only(&d);
            assert_eq!(p.files.len(), 17, "{}", p.name);
            assert_eq!(file(&p, Role::No), "Unavailiable.cur");
            assert_eq!(file(&p, Role::SizeNWSE), "Dng1.cur");
            assert_eq!(file(&p, Role::SizeNESW), "Dng2.cur");
            assert_eq!(file(&p, Role::SizeNS), "Vert.cur");
        }
    }

    #[test]
    fn google_and_nordzy_have_fifteen_roles() {
        for d in [fixture!("google"), fixture!("nordzy")] {
            let p = only(&d);
            let missing: Vec<_> = Role::ALL.into_iter().filter(|r| !p.files.contains_key(r)).collect();
            assert_eq!(missing, [Role::Pin, Role::Person], "{}", p.name);
        }
    }

    #[test]
    fn declared_role_beats_file_name() {
        let inf = b"[R]\nHKCU,\"Control Panel\\Cursors\",Arrow,,\"link.cur\"";
        let d = folder("Link.cur\nPointer.cur", Some(inf));
        assert_eq!(file(&only(&d), Role::Arrow), "Link.cur");
    }

    #[test]
    fn position_names_files_with_unknown_names() {
        let inf = b"[R]\nHKCU,\"Control Panel\\Cursors\\Schemes\",\"Odd\",,\"%10%\\x\\one.cur,%10%\\x\\two.cur\"";
        let p = only(&folder("one.cur\ntwo.cur\nthree.cur", Some(inf)));
        assert_eq!(
            (p.name.as_str(), file(&p, Role::Arrow), file(&p, Role::Help)),
            ("Odd", "one.cur", "two.cur")
        );
        assert_eq!(p.unmatched.len(), 1);
    }

    #[test]
    fn folder_without_inf() {
        let d = folder(
            "alternate.cur\nbeam.cur\nbusy.ani\ndgn1.cur\ndgn2.cur\nhandwriting.cur\nhelp.cur\nhorz.cur\nlink.cur\nmove.cur\nperson.cur\npin.cur\npointer.cur\nprecision.cur\nunavailable.cur\nvert.cur\nworking.ani",
            None,
        );
        let p = only(&d);
        assert_eq!(p.files.len(), 17);
        assert_eq!(p.name, d.path().file_name().unwrap().to_str().unwrap());
    }

    #[test]
    fn regular_size_is_preferred() {
        let d = tempfile::tempdir().unwrap();
        for n in [
            "A-Extra-Large-Windows",
            "A-Large-Windows",
            "A-Regular-Windows",
            "A-Small-Windows",
        ] {
            fs::create_dir(d.path().join(n)).unwrap();
            fs::write(d.path().join(n).join("Pointer.cur"), b"").unwrap();
        }
        let v = discover(d.path()).unwrap();
        assert_eq!(v.len(), 4);
        assert_eq!(v[preferred(&v).unwrap()].name, "A-Regular-Windows");
        assert_eq!(preferred(&[]), None);
    }

    #[test]
    fn folder_without_arrow_is_not_a_pack() {
        assert!(discover(folder("Link.cur", None).path()).unwrap().is_empty());
    }
}
