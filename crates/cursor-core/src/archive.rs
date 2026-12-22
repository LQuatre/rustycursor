//! Unpacks a downloaded or dropped zip: only cursor files and the `.inf`, and only below the target folder.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use zip::ZipArchive;
use zip::result::ZipError;

/// More than this unpacked is no cursor pack.
pub const MAX_UNPACKED: u64 = 200 * 1024 * 1024;

/// The largest pack listed has far fewer files.
const MAX_ENTRIES: usize = 5000;

#[derive(Debug)]
pub enum ArchiveError {
    /// An entry that would land outside the target folder.
    UnsafePath(String),
    TooLarge,
    Io(io::Error),
    /// Not a zip, or a damaged one.
    Invalid(String),
}

impl From<io::Error> for ArchiveError {
    fn from(e: io::Error) -> Self {
        ArchiveError::Io(e)
    }
}

impl From<ZipError> for ArchiveError {
    fn from(e: ZipError) -> Self {
        match e {
            ZipError::Io(e) => ArchiveError::Io(e),
            e => ArchiveError::Invalid(e.to_string()),
        }
    }
}

/// Unpacks the `.cur`, `.ani` and `.inf` files of `zip` into `dest`. After an error `dest` may hold a part of them.
pub fn extract(zip: &Path, dest: &Path) -> Result<(), ArchiveError> {
    extract_within(zip, dest, MAX_UNPACKED)
}

fn extract_within(zip: &Path, dest: &Path, max: u64) -> Result<(), ArchiveError> {
    let mut archive = ZipArchive::new(File::open(zip)?)?;
    if archive.len() > MAX_ENTRIES {
        return Err(ArchiveError::TooLarge);
    }
    // every name is checked before the first file is written
    let mut wanted = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let path = safe_path(&entry.name()?)?;
        if entry.is_file() && is_wanted(&path) {
            wanted.push((i, dest.join(path)));
        }
    }
    let mut left = max;
    for (i, target) in wanted {
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // the sizes in the zip's headers are not trusted: what comes out is counted
        let copied = io::copy(&mut archive.by_index(i)?.take(left + 1), &mut File::create(&target)?)?;
        left = left.checked_sub(copied).ok_or(ArchiveError::TooLarge)?;
    }
    Ok(())
}

fn safe_path(name: &str) -> Result<PathBuf, ArchiveError> {
    let unsafe_path = || ArchiveError::UnsafePath(name.to_owned());
    if name.starts_with(['/', '\\']) || name.contains([':', '\0']) {
        return Err(unsafe_path());
    }
    let mut out = PathBuf::new();
    for part in name.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => return Err(unsafe_path()),
            p => out.push(p),
        }
    }
    Ok(out)
}

fn is_wanted(path: &Path) -> bool {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    matches!(ext.as_str(), "cur" | "ani" | "inf")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn zip_of(files: &[(&str, &[u8])]) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("p.zip");
        let mut z = zip::ZipWriter::new(File::create(&path).unwrap());
        for (n, data) in files {
            z.start_file(*n, SimpleFileOptions::default()).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
        let out = d.path().join("out");
        (d, path, out)
    }

    fn names(dir: &Path) -> Vec<String> {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut v: Vec<_> = rd.map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }

    #[test]
    fn only_cursor_files_come_out() {
        let (_d, z, out) = zip_of(&[
            ("P/a.cur", b"1"),
            ("P/b.ANI", b"2"),
            ("P/install.inf", b"3"),
            ("P/uninstall.bat", b"4"),
            ("P/x.exe", b"5"),
            ("P/x.txt", b"6"),
        ]);
        extract(&z, &out).unwrap();
        assert_eq!(names(&out.join("P")), ["a.cur", "b.ANI", "install.inf"]);
    }

    #[test]
    fn parent_and_absolute_paths_are_refused() {
        for bad in [
            "../a.cur",
            "x/../../a.cur",
            "..\\a.cur",
            "C:/a.cur",
            "/a.cur",
            "a.cur:stream.cur",
        ] {
            let (d, z, out) = zip_of(&[("good.cur", b"1"), (bad, b"2")]);
            assert!(matches!(extract(&z, &out), Err(ArchiveError::UnsafePath(_))), "{bad}");
            assert!(names(&out).is_empty(), "{bad}");
            assert_eq!(names(d.path()), ["p.zip"], "{bad}");
        }
    }

    #[test]
    fn real_size_counts() {
        let (_d, z, out) = zip_of(&[("a.cur", &[0; 600]), ("b.cur", &[0; 600])]);
        assert!(matches!(extract_within(&z, &out, 1000), Err(ArchiveError::TooLarge)));
        extract_within(&z, &out, 1200).unwrap();
        assert_eq!(MAX_UNPACKED, 200 * 1024 * 1024);
    }

    #[test]
    fn accents_in_folder_names_survive() {
        let (_d, z, out) = zip_of(&[("Thème/Flèche.cur", b"1")]);
        extract(&z, &out).unwrap();
        assert_eq!(names(&out.join("Thème")), ["Flèche.cur"]);
    }

    #[test]
    fn something_else_is_invalid() {
        let d = tempfile::tempdir().unwrap();
        let z = d.path().join("p.zip");
        std::fs::write(&z, b"Rar!").unwrap();
        assert!(matches!(
            extract(&z, &d.path().join("out")),
            Err(ArchiveError::Invalid(_))
        ));
    }

    #[test]
    fn too_many_entries_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for i in 0..=MAX_ENTRIES {
            z.start_file(format!("{i}.cur"), zip::write::SimpleFileOptions::default())
                .unwrap();
        }
        let path = dir.path().join("many.zip");
        std::fs::write(&path, z.finish().unwrap().into_inner()).unwrap();
        let to = dir.path().join("to");
        assert!(matches!(extract(&path, &to), Err(ArchiveError::TooLarge)));
        assert!(!to.exists());
    }
}
