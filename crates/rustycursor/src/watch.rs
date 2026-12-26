//! `rustycursor --watch`: changes the cursors with Windows' light and dark theme.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use cursor_core::library::{LibError, Library, Settings};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Registry::{HKEY, REG_NOTIFY_CHANGE_LAST_SET, RegNotifyChangeKeyValue};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE,
    SetEvent, WaitForMultipleObjects,
};
use windows::core::{PCWSTR, w};
use windows_registry::CURRENT_USER;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "rustycursor";
const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const PROGRAM: &str = "rustycursor-watch.exe";
/// Beside the copied program: the path of the one it was copied from.
const ORIGIN: &str = "origin.txt";
const RUNNING: PCWSTR = w!(r"Local\rustycursor-watch");
const STOP: PCWSTR = w!(r"Local\rustycursor-watch-stop");

/// The pack for a theme, when the user chose one and turned the switching on.
pub fn pack_for(settings: &Settings, light: bool) -> Option<&str> {
    let choice = if light { &settings.light } else { &settings.dark };
    choice.as_deref().filter(|_| settings.follow_theme)
}

/// Whether the add-on that `program` belonged to is still installed. An update removes `program`'s own folder
/// (`<add-ons>\rustycursor\<version>`), and the add-on's `installed.json` stays.
fn addon_present(program: &Path) -> bool {
    let addon = program.parent().and_then(Path::parent);
    program.is_file() || addon.is_some_and(|d| d.join("installed.json").is_file())
}

fn bin(root: &Path) -> PathBuf {
    root.join("bin")
}

fn run_entry(root: &Path) -> String {
    format!("\"{}\" --watch", bin(root).join(PROGRAM).display())
}

fn is_light() -> bool {
    // (Windows without this value uses the light theme)
    CURRENT_USER.open(THEME).and_then(|k| k.get_u32("AppsUseLightTheme")) != Ok(0)
}

/// Puts the current theme's pack in use, if it is not already.
pub fn apply_now(lib: &Library) -> Result<(), LibError> {
    match pack_for(&lib.settings(), is_light()) {
        Some(id) if lib.active().as_deref() != Some(id) => lib.apply(id),
        _ => Ok(()),
    }
}

/// Copies this program out of the add-on's folder, which changes with every version, and starts the copy now and at sign-in.
pub fn enable(lib: &Library) -> io::Result<()> {
    stop()?;
    let (from, to) = (std::env::current_exe()?, bin(lib.root()));
    std::fs::create_dir_all(&to)?;
    std::fs::copy(&from, to.join(PROGRAM))?;
    std::fs::write(to.join(ORIGIN), from.to_string_lossy().as_bytes())?;
    CURRENT_USER
        .create(RUN)
        .and_then(|k| k.set_string(VALUE, run_entry(lib.root())))
        .map_err(io::Error::other)?;
    program(&to).spawn().map(drop)
}

/// The copy in `bin`, at work there: Windows keeps a program's working folder from being replaced or removed, and
/// the one we were started in may be rustyfiles' own.
fn program(bin: &Path) -> std::process::Command {
    let mut c = std::process::Command::new(bin.join(PROGRAM));
    c.arg("--watch").current_dir(bin);
    c
}

/// Saves the settings, and starts or ends the switching when they turn it on or off.
pub fn change(lib: &Library, settings: &Settings) -> Result<(), LibError> {
    let was = lib.settings().follow_theme;
    lib.save_settings(settings)?;
    match (was, settings.follow_theme) {
        (false, true) => enable(lib)?,
        (true, false) => disable()?,
        _ => {}
    }
    apply_now(lib)
}

/// For "Restore": the switching would undo it at the next sign-in or change of theme.
pub fn give_up(lib: &Library) -> io::Result<()> {
    if lib.stop_following()? { disable() } else { Ok(()) }
}

pub fn disable() -> io::Result<()> {
    remove_run_entry();
    stop()
}

/// After an update of the add-on: the copy that runs is replaced by this version's.
pub fn keep_current(lib: &Library) -> io::Result<()> {
    if !lib.settings().follow_theme {
        return Ok(());
    }
    let same = std::fs::read(bin(lib.root()).join(PROGRAM)).ok() == Some(std::fs::read(std::env::current_exe()?)?);
    if same && is_running() { Ok(()) } else { enable(lib) }
}

fn remove_run_entry() {
    if let Ok(k) = CURRENT_USER.create(RUN) {
        let _ = k.remove_value(VALUE);
    }
}

/// Runs until it is told to stop, the switching is turned off, or the add-on is gone.
pub fn run(lib: &Library) {
    // SAFETY: the names are constant strings; the handles live until the process ends.
    let (stop, theme) = unsafe {
        let running = CreateMutexW(None, false, RUNNING);
        if running.is_err() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let (Ok(stop), Ok(theme)) = (
            CreateEventW(None, true, false, STOP),
            CreateEventW(None, false, false, None),
        ) else {
            return;
        };
        (stop, theme)
    };
    let Ok(key) = CURRENT_USER.create(THEME) else { return };
    let origin = std::fs::read_to_string(bin(lib.root()).join(ORIGIN)).unwrap_or_default();
    let mut applied = None;
    loop {
        // asked for before the theme is read, so that no change is missed in between
        // SAFETY: the key and the event are open; the event outlives the wait below.
        let asked = unsafe {
            RegNotifyChangeKeyValue(HKEY(key.as_raw()), false, REG_NOTIFY_CHANGE_LAST_SET, Some(theme), true)
        };
        if asked.is_err() || !lib.settings().follow_theme {
            return;
        }
        if !addon_present(Path::new(&origin)) {
            return remove_run_entry();
        }
        // (the key changes for other reasons too: cursors the user picked in between stay)
        let light = is_light();
        if applied != Some(light) && apply_now(lib).is_ok() {
            applied = Some(light);
        }
        // SAFETY: both handles are open events.
        if unsafe { WaitForMultipleObjects(&[stop, theme], false, INFINITE) } == WAIT_OBJECT_0 {
            return;
        }
    }
}

fn is_running() -> bool {
    // SAFETY: a constant name; the handle is closed at once.
    unsafe {
        OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, RUNNING)
            .map(close)
            .is_ok()
    }
}

/// Tells the running watcher to end and waits until it has.
fn stop() -> io::Result<()> {
    let until = Instant::now() + Duration::from_secs(5);
    while is_running() {
        // SAFETY: a constant name; the handle is closed after its use.
        unsafe {
            if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, STOP) {
                let _ = SetEvent(e);
                close(e);
            }
        }
        if Instant::now() > until {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

fn close(h: HANDLE) {
    // SAFETY: called once for each handle opened above.
    let _ = unsafe { CloseHandle(h) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_follows_the_theme() {
        let mut s = Settings {
            follow_theme: true,
            light: Some("a".into()),
            dark: Some("b".into()),
        };
        assert_eq!((pack_for(&s, true), pack_for(&s, false)), (Some("a"), Some("b")));
        s.dark = None;
        assert_eq!(pack_for(&s, false), None);
        s.follow_theme = false;
        assert_eq!(pack_for(&s, true), None);
    }

    #[test]
    fn addon_presence() {
        let d = tempfile::tempdir().unwrap();
        let version = d.path().join("rustycursor").join("0.1.0");
        std::fs::create_dir_all(&version).unwrap();
        let exe = version.join("rustycursor.exe");
        std::fs::write(&exe, b"").unwrap();
        assert!(addon_present(&exe));
        // an update removes the old version's folder, and the add-on is still installed
        std::fs::write(d.path().join("rustycursor").join("installed.json"), b"{}").unwrap();
        std::fs::remove_dir_all(&version).unwrap();
        assert!(addon_present(&exe));
        std::fs::remove_dir_all(d.path().join("rustycursor")).unwrap();
        assert!(!addon_present(&exe));
    }

    #[test]
    fn the_watcher_works_in_its_own_folder() {
        let bin = Path::new(r"C:\data\bin");
        assert_eq!(program(bin).get_current_dir(), Some(bin));
    }

    #[test]
    fn run_entry_points_to_bin() {
        let entry = run_entry(Path::new(r"C:\Users\A B\AppData\Local\rustycursor"));
        assert_eq!(
            entry,
            r#""C:\Users\A B\AppData\Local\rustycursor\bin\rustycursor-watch.exe" --watch"#
        );
    }
}
