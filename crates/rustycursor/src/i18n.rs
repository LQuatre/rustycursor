//! The interface's words, in English and French.

use cursor_core::archive::ArchiveError;
use cursor_core::download::DownloadError;
use cursor_core::library::LibError;
use cursor_core::registry::RegError;
use cursor_core::role::Role;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
}

impl Lang {
    pub fn from_locale(name: &str) -> Lang {
        let language = name.split(['-', '_']).next().unwrap_or_default();
        if language.eq_ignore_ascii_case("fr") {
            Lang::Fr
        } else {
            Lang::En
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    InUse,
    OtherCursors,
    Restore,
    RestoreMine,
    RestoreWindows,
    Import,
    InstallAndApply,
    Installing,
    Apply,
    Active,
    Remove,
    OpenPage,
    Source,
    By,
    NoLicence,
    Imported,
    OfWindows,
    LinkHint,
    Offline,
    ImportZip,
    ImportFolder,
    ImportTitle,
    Cancel,
    NeedsArrow,
    NoFile,
    FollowTheme,
    PackForLight,
    PackForDark,
    NotChosen,
    NoPackYet,
    DropHere,
}

pub fn t(lang: Lang, key: Key) -> &'static str {
    let (en, fr) = match key {
        Key::InUse => ("In use", "Utilisé"),
        Key::OtherCursors => ("Other cursors", "Autres curseurs"),
        Key::Restore => ("Restore", "Restaurer"),
        Key::RestoreMine => ("My earlier cursors", "Mes curseurs d'avant"),
        Key::RestoreWindows => ("Windows' default cursors", "Curseurs Windows par défaut"),
        Key::Import => ("Import", "Importer"),
        Key::InstallAndApply => ("Install and apply", "Installer et appliquer"),
        Key::Installing => ("Installing", "Installation"),
        Key::Apply => ("Apply", "Appliquer"),
        Key::Active => ("Active", "Actif"),
        Key::Remove => ("Remove", "Supprimer"),
        Key::OpenPage => ("Open the page", "Ouvrir la page"),
        Key::Source => ("Source", "Source"),
        Key::By => ("by", "par"),
        Key::NoLicence => ("no licence stated", "licence non précisée"),
        Key::Imported => ("Imported by you", "Importé par toi"),
        Key::OfWindows => ("Already on this PC", "Déjà sur ce PC"),
        Key::LinkHint => (
            "Download it from the author's page, then import the file here.",
            "Télécharge-le sur la page de l'auteur, puis importe le fichier ici.",
        ),
        Key::Offline => (
            "No connection: showing the last known list.",
            "Pas de connexion : dernière liste connue.",
        ),
        Key::ImportZip => ("A .zip file…", "Un fichier .zip…"),
        Key::ImportFolder => ("A folder…", "Un dossier…"),
        Key::ImportTitle => ("Check the cursors", "Vérifie les curseurs"),
        Key::Cancel => ("Cancel", "Annuler"),
        Key::NeedsArrow => ("Choose a file for the arrow.", "Choisis un fichier pour la flèche."),
        Key::NoFile => ("None", "Aucun"),
        Key::FollowTheme => (
            "Follow Windows' light and dark theme",
            "Suivre le thème clair ou sombre de Windows",
        ),
        Key::PackForLight => ("Light", "Clair"),
        Key::PackForDark => ("Dark", "Sombre"),
        Key::NotChosen => ("choose", "à choisir"),
        Key::NoPackYet => ("Install a pack first.", "Installe d'abord un pack."),
        Key::DropHere => (
            "Drop a zip or a folder to import it",
            "Dépose un zip ou un dossier pour l'importer",
        ),
    };
    match lang {
        Lang::En => en,
        Lang::Fr => fr,
    }
}

/// What a cursor is for.
pub fn role(lang: Lang, role: Role) -> &'static str {
    let (en, fr) = match role {
        Role::Arrow => ("Arrow", "Flèche"),
        Role::Help => ("Help", "Aide"),
        Role::AppStarting => ("Working in the background", "Travail en arrière-plan"),
        Role::Wait => ("Busy", "Occupé"),
        Role::Crosshair => ("Precision", "Précision"),
        Role::IBeam => ("Text", "Texte"),
        Role::NWPen => ("Handwriting", "Écriture manuscrite"),
        Role::No => ("Unavailable", "Non disponible"),
        Role::SizeNS => ("Resize, vertical", "Redimensionner, vertical"),
        Role::SizeWE => ("Resize, horizontal", "Redimensionner, horizontal"),
        Role::SizeNWSE => ("Resize, diagonal 1", "Redimensionner, diagonale 1"),
        Role::SizeNESW => ("Resize, diagonal 2", "Redimensionner, diagonale 2"),
        Role::SizeAll => ("Move", "Déplacer"),
        Role::UpArrow => ("Alternate", "Autre sélection"),
        Role::Hand => ("Link", "Lien"),
        Role::Pin => ("Location", "Lieu"),
        Role::Person => ("Person", "Personne"),
    };
    match lang {
        Lang::En => en,
        Lang::Fr => fr,
    }
}

/// An error in words a user can act on.
pub fn error(lang: Lang, e: &LibError) -> String {
    /// Windows' numbers for a full disk.
    const FULL: [i32; 2] = [39, 112];
    let io = |e: &std::io::Error| match e.raw_os_error() {
        Some(n) if FULL.contains(&n) => (
            "The disk is full. Nothing was installed.".into(),
            "Le disque est plein. Rien n'a été installé.".into(),
        ),
        _ => (
            format!("A file could not be read or written: {e}"),
            format!("Un fichier n'a pas pu être lu ou écrit : {e}"),
        ),
    };
    let (en, fr) = match e {
        LibError::Download(DownloadError::Io(e)) | LibError::Archive(ArchiveError::Io(e)) | LibError::Io(e) => io(e),
        LibError::Download(DownloadError::Network(_)) => (
            "The download did not work. Check your connection, then try again.".into(),
            "Téléchargement impossible. Vérifie ta connexion, puis réessaie.".into(),
        ),
        LibError::Download(DownloadError::WrongFile) => (
            "The file is not the expected one. It was not installed.".into(),
            "Le fichier reçu n'est pas celui attendu. Il n'a pas été installé.".into(),
        ),
        LibError::Archive(ArchiveError::TooLarge) => (
            "This file is too large for a cursor pack.".into(),
            "Ce fichier est trop gros pour un pack de curseurs.".into(),
        ),
        LibError::Archive(ArchiveError::UnsafePath(_)) => (
            "This zip tries to write outside its folder. It was refused.".into(),
            "Ce zip essaie d'écrire hors de son dossier. Il a été refusé.".into(),
        ),
        LibError::Archive(ArchiveError::Invalid(_)) => (
            "This is not a zip. Extract the archive first, then drop its folder here.".into(),
            "Ce n'est pas un zip. Extrais d'abord l'archive, puis dépose son dossier ici.".into(),
        ),
        LibError::NoPack => (
            "No cursor pack was found in it.".into(),
            "Aucun pack de curseurs trouvé dedans.".into(),
        ),
        LibError::BadCursor(f) => (
            format!("Windows cannot read {f} as a cursor."),
            format!("Windows ne peut pas lire {f} comme un curseur."),
        ),
        LibError::NotFound(_) => ("This pack is no longer there.".into(), "Ce pack n'est plus là.".into()),
        LibError::Registry(RegError::MissingFile(f)) => (
            format!(
                "A file of this pack is missing: {}. Your cursors were not changed.",
                f.display()
            ),
            format!(
                "Il manque un fichier de ce pack : {}. Tes curseurs n'ont pas changé.",
                f.display()
            ),
        ),
        LibError::Registry(RegError::Windows(e)) => (
            format!("Windows refused the change: {e}"),
            format!("Windows a refusé le changement : {e}"),
        ),
    };
    match lang {
        Lang::En => en,
        Lang::Fr => fr,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cursor_core::download::DownloadError;

    #[test]
    fn locale() {
        assert_eq!(Lang::from_locale("fr-CA"), Lang::Fr);
        assert_eq!(Lang::from_locale("FR"), Lang::Fr);
        assert_eq!(Lang::from_locale("de-DE"), Lang::En);
        assert_eq!(Lang::from_locale(""), Lang::En);
    }

    #[test]
    fn the_restore_choices_say_what_they_do() {
        assert_eq!(t(Lang::Fr, Key::RestoreMine), "Mes curseurs d'avant");
        assert_eq!(t(Lang::Fr, Key::RestoreWindows), "Curseurs Windows par défaut");
    }

    #[test]
    fn errors_are_plain_words() {
        let full = LibError::Io(std::io::Error::from_raw_os_error(112));
        assert_eq!(error(Lang::Fr, &full), "Le disque est plein. Rien n'a été installé.");
        assert!(error(Lang::En, &LibError::BadCursor("Link.cur".into())).contains("Link.cur"));
        let offline = LibError::Download(DownloadError::Network("dns".into()));
        assert!(error(Lang::Fr, &offline).starts_with("Téléchargement impossible"));
    }
}
