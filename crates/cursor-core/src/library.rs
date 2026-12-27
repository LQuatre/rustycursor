//! The packs installed on this PC, the backup of the user's own cursors, and the settings.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows::Win32::UI::WindowsAndMessaging::{DestroyCursor, LoadCursorFromFileW};
use windows::core::HSTRING;

use crate::archive::{self, ArchiveError};
use crate::catalog::{Family, Variant};
use crate::download::{self, DownloadError};
use crate::pack::{self, FoundPack};
use crate::registry::{CursorKey, RegError, Scheme, Snapshot, Source};
use crate::role::Role;

#[derive(Debug)]
pub enum LibError {
    Download(DownloadError),
    Archive(ArchiveError),
    Registry(RegError),
    Io(io::Error),
    /// The zip or folder has no cursor pack in it.
    NoPack,
    /// Windows does not read this file as a cursor.
    BadCursor(String),
    NotFound(String),
}

macro_rules! from {
    ($($error:ty => $variant:ident),*) => {
        $(impl From<$error> for LibError {
            fn from(e: $error) -> Self {
                LibError::$variant(e)
            }
        })*
    };
}
from!(DownloadError => Download, ArchiveError => Archive, RegError => Registry, io::Error => Io);

/// Who made a pack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Credit {
    pub author: String,
    pub license: String,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub files: BTreeMap<Role, PathBuf>,
    /// `None` for a pack the user imported.
    pub origin: Option<Credit>,
}

/// `pack.json` in a pack's folder. Files are names in that folder.
#[derive(Serialize, Deserialize)]
struct Record {
    name: String,
    files: BTreeMap<Role, String>,
    origin: Option<Credit>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub follow_theme: bool,
    /// The ids of the packs for Windows' light and dark theme.
    pub light: Option<String>,
    pub dark: Option<String>,
}

/// `<root>\packs\<id>`, the backups and `<root>\settings.json`.
#[derive(Clone, Debug)]
pub struct Library {
    root: PathBuf,
    key: CursorKey,
}

const RECORD: &str = "pack.json";
/// The user's cursors before the first use, those they chose later, and what we wrote last.
const FIRST: &str = "backup.json";
const LATER: &str = "backup-later.json";
const OURS: &str = "last-applied.json";
/// What unfinished work is kept under, so that it never looks like a pack.
const UNFINISHED: &str = ".tmp-";

impl Library {
    /// `%LOCALAPPDATA%\rustycursor`, outside the add-on's own folder: an update of the add-on empties that one.
    pub fn default_root() -> PathBuf {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("rustycursor")
    }

    /// The library beside a window that may be at work: unlike [`Library::open`] it changes nothing.
    pub fn attach(root: PathBuf, key: CursorKey) -> Library {
        Library { root, key }
    }

    /// Makes the folders and clears unfinished work.
    pub fn open(root: PathBuf, key: CursorKey) -> io::Result<Library> {
        let lib = Library::attach(root, key);
        std::fs::create_dir_all(lib.packs())?;
        for entry in std::fs::read_dir(lib.packs())?.flatten() {
            if entry.file_name().to_string_lossy().starts_with(UNFINISHED) {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
        Ok(lib)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn key(&self) -> &CursorKey {
        &self.key
    }

    fn packs(&self) -> PathBuf {
        self.root.join("packs")
    }

    /// The installed packs, by name.
    pub fn list(&self) -> Vec<Installed> {
        let Ok(rd) = std::fs::read_dir(self.packs()) else {
            return Vec::new();
        };
        let ids = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned());
        let mut out: Vec<_> = ids.filter_map(|id| self.get(&id).ok()).collect();
        out.sort_by_key(|p| (p.name.to_lowercase(), p.id.clone()));
        out
    }

    fn get(&self, id: &str) -> Result<Installed, LibError> {
        let missing = || LibError::NotFound(id.to_owned());
        // (an id is a folder's name, never a path)
        if id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(missing());
        }
        let dir = self.packs().join(id);
        let bytes = std::fs::read(dir.join(RECORD)).map_err(|_| missing())?;
        let record: Record = serde_json::from_slice(&bytes).map_err(|_| missing())?;
        let files = record.files.into_iter().map(|(r, f)| (r, dir.join(f))).collect();
        Ok(Installed {
            id: id.to_owned(),
            name: record.name,
            files,
            origin: record.origin,
        })
    }

    /// The pack in use, if it is one of ours.
    pub fn active(&self) -> Option<String> {
        let snapshot = self.key.snapshot().ok()?;
        let arrow = snapshot.text(Role::Arrow.reg_name())?.to_lowercase();
        self.list()
            .into_iter()
            .find(|p| p.files[&Role::Arrow].to_string_lossy().to_lowercase() == arrow)
            .map(|p| p.id)
    }

    /// Downloads and unpacks a listed pack. Nothing is left after an error.
    pub fn install(&self, family: &Family, variant: &Variant, progress: &dyn Fn(u64)) -> Result<Installed, LibError> {
        let work = Work::new(self.packs().join(format!("{UNFINISHED}get-{}", variant.id)))?;
        let (zip, unpacked) = (work.0.join("pack.zip"), work.0.join("unpacked"));
        download::fetch(&variant.url, &zip, &variant.sha256, variant.size, progress)?;
        archive::extract(&zip, &unpacked)?;
        let mut found = pack::discover(&unpacked)?;
        let found = found.swap_remove(pack::preferred(&found).ok_or(LibError::NoPack)?);
        let name = if variant.name == "Default" {
            family.name.clone()
        } else {
            format!("{} {}", family.name, variant.name)
        };
        let credit = Credit {
            author: family.author.clone(),
            license: family.license.clone(),
            source: family.source.clone(),
        };
        self.keep(&variant.id, name, &found.files, Some(credit))
    }

    /// The packs in a zip or a folder. What a zip holds stays unpacked until the next call, for [`Library::import`].
    pub fn inspect(&self, path: &Path) -> Result<Vec<FoundPack>, LibError> {
        let found = if path.is_dir() {
            pack::discover(path)?
        } else {
            let to = self.packs().join(format!("{UNFINISHED}inspect"));
            let _ = std::fs::remove_dir_all(&to);
            if let Err(e) = archive::extract(path, &to) {
                let _ = std::fs::remove_dir_all(&to);
                return Err(e.into());
            }
            let mut found = pack::discover(&to)?;
            // a pack at the top of a zip has no folder of its own to be named after
            let unnamed = |p: &&mut FoundPack| p.dir == to && to.file_name().is_some_and(|ours| *ours == *p.name);
            if let (Some(p), Some(zip)) = (found.iter_mut().find(unnamed), path.file_stem()) {
                p.name = zip.to_string_lossy().into_owned();
            }
            found
        };
        if found.is_empty() {
            Err(LibError::NoPack)
        } else {
            Ok(found)
        }
    }

    pub fn import(&self, found: &FoundPack) -> Result<Installed, LibError> {
        let plain: String = found
            .name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let words: Vec<_> = plain.split('-').filter(|w| !w.is_empty()).collect();
        let base: String = format!(
            "imported-{}",
            if words.is_empty() {
                "pack".into()
            } else {
                words.join("-")
            }
        );
        let base: String = base.chars().take(60).collect();
        let taken: Vec<_> = self.list().into_iter().map(|p| p.name).collect();
        let free = |n: &usize| {
            let (id, name) = numbered(&base, &found.name, *n);
            !self.packs().join(id).exists() && !taken.contains(&name)
        };
        let n = (1..).find(free).expect("a free number exists");
        let (id, name) = numbered(&base, &found.name, n);
        self.keep(&id, name, &found.files, None)
    }

    /// Copies checked cursor files to a pack's folder, which appears whole or not at all.
    fn keep(
        &self,
        id: &str,
        name: String,
        files: &BTreeMap<Role, PathBuf>,
        origin: Option<Credit>,
    ) -> Result<Installed, LibError> {
        if !files.contains_key(&Role::Arrow) {
            return Err(LibError::NoPack);
        }
        let work = Work::new(self.packs().join(format!("{UNFINISHED}keep-{id}")))?;
        let mut names = BTreeMap::new();
        for (role, from) in files {
            let ext = from
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            let file = format!("{}.{ext}", role.reg_name());
            let to = work.0.join(&file);
            std::fs::copy(from, &to)?;
            if !loads(&to) {
                return Err(LibError::BadCursor(
                    from.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                ));
            }
            names.insert(*role, file);
        }
        let record = Record {
            name,
            files: names,
            origin,
        };
        std::fs::write(
            work.0.join(RECORD),
            serde_json::to_vec_pretty(&record).map_err(io::Error::from)?,
        )?;
        let target = self.packs().join(id);
        if target.exists() {
            std::fs::remove_dir_all(&target)?;
        }
        std::fs::rename(&work.0, &target)?;
        self.get(id)
    }

    pub fn apply(&self, id: &str) -> Result<(), LibError> {
        let pack = self.get(id)?;
        self.back_up()?;
        self.key.apply(&pack.name, &pack.files, Source::Pack)?;
        self.note_ours();
        Ok(())
    }

    /// Puts a scheme in use that Windows already lists.
    pub fn apply_scheme(&self, scheme: &Scheme) -> Result<(), LibError> {
        self.back_up()?;
        let source = if scheme.system {
            Source::SystemScheme
        } else {
            Source::UserScheme
        };
        self.key.apply(&scheme.name, &scheme.files, source)?;
        self.note_ours();
        Ok(())
    }

    pub fn windows_default(&self) -> Result<(), LibError> {
        self.back_up()?;
        self.key.windows_default()?;
        self.note_ours();
        Ok(())
    }

    /// Puts back the last cursors the user chose without us. Without a use there is nothing to do.
    pub fn restore_original(&self) -> Result<(), LibError> {
        let bytes = match std::fs::read(self.root.join(LATER)).or_else(|_| std::fs::read(self.root.join(FIRST))) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            r => r?,
        };
        let snapshot: Snapshot = serde_json::from_slice(&bytes).map_err(io::Error::from)?;
        self.key.restore(&snapshot)?;
        self.note_ours();
        Ok(())
    }

    /// Keeps the user's own cursors before a change: the first ones for ever, and the latest they chose since.
    fn back_up(&self) -> Result<(), LibError> {
        let now = self.key.snapshot()?;
        if !self.root.join(FIRST).exists() {
            return Ok(self.save_snapshot(FIRST, &now)?);
        }
        let known = |file| self.read_snapshot(file).as_ref() == Some(&now);
        // (what we wrote ourselves is not the user's choice)
        if uses(&now, &self.packs()) || known(OURS) || known(FIRST) || known(LATER) {
            return Ok(());
        }
        Ok(self.save_snapshot(LATER, &now)?)
    }

    /// Remembers what is in use after a change of ours. Without it the next backup only keeps more than it has to.
    fn note_ours(&self) {
        if let Ok(now) = self.key.snapshot() {
            let _ = self.save_snapshot(OURS, &now);
        }
    }

    fn read_snapshot(&self, file: &str) -> Option<Snapshot> {
        serde_json::from_slice(&std::fs::read(self.root.join(file)).ok()?).ok()
    }

    fn save_snapshot(&self, file: &str, snapshot: &Snapshot) -> io::Result<()> {
        // (written whole under another name first: half a backup would be worse than none)
        let part = self.root.join(format!("{file}.part"));
        std::fs::write(&part, serde_json::to_vec_pretty(snapshot)?)?;
        std::fs::rename(&part, self.root.join(file))
    }

    pub fn remove(&self, id: &str) -> Result<(), LibError> {
        self.get(id)?;
        let dir = self.packs().join(id);
        // (one role is enough: its file is about to go)
        if uses(&self.key.snapshot()?, &dir) {
            self.restore_original()?;
        }
        self.key.remove_schemes_of(&dir)?;
        std::fs::remove_dir_all(dir)?;
        let mut settings = self.settings();
        for choice in [&mut settings.light, &mut settings.dark] {
            choice.take_if(|c| c == id);
        }
        if settings != self.settings() {
            self.save_settings(&settings)?;
        }
        Ok(())
    }

    /// Turns the switching with the theme off. Says whether it was on.
    pub fn stop_following(&self) -> io::Result<bool> {
        let mut settings = self.settings();
        let was = std::mem::take(&mut settings.follow_theme);
        if was {
            self.save_settings(&settings)?;
        }
        Ok(was)
    }

    /// The settings; a file that is missing or cannot be read means the default ones.
    pub fn settings(&self) -> Settings {
        let bytes = std::fs::read(self.root.join("settings.json")).unwrap_or_default();
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) -> io::Result<()> {
        std::fs::write(self.root.join("settings.json"), serde_json::to_vec_pretty(settings)?)
    }
}

fn numbered(id: &str, name: &str, n: usize) -> (String, String) {
    if n == 1 {
        (id.to_owned(), name.to_owned())
    } else {
        (format!("{id}-{n}"), format!("{name} ({n})"))
    }
}

/// Whether a role's file is in `dir`.
fn uses(now: &Snapshot, dir: &Path) -> bool {
    let dir = dir.to_string_lossy().to_lowercase();
    let files = Role::ALL.into_iter().filter_map(|r| now.text(r.reg_name()));
    files
        .into_iter()
        .any(|f| Path::new(&f.to_lowercase()).starts_with(&dir))
}

fn loads(cursor: &Path) -> bool {
    // SAFETY: the path is a valid string, and the cursor made from it is ours to destroy.
    unsafe {
        LoadCursorFromFileW(&HSTRING::from(cursor))
            .map(|c| DestroyCursor(c))
            .is_ok()
    }
}

/// A folder for unfinished work, gone when the work ends.
struct Work(PathBuf);

impl Work {
    fn new(path: PathBuf) -> io::Result<Work> {
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path)?;
        Ok(Work(path))
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::tests::TestKey;
    use std::io::Write;

    /// A 32 x 32 cursor Windows accepts.
    fn cursor() -> Vec<u8> {
        let (header, pixels, mask) = (40u32, 32 * 32 * 4u32, 32 * 4u32);
        let mut v = vec![0, 0, 2, 0, 1, 0, 32, 32, 0, 0, 0, 0, 0, 0];
        v.extend((header + pixels + mask).to_le_bytes());
        v.extend(22u32.to_le_bytes());
        for n in [header, 32, 64, 1 | (32 << 16), 0, pixels, 0, 0, 0, 0] {
            v.extend(n.to_le_bytes());
        }
        v.resize(v.len() + pixels as usize, 0xFF);
        v.resize(v.len() + mask as usize, 0);
        v
    }

    struct Setup {
        dir: tempfile::TempDir,
        key: TestKey,
        lib: Library,
    }

    fn setup() -> Setup {
        let (dir, key) = (tempfile::tempdir().unwrap(), TestKey::new());
        let lib = Library::open(dir.path().join("data"), key.0.clone()).unwrap();
        Setup { dir, key, lib }
    }

    impl Setup {
        fn found(&self, name: &str) -> FoundPack {
            let dir = self.dir.path().join(name);
            std::fs::create_dir_all(&dir).unwrap();
            for f in ["Pointer.cur", "Link.cur"] {
                std::fs::write(dir.join(f), cursor()).unwrap();
            }
            self.lib.inspect(&dir).unwrap().remove(0)
        }

        fn packs_folder(&self) -> Vec<String> {
            let rd = std::fs::read_dir(self.dir.path().join("data").join("packs")).unwrap();
            rd.map(|e| e.unwrap().file_name().into_string().unwrap()).collect()
        }
    }

    fn zip() -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for size in ["Large", "Regular"] {
            z.start_file(
                format!("T-{size}-Windows/Pointer.cur"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            z.write_all(&cursor()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn a_zip_without_a_folder_is_named_after_the_zip() {
        let s = setup();
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        z.start_file("Pointer.cur", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(&cursor()).unwrap();
        let path = s.dir.path().join("Neon v2.1.zip");
        std::fs::write(&path, z.finish().unwrap().into_inner()).unwrap();
        let found = s.lib.inspect(&path).unwrap();
        assert_eq!(found[0].name, "Neon v2.1");
        assert_eq!(s.lib.import(&found[0]).unwrap().name, "Neon v2.1");
    }

    fn listed(zip: &[u8], sha256: Option<&str>) -> (Family, Variant) {
        use sha2::Digest;
        let sha: String = sha2::Sha256::digest(zip).iter().map(|b| format!("{b:02x}")).collect();
        let mut family = crate::catalog::Catalog::built_in().families.remove(0);
        let mut variant = family.variants.remove(4);
        variant.url = crate::download::tests::serve(zip.to_vec());
        variant.sha256 = sha256.map_or(sha, str::to_owned);
        variant.size = zip.len() as u64;
        (family, variant)
    }

    #[test]
    fn a_listed_pack_is_installed_with_its_credit() {
        let s = setup();
        let (f, v) = listed(&zip(), None);
        let p = s.lib.install(&f, &v, &|_| {}).unwrap();
        assert_eq!(
            (p.id.as_str(), p.name.as_str()),
            ("bibata-modern-ice", "Bibata Modern Ice")
        );
        let credit = p.origin.clone().unwrap();
        assert_eq!((credit.author.as_str(), credit.license.as_str()), ("ful1e5", "GPL-3.0"));
        assert_eq!(s.lib.list(), [p]);
        assert_eq!(s.packs_folder(), ["bibata-modern-ice"]);
        assert_eq!(s.lib.active(), None);
        s.lib.apply("bibata-modern-ice").unwrap();
        assert_eq!(s.lib.active().as_deref(), Some("bibata-modern-ice"));
    }

    #[test]
    fn failed_install_leaves_nothing() {
        let s = setup();
        let before = s.key.dump();
        let (f, v) = listed(&zip(), Some(&"0".repeat(64)));
        assert!(matches!(s.lib.install(&f, &v, &|_| {}), Err(LibError::Download(_))));
        let (f, v) = listed(b"not a zip", None);
        assert!(matches!(s.lib.install(&f, &v, &|_| {}), Err(LibError::Archive(_))));
        assert!(s.packs_folder().is_empty());
        assert_eq!(s.key.dump(), before);
    }

    #[test]
    fn a_file_that_is_no_cursor_is_refused() {
        let s = setup();
        let p = s.found("Bad");
        std::fs::write(&p.files[&Role::Hand], b"MZ").unwrap();
        assert!(matches!(s.lib.import(&p), Err(LibError::BadCursor(n)) if n == "Link.cur"));
        assert!(s.packs_folder().is_empty());
    }

    #[test]
    fn a_write_error_leaves_nothing() {
        let s = setup();
        let mut p = s.found("Half");
        p.files.insert(Role::Wait, s.dir.path().join("gone.ani"));
        assert!(matches!(s.lib.import(&p), Err(LibError::Io(_))));
        assert!(s.packs_folder().is_empty());
        assert!(s.lib.list().is_empty());
    }

    #[test]
    fn a_zip_can_be_imported() {
        let s = setup();
        let path = s.dir.path().join("mine.zip");
        std::fs::write(&path, zip()).unwrap();
        let found = s.lib.inspect(&path).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(s.lib.import(&found[1]).unwrap().name, "T-Regular-Windows");
    }

    #[test]
    fn same_name_twice_keeps_both() {
        let s = setup();
        let p = s.found("Tést 1");
        let (a, b) = (s.lib.import(&p).unwrap(), s.lib.import(&p).unwrap());
        assert_eq!((a.id.as_str(), b.id.as_str()), ("imported-t-st-1", "imported-t-st-1-2"));
        assert_eq!((a.name.as_str(), b.name.as_str()), ("Tést 1", "Tést 1 (2)"));
        assert_eq!(s.lib.list().len(), 2);
    }

    #[test]
    fn backup_is_written_once() {
        let s = setup();
        let before = s.key.dump();
        let a = s.lib.import(&s.found("A")).unwrap();
        let b = s.lib.import(&s.found("B")).unwrap();
        s.lib.apply(&a.id).unwrap();
        s.lib.apply(&b.id).unwrap();
        s.lib.restore_original().unwrap();
        assert_eq!(s.key.dump(), before);
    }

    #[test]
    fn nothing_to_restore_before_the_first_use() {
        let s = setup();
        let before = s.key.dump();
        s.lib.restore_original().unwrap();
        assert_eq!(s.key.dump(), before);
    }

    #[test]
    fn removing_the_active_pack_restores_first() {
        let s = setup();
        let before = s.key.dump();
        let a = s.lib.import(&s.found("A")).unwrap();
        s.lib.apply(&a.id).unwrap();
        s.lib
            .save_settings(&Settings {
                follow_theme: true,
                light: Some(a.id.clone()),
                dark: Some("x".into()),
            })
            .unwrap();
        s.lib.remove(&a.id).unwrap();
        assert_eq!(s.key.dump(), before);
        assert!(s.lib.list().is_empty() && s.packs_folder().is_empty());
        assert!(s.key.raw().open("Schemes").unwrap().get_string("A").is_err());
        assert_eq!(
            s.lib.settings(),
            Settings {
                follow_theme: true,
                light: None,
                dark: Some("x".into())
            }
        );
    }

    #[test]
    fn removing_an_id_with_a_path_is_refused() {
        let s = setup();
        s.lib.import(&s.found("A")).unwrap();
        for id in ["..", "", ".", "a\\b", "a/b", "C:"] {
            assert!(matches!(s.lib.remove(id), Err(LibError::NotFound(_))), "{id:?}");
            assert!(matches!(s.lib.apply(id), Err(LibError::NotFound(_))), "{id:?}");
        }
        assert_eq!(s.lib.list().len(), 1);
    }

    #[test]
    fn unreadable_settings_fall_back_to_default() {
        let s = setup();
        assert_eq!(s.lib.settings(), Settings::default());
        std::fs::write(s.dir.path().join("data").join("settings.json"), "{").unwrap();
        assert!(!s.lib.settings().follow_theme);
    }

    #[test]
    fn the_watcher_leaves_unfinished_work_alone() {
        let s = setup();
        let packs = s.dir.path().join("data").join("packs");
        std::fs::create_dir(packs.join(".tmp-x")).unwrap();
        assert!(
            Library::attach(s.dir.path().join("data"), s.key.0.clone())
                .list()
                .is_empty()
        );
        assert_eq!(s.packs_folder(), [".tmp-x"]);
    }

    #[test]
    fn a_users_scheme_of_the_same_name_is_never_touched() {
        let s = setup();
        let line = r"C:\mine\arrow.cur,,,,,,,,,,,,,,,,";
        let schemes = || s.key.raw().open("Schemes").unwrap();
        windows_registry::CURRENT_USER
            .create(format!(r"{}\Schemes", s.key.path()))
            .unwrap()
            .set_string("Mine", line)
            .unwrap();
        let p = s.lib.import(&s.found("mine")).unwrap();
        s.lib.apply(&p.id).unwrap();
        s.lib.apply(&p.id).unwrap();
        assert_eq!(schemes().get_string("Mine").unwrap(), line);
        assert_eq!(schemes().values().unwrap().count(), 2);
        s.lib.remove(&p.id).unwrap();
        assert_eq!(schemes().get_string("Mine").unwrap(), line);
        assert_eq!(schemes().values().unwrap().count(), 1);
    }

    #[test]
    fn cursors_chosen_later_are_the_ones_put_back() {
        let s = setup();
        let first = s.key.dump();
        let p = s.lib.import(&s.found("A")).unwrap();
        s.lib.apply(&p.id).unwrap();
        s.lib.restore_original().unwrap();
        assert_eq!(s.key.dump(), first);
        // the user picks others in Mouse properties
        let key = windows_registry::CURRENT_USER.create(s.key.path()).unwrap();
        key.set_string("Arrow", r"C:\new\arrow.cur").unwrap();
        let later = s.key.dump();
        s.lib.apply(&p.id).unwrap();
        s.lib.apply(&p.id).unwrap();
        s.lib.remove(&p.id).unwrap();
        assert_eq!(s.key.dump(), later);
        // the very first ones are still kept
        assert!(std::fs::read_to_string(s.lib.root().join("backup.json")).is_ok_and(|t| t.contains("values")));
    }

    #[test]
    fn what_we_wrote_ourselves_is_not_the_users() {
        let s = setup();
        let first = s.key.dump();
        let p = s.lib.import(&s.found("A")).unwrap();
        s.lib.apply(&p.id).unwrap();
        s.lib.windows_default().unwrap();
        s.lib.apply(&p.id).unwrap();
        s.lib.restore_original().unwrap();
        assert_eq!(s.key.dump(), first);
    }

    #[test]
    fn removing_a_pack_in_part_in_use_leaves_no_dead_path() {
        let s = setup();
        let first = s.key.dump();
        let p = s.lib.import(&s.found("A")).unwrap();
        s.lib.apply(&p.id).unwrap();
        let key = windows_registry::CURRENT_USER.create(s.key.path()).unwrap();
        key.set_string("Arrow", r"C:\other\arrow.cur").unwrap();
        s.lib.remove(&p.id).unwrap();
        assert_eq!(s.key.dump(), first);
    }

    #[test]
    fn restoring_ends_the_switching() {
        let s = setup();
        assert!(!s.lib.stop_following().unwrap());
        let on = Settings {
            follow_theme: true,
            light: Some("a".into()),
            dark: None,
        };
        s.lib.save_settings(&on).unwrap();
        assert!(s.lib.stop_following().unwrap());
        assert_eq!(
            s.lib.settings(),
            Settings {
                follow_theme: false,
                ..on
            }
        );
    }

    #[test]
    fn left_over_temporary_folders_are_cleared_at_start() {
        let s = setup();
        let packs = s.dir.path().join("data").join("packs");
        std::fs::create_dir(packs.join(".tmp-x")).unwrap();
        Library::open(s.dir.path().join("data"), s.key.0.clone()).unwrap();
        assert!(s.packs_folder().is_empty());
    }
}
