//! What the program was started with.

use std::ffi::OsString;
use std::path::PathBuf;

/// rustyfiles starts its add-ons with `--theme` and `--lang`, each followed by a value or `system`,
/// and runs `--uninstall` before removing them.
#[derive(Debug, Default, PartialEq)]
pub struct Args {
    pub watch: bool,
    pub uninstall: bool,
    /// `None` follows Windows.
    pub dark: Option<bool>,
    pub lang: Option<String>,
    /// A zip or a folder to import: "Open with", or a drop on the program's icon.
    pub import: Option<PathBuf>,
}

/// `args` without the program's own name.
pub fn read(args: impl IntoIterator<Item = OsString>) -> Args {
    let mut out = Args::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().into_owned();
        let (name, value) = match text.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (text.as_str(), None),
        };
        let mut value = || {
            value
                .clone()
                .or_else(|| Some(args.next()?.to_string_lossy().into_owned()))
        };
        match name {
            "--watch" => out.watch = true,
            "--uninstall" => out.uninstall = true,
            "--theme" => {
                out.dark = match value().as_deref() {
                    Some("light") => Some(false),
                    Some("dark" | "black") => Some(true),
                    _ => None,
                }
            }
            "--lang" => out.lang = value().filter(|l| l != "system"),
            _ if name.starts_with("--") => {}
            _ => out.import = Some(arg.into()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(args: &[&str]) -> Args {
        read(args.iter().map(OsString::from))
    }

    #[test]
    fn rustyfiles_options_are_not_a_file() {
        assert_eq!(of(&["--theme", "system", "--lang", "system"]), Args::default());
        let chosen = of(&["--theme", "dark", "--lang", "fr"]);
        assert_eq!(
            (chosen.dark, chosen.lang.as_deref(), chosen.import),
            (Some(true), Some("fr"), None)
        );
        assert_eq!(of(&["--theme", "black"]).dark, Some(true));
        assert_eq!(of(&["--theme=light", "--lang=en"]).dark, Some(false));
        assert_eq!(of(&["--theme=light", "--lang=en"]).lang.as_deref(), Some("en"));
    }

    #[test]
    fn a_file_is_imported_wherever_it_stands() {
        let zip = Some(PathBuf::from("pack.zip"));
        assert_eq!(of(&["pack.zip"]).import, zip);
        assert_eq!(of(&["--theme", "dark", "pack.zip"]).import, zip);
        assert_eq!(of(&["pack.zip", "--lang", "fr"]).import, zip);
    }

    #[test]
    fn unknown_or_unfinished_options_do_no_harm() {
        assert_eq!(of(&["--new-one", "--theme"]), Args::default());
        assert_eq!(of(&["--theme", "purple"]), Args::default());
        assert!(of(&["--watch"]).watch);
        assert!(of(&["--uninstall"]).uninstall);
        assert_eq!(of(&["--uninstall"]).import, None);
        assert_eq!(of(&[]), Args::default());
    }
}
