//! The interface's words, in English, French and Korean.

use cursor_core::archive::ArchiveError;
use cursor_core::download::DownloadError;
use cursor_core::library::LibError;
use cursor_core::registry::RegError;
use cursor_core::role::Role;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
    Ko,
}

impl Lang {
    pub fn from_locale(name: &str) -> Lang {
        let language = name.split(['-', '_']).next().unwrap_or_default();
        if language.eq_ignore_ascii_case("fr") {
            Lang::Fr
        } else if language.eq_ignore_ascii_case("ko") {
            Lang::Ko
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
    let (en, fr, ko) = match key {
        Key::InUse => ("In use", "Utilisé", "사용 중"),
        Key::OtherCursors => ("Other cursors", "Autres curseurs", "다른 커서"),
        Key::Restore => ("Restore", "Restaurer", "복원"),
        Key::RestoreMine => ("My earlier cursors", "Mes curseurs d'avant", "이전 커서"),
        Key::RestoreWindows => (
            "Windows' default cursors",
            "Curseurs Windows par défaut",
            "Windows 기본 커서",
        ),
        Key::Import => ("Import", "Importer", "가져오기"),
        Key::InstallAndApply => ("Install and apply", "Installer et appliquer", "설치 및 적용"),
        Key::Installing => ("Installing", "Installation", "설치 중"),
        Key::Apply => ("Apply", "Appliquer", "적용"),
        Key::Active => ("Active", "Actif", "적용됨"),
        Key::Remove => ("Remove", "Supprimer", "제거"),
        Key::OpenPage => ("Open the page", "Ouvrir la page", "페이지 열기"),
        Key::Source => ("Source", "Source", "출처"),
        Key::By => ("by", "par", "제작:"),
        Key::NoLicence => ("no licence stated", "licence non précisée", "라이선스 미표기"),
        Key::Imported => ("Imported by you", "Importé par toi", "사용자가 가져옴"),
        Key::OfWindows => ("Already on this PC", "Déjà sur ce PC", "이 PC에 이미 있음"),
        Key::LinkHint => (
            "Download it from the author's page, then import the file here.",
            "Télécharge-le sur la page de l'auteur, puis importe le fichier ici.",
            "제작자 페이지에서 다운로드한 뒤 여기로 파일을 가져오세요.",
        ),
        Key::Offline => (
            "No connection: showing the last known list.",
            "Pas de connexion : dernière liste connue.",
            "오프라인 상태: 마지막으로 불러온 목록을 표시해요.",
        ),
        Key::ImportZip => ("A .zip file…", "Un fichier .zip…", ".zip 파일…"),
        Key::ImportFolder => ("A folder…", "Un dossier…", "폴더…"),
        Key::ImportTitle => ("Check the cursors", "Vérifie les curseurs", "커서 확인"),
        Key::Cancel => ("Cancel", "Annuler", "취소"),
        Key::NeedsArrow => (
            "Choose a file for the arrow.",
            "Choisis un fichier pour la flèche.",
            "'기본 선택'(화살표) 커서 파일을 선택하세요.",
        ),
        Key::NoFile => ("None", "Aucun", "없음"),
        Key::FollowTheme => (
            "Follow Windows' light and dark theme",
            "Suivre le thème clair ou sombre de Windows",
            "Windows 라이트/다크 테마 따르기",
        ),
        Key::PackForLight => ("Light", "Clair", "라이트"),
        Key::PackForDark => ("Dark", "Sombre", "다크"),
        Key::NotChosen => ("choose", "à choisir", "선택"),
        Key::NoPackYet => (
            "Install a pack first.",
            "Installe d'abord un pack.",
            "먼저 커서 팩을 설치하세요.",
        ),
        Key::DropHere => (
            "Drop a zip or a folder to import it",
            "Dépose un zip ou un dossier pour l'importer",
            "가져올 zip 파일이나 폴더를 여기에 끌어다 놓으세요",
        ),
    };
    match lang {
        Lang::En => en,
        Lang::Fr => fr,
        Lang::Ko => ko,
    }
}

/// What a cursor is for.
pub fn role(lang: Lang, role: Role) -> &'static str {
    let (en, fr, ko) = match role {
        Role::Arrow => ("Arrow", "Flèche", "기본 선택"),
        Role::Help => ("Help", "Aide", "도움말 선택"),
        Role::AppStarting => (
            "Working in the background",
            "Travail en arrière-plan",
            "백그라운드 작업 중",
        ),
        Role::Wait => ("Busy", "Occupé", "사용 중"),
        Role::Crosshair => ("Precision", "Précision", "정밀 선택"),
        Role::IBeam => ("Text", "Texte", "텍스트 선택"),
        Role::NWPen => ("Handwriting", "Écriture manuscrite", "필기"),
        Role::No => ("Unavailable", "Non disponible", "사용할 수 없음"),
        Role::SizeNS => ("Resize, vertical", "Redimensionner, vertical", "수직 크기 조절"),
        Role::SizeWE => ("Resize, horizontal", "Redimensionner, horizontal", "수평 크기 조절"),
        Role::SizeNWSE => (
            "Resize, diagonal 1",
            "Redimensionner, diagonale 1",
            "대각선 크기 조절 1",
        ),
        Role::SizeNESW => (
            "Resize, diagonal 2",
            "Redimensionner, diagonale 2",
            "대각선 크기 조절 2",
        ),
        Role::SizeAll => ("Move", "Déplacer", "이동"),
        Role::UpArrow => ("Alternate", "Autre sélection", "대체 선택"),
        Role::Hand => ("Link", "Lien", "연결 선택"),
        Role::Pin => ("Location", "Lieu", "위치 선택"),
        Role::Person => ("Person", "Personne", "사람 선택"),
    };
    match lang {
        Lang::En => en,
        Lang::Fr => fr,
        Lang::Ko => ko,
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
            "디스크 공간이 부족해요. 아무것도 설치되지 않았어요.".into(),
        ),
        _ => (
            format!("A file could not be read or written: {e}"),
            format!("Un fichier n'a pas pu être lu ou écrit : {e}"),
            format!("파일을 읽거나 쓸 수 없어요: {e}"),
        ),
    };
    let (en, fr, ko) = match e {
        LibError::Download(DownloadError::Io(e)) | LibError::Archive(ArchiveError::Io(e)) | LibError::Io(e) => io(e),
        LibError::Download(DownloadError::Network(_)) => (
            "The download did not work. Check your connection, then try again.".into(),
            "Téléchargement impossible. Vérifie ta connexion, puis réessaie.".into(),
            "다운로드에 실패했어요. 네트워크 연결을 확인한 뒤 다시 시도하세요.".into(),
        ),
        LibError::Download(DownloadError::WrongFile) => (
            "The file is not the expected one. It was not installed.".into(),
            "Le fichier reçu n'est pas celui attendu. Il n'a pas été installé.".into(),
            "예상한 파일과 달라요. 설치되지 않았어요.".into(),
        ),
        LibError::Archive(ArchiveError::TooLarge) => (
            "This file is too large for a cursor pack.".into(),
            "Ce fichier est trop gros pour un pack de curseurs.".into(),
            "커서 팩으로 사용하기에는 파일 크기가 너무 커요.".into(),
        ),
        LibError::Archive(ArchiveError::UnsafePath(_)) => (
            "This zip tries to write outside its folder. It was refused.".into(),
            "Ce zip essaie d'écrire hors de son dossier. Il a été refusé.".into(),
            "이 zip 파일이 대상 폴더 바깥에 파일을 쓰려고 해서 거부되었어요.".into(),
        ),
        LibError::Archive(ArchiveError::Invalid(_)) => (
            "This is not a zip. Extract the archive first, then drop its folder here.".into(),
            "Ce n'est pas un zip. Extrais d'abord l'archive, puis dépose son dossier ici.".into(),
            "zip 파일이 아니에요. 압축을 먼저 푼 뒤 폴더를 여기에 끌어다 놓으세요.".into(),
        ),
        LibError::NoPack => (
            "No cursor pack was found in it.".into(),
            "Aucun pack de curseurs trouvé dedans.".into(),
            "커서 팩을 찾을 수 없어요.".into(),
        ),
        LibError::BadCursor(f) => (
            format!("Windows cannot read {f} as a cursor."),
            format!("Windows ne peut pas lire {f} comme un curseur."),
            format!("Windows에서 {f} 파일을 커서로 읽을 수 없어요."),
        ),
        LibError::NotFound(_) => (
            "This pack is no longer there.".into(),
            "Ce pack n'est plus là.".into(),
            "이 팩을 더 이상 찾을 수 없어요.".into(),
        ),
        LibError::Registry(RegError::MissingFile(f)) => (
            format!(
                "A file of this pack is missing: {}. Your cursors were not changed.",
                f.display()
            ),
            format!(
                "Il manque un fichier de ce pack : {}. Tes curseurs n'ont pas changé.",
                f.display()
            ),
            format!(
                "이 팩의 파일이 누락되었어요: {}. 커서가 변경되지 않았어요.",
                f.display()
            ),
        ),
        LibError::Registry(RegError::Windows(e)) => (
            format!("Windows refused the change: {e}"),
            format!("Windows a refusé le changement : {e}"),
            format!("Windows가 변경을 거부했어요: {e}"),
        ),
    };
    match lang {
        Lang::En => en,
        Lang::Fr => fr,
        Lang::Ko => ko,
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
        assert_eq!(Lang::from_locale("ko-KR"), Lang::Ko);
        assert_eq!(Lang::from_locale("ko_KR"), Lang::Ko);
        assert_eq!(Lang::from_locale("KO"), Lang::Ko);
        assert_eq!(Lang::from_locale("ko"), Lang::Ko);
        assert_eq!(Lang::from_locale("de-DE"), Lang::En);
        assert_eq!(Lang::from_locale(""), Lang::En);
    }

    #[test]
    fn the_restore_choices_say_what_they_do() {
        assert_eq!(t(Lang::Fr, Key::RestoreMine), "Mes curseurs d'avant");
        assert_eq!(t(Lang::Fr, Key::RestoreWindows), "Curseurs Windows par défaut");
        assert_eq!(t(Lang::Ko, Key::RestoreMine), "이전 커서");
        assert_eq!(t(Lang::Ko, Key::RestoreWindows), "Windows 기본 커서");
    }

    #[test]
    fn errors_are_plain_words() {
        let full = LibError::Io(std::io::Error::from_raw_os_error(112));
        assert_eq!(error(Lang::Fr, &full), "Le disque est plein. Rien n'a été installé.");
        assert_eq!(
            error(Lang::Ko, &full),
            "디스크 공간이 부족해요. 아무것도 설치되지 않았어요."
        );
        assert!(error(Lang::En, &LibError::BadCursor("Link.cur".into())).contains("Link.cur"));
        assert!(error(Lang::Ko, &LibError::BadCursor("Link.cur".into())).contains("Link.cur"));
        let offline = LibError::Download(DownloadError::Network("dns".into()));
        assert!(error(Lang::Fr, &offline).starts_with("Téléchargement impossible"));
        assert!(error(Lang::Ko, &offline).starts_with("다운로드에 실패했어요"));
    }
}
