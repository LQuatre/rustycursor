//! The interface's words. The English is written here. Every other language is a file in `locales`, with one text per
//! line: the English, a tab, the translation. `{}` stands for a file's name or for what Windows answered.
//!
//! To add a language, copy `locales/fr.tsv`, translate what follows each tab, and add its name to `LANGUAGES`.
//! A text that a file does not have yet is shown in English.

use std::collections::HashMap;
use std::sync::LazyLock;

use cursor_core::archive::ArchiveError;
use cursor_core::download::DownloadError;
use cursor_core::library::LibError;
use cursor_core::registry::RegError;
use cursor_core::role::Role;

macro_rules! languages {
    ($($code:literal),* $(,)?) => {
        &[$(($code, include_str!(concat!("../locales/", $code, ".tsv")))),*]
    };
}

/// The languages besides English: the name of each one's file, which is how its locale names start, and what is in it.
const LANGUAGES: &[(&str, &str)] = languages![
    "af", "ar", "be", "bg", "ca", "cs", "da", "de", "el", "es", "fa", "fi", "fil", "fr", "he", "hi", "hr", "hu", "hy",
    "id", "it", "ja", "ka", "km", "ko", "lt", "lv", "ms", "nb", "nl", "pl", "pt-BR", "pt-PT", "ro", "ru", "sk", "sq",
    "sr", "sv", "ta", "th", "tr", "uk", "vi", "zh-Hans", "zh-Hant"
];

/// The translations of each language, by their English text.
static TABLES: LazyLock<Vec<HashMap<&str, &str>>> = LazyLock::new(|| {
    let table = |file: &'static str| file.lines().filter_map(|line| line.split_once('\t')).collect();
    LANGUAGES.iter().map(|(_, file)| table(file)).collect()
});

/// A place in `LANGUAGES`, or none for English.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lang(Option<usize>);

impl Lang {
    /// The language of a locale, as Windows ("zh-TW") or rustyfiles ("zh-Hant") names it.
    pub fn from_locale(name: &str) -> Lang {
        let name = name.to_ascii_lowercase().replace('_', "-");
        let (language, region) = name.split_once('-').unwrap_or((&name, ""));
        let language = match language {
            "zh" if ["hant", "tw", "hk", "mo"].iter().any(|r| region.contains(r)) => "zh-Hant",
            "zh" => "zh-Hans",
            "pt" if region == "br" => "pt-BR",
            "pt" => "pt-PT",
            "no" | "nn" => "nb",
            other => other,
        };
        Lang(
            LANGUAGES
                .iter()
                .position(|(code, _)| language.eq_ignore_ascii_case(code)),
        )
    }

    fn text(self, english: &'static str) -> &'static str {
        self.0.and_then(|n| TABLES[n].get(english).copied()).unwrap_or(english)
    }
}

macro_rules! keys {
    ($($key:ident: $english:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Key {
            $($key),*
        }

        #[cfg(test)]
        const KEYS: &[Key] = &[$(Key::$key),*];

        pub fn t(lang: Lang, key: Key) -> &'static str {
            lang.text(match key {
                $(Key::$key => $english),*
            })
        }
    };
}

keys! {
    InUse: "In use",
    OtherCursors: "Other cursors",
    Restore: "Restore",
    RestoreMine: "My earlier cursors",
    RestoreWindows: "Windows' default cursors",
    Import: "Import",
    InstallAndApply: "Install and apply",
    Installing: "Installing",
    Apply: "Apply",
    Active: "Active",
    Remove: "Remove",
    OpenPage: "Open the page",
    Source: "Source",
    By: "by",
    NoLicence: "no licence stated",
    Imported: "Imported by you",
    OfWindows: "Already on this PC",
    LinkHint: "Download it from the author's page, then import the file here.",
    Offline: "No connection: showing the last known list.",
    ImportZip: "A .zip file…",
    ImportFolder: "A folder…",
    ImportTitle: "Check the cursors",
    Cancel: "Cancel",
    NeedsArrow: "Choose a file for the arrow.",
    NoFile: "None",
    FollowTheme: "Follow Windows' light and dark theme",
    PackForLight: "Light",
    PackForDark: "Dark",
    NotChosen: "choose",
    NoPackYet: "Install a pack first.",
    DropHere: "Drop a zip or a folder to import it",
}

/// What a cursor is for.
pub fn role(lang: Lang, role: Role) -> &'static str {
    lang.text(match role {
        Role::Arrow => "Arrow",
        Role::Help => "Help",
        Role::AppStarting => "Working in the background",
        Role::Wait => "Busy",
        Role::Crosshair => "Precision",
        Role::IBeam => "Text",
        Role::NWPen => "Handwriting",
        Role::No => "Unavailable",
        Role::SizeNS => "Resize, vertical",
        Role::SizeWE => "Resize, horizontal",
        Role::SizeNWSE => "Resize, diagonal 1",
        Role::SizeNESW => "Resize, diagonal 2",
        Role::SizeAll => "Move",
        Role::UpArrow => "Alternate",
        Role::Hand => "Link",
        Role::Pin => "Location",
        Role::Person => "Person",
    })
}

/// An error in words a user can act on.
pub fn error(lang: Lang, e: &LibError) -> String {
    let (english, detail) = english_error(e);
    lang.text(english).replace("{}", &detail)
}

/// The English text of an error, and what goes in its `{}`.
fn english_error(e: &LibError) -> (&'static str, String) {
    /// Windows' numbers for a full disk.
    const FULL: [i32; 2] = [39, 112];
    let plain = |english| (english, String::new());
    match e {
        LibError::Download(DownloadError::Io(e)) | LibError::Archive(ArchiveError::Io(e)) | LibError::Io(e) => {
            match e.raw_os_error() {
                Some(n) if FULL.contains(&n) => plain("The disk is full. Nothing was installed."),
                _ => ("A file could not be read or written: {}", e.to_string()),
            }
        }
        LibError::Download(DownloadError::Network(_)) => {
            plain("The download did not work. Check your connection, then try again.")
        }
        LibError::Download(DownloadError::WrongFile) => {
            plain("The file is not the expected one. It was not installed.")
        }
        LibError::Archive(ArchiveError::TooLarge) => plain("This file is too large for a cursor pack."),
        LibError::Archive(ArchiveError::UnsafePath(_)) => {
            plain("This zip tries to write outside its folder. It was refused.")
        }
        LibError::Archive(ArchiveError::Invalid(_)) => {
            plain("This is not a zip. Extract the archive first, then drop its folder here.")
        }
        LibError::NoPack => plain("No cursor pack was found in it."),
        LibError::BadCursor(f) => ("Windows cannot read {} as a cursor.", f.clone()),
        LibError::NotFound(_) => plain("This pack is no longer there."),
        LibError::Registry(RegError::MissingFile(f)) => (
            "A file of this pack is missing: {}. Your cursors were not changed.",
            f.display().to_string(),
        ),
        LibError::Registry(RegError::Windows(e)) => ("Windows refused the change: {}", e.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENGLISH: Lang = Lang(None);

    /// One of each error, in no order.
    fn errors() -> Vec<LibError> {
        let io = std::io::Error::from_raw_os_error;
        vec![
            LibError::Io(io(112)),
            LibError::Io(io(5)),
            LibError::Download(DownloadError::Network("dns".into())),
            LibError::Download(DownloadError::WrongFile),
            LibError::Archive(ArchiveError::TooLarge),
            LibError::Archive(ArchiveError::UnsafePath("../x".into())),
            LibError::Archive(ArchiveError::Invalid("no".into())),
            LibError::NoPack,
            LibError::BadCursor("Link.cur".into()),
            LibError::NotFound("x".into()),
            LibError::Registry(RegError::MissingFile("Link.cur".into())),
            LibError::Registry(RegError::Windows("no".into())),
        ]
    }

    #[test]
    fn locale() {
        let french = Lang::from_locale("fr");
        assert_ne!(french, ENGLISH);
        assert_eq!(Lang::from_locale("fr-CA"), french);
        assert_eq!(Lang::from_locale("fr_FR"), french);
        assert_eq!(Lang::from_locale("FR"), french);
        let korean = Lang::from_locale("ko");
        assert!(korean != ENGLISH && korean != french);
        assert_eq!(Lang::from_locale("ko-KR"), korean);
        assert_eq!(Lang::from_locale("ko_KR"), korean);
        assert_eq!(Lang::from_locale("en-US"), ENGLISH);
        assert_eq!(Lang::from_locale("en-GB"), ENGLISH);
        assert_eq!(Lang::from_locale(""), ENGLISH);
    }

    /// Every language of rustyfiles' settings, by the name it writes in look.json, then some of Windows' own names.
    #[test]
    fn rustyfiles_languages_are_all_here() {
        let named = |name: &str| Lang::from_locale(name).0.map_or("en", |n| LANGUAGES[n].0);
        for name in [
            "tr", "af", "ar", "be-BY", "bg", "ca", "cs-CZ", "da", "de-DE", "el", "es-419", "es-ES", "fa-IR", "fi-FI",
            "fil-PH", "fr-FR", "he-IL", "hi-IN", "hr-HR", "hu-HU", "hy-AM", "id-ID", "it-IT", "ja-JP", "ka", "km-KH",
            "ko-KR", "lt-LT", "lv-LV", "ms-MY", "nl-NL", "pl-PL", "ro-RO", "ru-RU", "sk-SK", "sq-AL", "sr-Cyrl",
            "sv-SE", "ta", "th-TH", "uk-UA", "vi",
        ] {
            assert_eq!(named(name), name.split('-').next().unwrap());
        }
        for (name, code) in [
            ("nb-NO", "nb"),
            ("nn-NO", "nb"),
            ("pt-BR", "pt-BR"),
            ("pt-PT", "pt-PT"),
            ("zh-Hans", "zh-Hans"),
            ("zh-CN", "zh-Hans"),
            ("zh-Hant", "zh-Hant"),
            ("zh-TW", "zh-Hant"),
            ("zh-Hant-HK", "zh-Hant"),
        ] {
            assert_eq!(named(name), code, "{name}");
        }
    }

    /// A line whose English is not a text of the app would never be shown: a typing mistake, or a text that changed.
    #[test]
    fn every_line_translates_a_text_of_the_app() {
        let mut english: Vec<&str> = KEYS.iter().map(|&key| t(ENGLISH, key)).collect();
        english.extend(Role::ALL.map(|r| role(ENGLISH, r)));
        english.extend(errors().iter().map(|e| english_error(e).0));
        let files = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/locales")).unwrap();
        assert_eq!(files.count(), LANGUAGES.len(), "a file is not in LANGUAGES");
        for ((code, file), table) in LANGUAGES.iter().zip(TABLES.iter()) {
            assert_eq!(
                file.lines().count(),
                table.len(),
                "{code}: a line without a tab, or one text twice"
            );
            for (from, to) in table {
                assert!(english.contains(from), "{code}: not a text of the app: {from}");
                assert!(!to.trim().is_empty(), "{code}: empty: {from}");
                assert_eq!(
                    from.matches("{}").count(),
                    to.matches("{}").count(),
                    "{code}: {{}} in {to}"
                );
            }
        }
        let french = &TABLES[Lang::from_locale("fr").0.unwrap()];
        let missing: Vec<_> = english.iter().filter(|text| !french.contains_key(*text)).collect();
        assert!(missing.is_empty(), "not in fr.tsv: {missing:?}");
    }

    #[test]
    fn the_restore_choices_say_what_they_do() {
        let french = Lang::from_locale("fr");
        assert_eq!(t(french, Key::RestoreMine), "Mes curseurs d'avant");
        assert_eq!(t(french, Key::RestoreWindows), "Curseurs Windows par défaut");
    }

    #[test]
    fn errors_are_plain_words() {
        let french = Lang::from_locale("fr");
        let full = LibError::Io(std::io::Error::from_raw_os_error(112));
        assert_eq!(error(french, &full), "Le disque est plein. Rien n'a été installé.");
        let bad = LibError::BadCursor("Link.cur".into());
        assert_eq!(error(ENGLISH, &bad), "Windows cannot read Link.cur as a cursor.");
        assert_eq!(
            error(french, &bad),
            "Windows ne peut pas lire Link.cur comme un curseur."
        );
        let offline = LibError::Download(DownloadError::Network("dns".into()));
        assert!(error(french, &offline).starts_with("Téléchargement impossible"));
    }
}
