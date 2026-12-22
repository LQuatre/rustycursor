//! Reads and writes the user's cursor settings.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_SETCURSORS, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE, Type};

use crate::role::Role;

const REAL: &str = r"Control Panel\Cursors";
const SYSTEM_SCHEMES: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Control Panel\Cursors\Schemes";
const SCHEME_SOURCE: &str = "Scheme Source";

#[derive(Debug)]
pub enum RegError {
    /// A cursor file that is not there: nothing was changed.
    MissingFile(PathBuf),
    Windows(String),
}

fn win(e: impl std::fmt::Display) -> RegError {
    RegError::Windows(e.to_string())
}

/// Where the cursors being applied come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A pack of ours: it is also listed as a scheme in Windows' Mouse properties.
    Pack,
    /// A scheme that is already listed for this user, or by Windows.
    UserScheme,
    SystemScheme,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegValue {
    pub kind: u32,
    pub data: Vec<u8>,
}

/// The cursor settings at one moment: the roles, the scheme's name and its source. A value that was absent is not in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub values: BTreeMap<String, RegValue>,
}

impl Snapshot {
    /// A text value.
    pub fn text(&self, name: &str) -> Option<String> {
        let wide: Vec<u16> = self
            .values
            .get(name)?
            .data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect();
        Some(String::from_utf16_lossy(&wide).trim_end_matches('\0').to_owned())
    }
}

/// A set of cursors Windows already lists.
#[derive(Clone, Debug, PartialEq)]
pub struct Scheme {
    pub name: String,
    pub files: BTreeMap<Role, PathBuf>,
    /// Windows' own, not the user's.
    pub system: bool,
}

/// The registry key of the cursor settings; tests use another one.
#[derive(Clone, Debug)]
pub struct CursorKey {
    path: String,
}

impl CursorKey {
    pub fn real() -> CursorKey {
        CursorKey::at(REAL)
    }

    pub fn at(path: &str) -> CursorKey {
        CursorKey { path: path.to_owned() }
    }

    fn open(&self) -> Result<Key, RegError> {
        CURRENT_USER.create(&self.path).map_err(win)
    }

    pub fn active_name(&self) -> Option<String> {
        CURRENT_USER
            .open(&self.path)
            .ok()?
            .get_string("")
            .ok()
            .filter(|n| !n.is_empty())
    }

    pub fn snapshot(&self) -> Result<Snapshot, RegError> {
        let key = self.open()?;
        let values = key.values().map_err(win)?.filter_map(|(name, v)| {
            let name = managed().find(|m| m.eq_ignore_ascii_case(&name))?;
            Some((
                name.to_owned(),
                RegValue {
                    kind: v.ty().into(),
                    data: v.to_vec(),
                },
            ))
        });
        Ok(Snapshot {
            values: values.collect(),
        })
    }

    /// Puts the cursors in use. A role without a file gets Windows' own cursor.
    pub fn apply(&self, name: &str, files: &BTreeMap<Role, PathBuf>, source: Source) -> Result<(), RegError> {
        if let Some(missing) = files.values().find(|p| !p.is_file()) {
            return Err(RegError::MissingFile(missing.clone()));
        }
        let paths = files
            .iter()
            .map(|(r, p)| (*r, p.to_string_lossy().into_owned()))
            .collect();
        self.write(name, &paths, source)
    }

    /// The cursors a new Windows has.
    pub fn windows_default(&self) -> Result<(), RegError> {
        let schemes = LOCAL_MACHINE.open(SYSTEM_SCHEMES).map_err(win)?;
        let aero = schemes.get_string("Windows Aero").map_err(win)?;
        self.write("Windows Default", &entries(&aero).collect(), Source::SystemScheme)
    }

    /// Puts back what a snapshot holds, and removes the values it does not have.
    pub fn restore(&self, snapshot: &Snapshot) -> Result<(), RegError> {
        self.put_back(snapshot)?;
        self.reload()
    }

    fn put_back(&self, snapshot: &Snapshot) -> Result<(), RegError> {
        let key = self.open()?;
        for name in managed() {
            match snapshot.values.get(name) {
                Some(v) => key.set_bytes(name, Type::from(v.kind), &v.data).map_err(win)?,
                None if key.get_type(name).is_ok() => key.remove_value(name).map_err(win)?,
                None => {}
            }
        }
        Ok(())
    }

    fn write(&self, name: &str, paths: &BTreeMap<Role, String>, source: Source) -> Result<(), RegError> {
        let before = self.snapshot()?;
        let mut listed = None;
        let written = self
            .write_values(name, paths, source, &mut listed)
            .and_then(|()| self.reload());
        if written.is_err() {
            if let Some(name) = listed {
                let _ = self.schemes_key().and_then(|k| k.remove_value(name).map_err(win));
            }
            // (the first error is the one worth telling)
            let _ = self.restore(&before);
        }
        written
    }

    /// `listed` receives the name of a scheme this adds to Windows' list.
    fn write_values(
        &self,
        name: &str,
        paths: &BTreeMap<Role, String>,
        source: Source,
        listed: &mut Option<String>,
    ) -> Result<(), RegError> {
        let key = self.open()?;
        let of = |r: Role| paths.get(&r).map_or("", String::as_str);
        let mut name = name.to_owned();
        if source == Source::Pack {
            let schemes = self.schemes_key()?;
            let folder = Path::new(of(Role::Arrow)).parent();
            // (a scheme of that name that is not this pack's is the user's own: ours takes another name)
            let mut names = (1..).map(|n| if n == 1 { name.clone() } else { format!("{name} ({n})") });
            let free = names.find(|n| match schemes.get_string(n) {
                Ok(line) => folder.is_some_and(|f| arrow_in(&line, f)),
                Err(_) => schemes.get_type(n).is_err(),
            });
            name = free.expect("a free number exists");
            if schemes.get_type(&name).is_err() {
                *listed = Some(name.clone());
            }
            let line = Role::ALL.map(of).join(",");
            schemes.set_expand_string(&name, line).map_err(win)?;
        }
        for role in Role::ALL {
            key.set_expand_string(role.reg_name(), of(role)).map_err(win)?;
        }
        key.set_string("", &name).map_err(win)?;
        key.set_u32(SCHEME_SOURCE, if source == Source::SystemScheme { 2 } else { 1 })
            .map_err(win)
    }

    fn schemes_key(&self) -> Result<Key, RegError> {
        CURRENT_USER.create(format!(r"{}\Schemes", self.path)).map_err(win)
    }

    /// The user's schemes, then Windows'. One whose arrow is not on the disk is left out.
    pub fn schemes(&self) -> Vec<Scheme> {
        let own = CURRENT_USER.open(format!(r"{}\Schemes", self.path));
        let mut out = Vec::new();
        for (key, system) in [(own, false), (LOCAL_MACHINE.open(SYSTEM_SCHEMES), true)] {
            let Ok(key) = key else { continue };
            let Ok(values) = key.values() else { continue };
            for (name, value) in values {
                let Ok(line) = String::try_from(value) else { continue };
                let files: BTreeMap<_, _> = entries(&line).map(|(r, p)| (r, PathBuf::from(expand(&p)))).collect();
                if !name.is_empty() && files.get(&Role::Arrow).is_some_and(|p| p.is_file()) {
                    out.push(Scheme { name, files, system });
                }
            }
        }
        out
    }

    /// Removes the schemes whose arrow is a file of `dir`. A user's own stay, whatever their name.
    pub fn remove_schemes_of(&self, dir: &Path) -> Result<(), RegError> {
        let key = self.schemes_key()?;
        let names: Vec<_> = key
            .values()
            .map_err(win)?
            .filter(|(_, v)| String::try_from(v.clone()).is_ok_and(|line| arrow_in(&line, dir)))
            .map(|(name, _)| name)
            .collect();
        for name in names {
            key.remove_value(name).map_err(win)?;
        }
        Ok(())
    }

    /// Makes Windows read the cursors again; a test key has nothing to read.
    fn reload(&self) -> Result<(), RegError> {
        if self.path != REAL {
            return Ok(());
        }
        // SAFETY: this action takes no data. (With "update the profile" flags the call failed on a real PC.)
        unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }.map_err(win)
    }
}

/// Whether a scheme line's arrow is a file of `dir`.
fn arrow_in(line: &str, dir: &Path) -> bool {
    entries(line)
        .next()
        .is_some_and(|(r, p)| r == Role::Arrow && Path::new(&expand(&p)).starts_with(dir))
}

/// The values this program writes. Everything else in the key is left alone.
fn managed() -> impl Iterator<Item = &'static str> {
    Role::ALL.into_iter().map(Role::reg_name).chain(["", SCHEME_SOURCE])
}

/// A scheme line's files by role, without the empty ones.
fn entries(line: &str) -> impl Iterator<Item = (Role, String)> {
    let paths = line.split(',').map(|p| p.trim().trim_matches('"').to_owned());
    Role::ALL.into_iter().zip(paths).filter(|(_, p)| !p.is_empty())
}

/// Replaces `%NAME%` with the environment's value; an unknown name stays.
fn expand(text: &str) -> String {
    let mut out = String::new();
    let mut parts = text.split('%');
    out.push_str(parts.next().unwrap_or_default());
    while let Some(name) = parts.next() {
        match (std::env::var(name), parts.next()) {
            (Ok(value), Some(after)) => out = out + &value + after,
            (_, Some(after)) => out = out + "%" + name + "%" + after,
            (_, None) => out = out + "%" + name,
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A key of its own that is removed at the end. The real one is never written.
    pub(crate) struct TestKey(pub CursorKey, String);

    impl TestKey {
        pub(crate) fn new() -> TestKey {
            static N: AtomicU32 = AtomicU32::new(0);
            let path = format!(
                r"Software\rustycursor-test-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            );
            let key = CURRENT_USER.create(&path).unwrap();
            key.set_string("", "Windows Default").unwrap();
            key.set_string("Arrow", r"C:\old\arrow.cur").unwrap();
            key.set_expand_string("Hand", r"%SystemRoot%\hand.cur").unwrap();
            key.set_u32("Scheme Source", 2).unwrap();
            key.set_u32("CursorBaseSize", 48).unwrap();
            TestKey(CursorKey::at(&path), path)
        }

        pub(crate) fn raw(&self) -> Key {
            CURRENT_USER.open(&self.1).unwrap()
        }

        pub(crate) fn path(&self) -> &str {
            &self.1
        }

        /// Every value: name, type, bytes.
        pub(crate) fn dump(&self) -> Vec<(String, u32, Vec<u8>)> {
            let mut v: Vec<_> = self
                .raw()
                .values()
                .unwrap()
                .map(|(n, v)| (n, v.ty().into(), v.to_vec()))
                .collect();
            v.sort();
            v
        }
    }

    impl Drop for TestKey {
        fn drop(&mut self) {
            let _ = CURRENT_USER.remove_tree(&self.1);
        }
    }

    fn pack(dir: &Path, without: &[Role]) -> BTreeMap<Role, PathBuf> {
        let roles = Role::ALL.into_iter().filter(|r| !without.contains(r));
        roles
            .map(|r| {
                let p = dir.join(format!("{}.cur", r.reg_name()));
                std::fs::write(&p, b"").unwrap();
                (r, p)
            })
            .collect()
    }

    #[test]
    fn apply_writes_all_roles() {
        let (k, d) = (TestKey::new(), tempfile::tempdir().unwrap());
        let files = pack(d.path(), &[]);
        k.0.apply("My pack", &files, Source::Pack).unwrap();
        for (role, path) in &files {
            assert_eq!(k.raw().get_type(role.reg_name()).unwrap(), Type::ExpandString);
            assert_eq!(k.raw().get_string(role.reg_name()).unwrap(), path.to_str().unwrap());
        }
        assert_eq!(k.0.active_name().as_deref(), Some("My pack"));
        assert_eq!(k.raw().get_u32("Scheme Source").unwrap(), 1);
        let scheme = k.raw().open("Schemes").unwrap().get_string("My pack").unwrap();
        let entries: Vec<_> = scheme.split(',').collect();
        assert_eq!(entries.len(), 17);
        assert_eq!(entries[16], files[&Role::Person].to_str().unwrap());
    }

    #[test]
    fn a_missing_role_is_empty() {
        let (k, d) = (TestKey::new(), tempfile::tempdir().unwrap());
        k.0.apply("P", &pack(d.path(), &[Role::Hand, Role::Person]), Source::Pack)
            .unwrap();
        assert_eq!(k.raw().get_string("Hand").unwrap(), "");
        assert!(
            k.raw()
                .open("Schemes")
                .unwrap()
                .get_string("P")
                .unwrap()
                .ends_with("Pin.cur,")
        );
    }

    #[test]
    fn a_missing_file_changes_nothing() {
        let (k, d) = (TestKey::new(), tempfile::tempdir().unwrap());
        let files = pack(d.path(), &[]);
        std::fs::remove_file(&files[&Role::Wait]).unwrap();
        let before = k.dump();
        assert!(
            matches!(k.0.apply("P", &files, Source::Pack), Err(RegError::MissingFile(p)) if p == files[&Role::Wait])
        );
        assert_eq!(k.dump(), before);
        assert!(k.raw().open("Schemes").is_err());
    }

    #[test]
    fn restore_is_exact() {
        let (k, d) = (TestKey::new(), tempfile::tempdir().unwrap());
        let before = k.dump();
        let snapshot = k.0.snapshot().unwrap();
        // as read back from backup.json
        let snapshot: Snapshot = serde_json::from_str(&serde_json::to_string(&snapshot).unwrap()).unwrap();
        k.0.apply("P", &pack(d.path(), &[]), Source::Pack).unwrap();
        assert_ne!(k.dump(), before);
        k.0.restore(&snapshot).unwrap();
        assert_eq!(k.dump(), before);
    }

    #[test]
    fn restore_leaves_other_settings_alone() {
        let k = TestKey::new();
        let snapshot = k.0.snapshot().unwrap();
        CURRENT_USER
            .create(&k.1)
            .unwrap()
            .set_u32("CursorBaseSize", 96)
            .unwrap();
        k.0.restore(&snapshot).unwrap();
        assert_eq!(k.raw().get_u32("CursorBaseSize").unwrap(), 96);
    }

    #[test]
    fn windows_default_uses_the_aero_scheme() {
        let k = TestKey::new();
        k.0.windows_default().unwrap();
        let arrow = k.raw().get_string("Arrow").unwrap().to_lowercase();
        assert_eq!(arrow, r"%systemroot%\cursors\aero_arrow.cur");
        assert_eq!(k.raw().get_u32("Scheme Source").unwrap(), 2);
        assert!(k.raw().open("Schemes").is_err());
    }

    #[test]
    fn schemes_expand_variables() {
        let k = TestKey::new();
        let own = k.raw().create("Schemes").unwrap();
        own.set_expand_string(
            "Mine",
            r"%SystemRoot%\cursors\aero_arrow.cur,,%SystemRoot%\cursors\aero_working.ani",
        )
        .unwrap();
        own.set_string("Gone", r"C:\nowhere\a.cur").unwrap();
        let schemes = k.0.schemes();
        let root = std::env::var("SystemRoot").unwrap();
        assert_eq!((schemes[0].name.as_str(), schemes[0].system), ("Mine", false));
        assert_eq!(schemes[0].files.len(), 2);
        assert_eq!(
            schemes[0].files[&Role::Arrow],
            Path::new(&root).join(r"cursors\aero_arrow.cur")
        );
        assert!(schemes.iter().any(|s| s.system && s.name == "Windows Aero"));
        assert!(!schemes.iter().any(|s| s.name == "Gone"));
    }

    #[test]
    fn only_a_packs_own_scheme_is_removed() {
        let (k, d) = (TestKey::new(), tempfile::tempdir().unwrap());
        k.0.apply("P", &pack(d.path(), &[]), Source::Pack).unwrap();
        k.0.remove_schemes_of(Path::new(r"C:\elsewhere")).unwrap();
        assert!(k.raw().open("Schemes").unwrap().get_string("P").is_ok());
        k.0.remove_schemes_of(d.path()).unwrap();
        assert!(k.raw().open("Schemes").unwrap().get_string("P").is_err());
        k.0.remove_schemes_of(d.path()).unwrap();
    }
}
