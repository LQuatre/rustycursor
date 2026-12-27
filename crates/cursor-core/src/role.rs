//! The 17 cursors Windows lets a user replace.

use serde::{Deserialize, Serialize};

/// A cursor of the Windows scheme, in the order a scheme lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Role {
    Arrow,
    Help,
    AppStarting,
    Wait,
    Crosshair,
    IBeam,
    NWPen,
    No,
    SizeNS,
    SizeWE,
    SizeNWSE,
    SizeNESW,
    SizeAll,
    UpArrow,
    Hand,
    Pin,
    Person,
}

impl Role {
    pub const ALL: [Role; 17] = [
        Role::Arrow,
        Role::Help,
        Role::AppStarting,
        Role::Wait,
        Role::Crosshair,
        Role::IBeam,
        Role::NWPen,
        Role::No,
        Role::SizeNS,
        Role::SizeWE,
        Role::SizeNWSE,
        Role::SizeNESW,
        Role::SizeAll,
        Role::UpArrow,
        Role::Hand,
        Role::Pin,
        Role::Person,
    ];

    /// The value's name under `Control Panel\Cursors`.
    pub fn reg_name(self) -> &'static str {
        match self {
            Role::Arrow => "Arrow",
            Role::Help => "Help",
            Role::AppStarting => "AppStarting",
            Role::Wait => "Wait",
            Role::Crosshair => "Crosshair",
            Role::IBeam => "IBeam",
            Role::NWPen => "NWPen",
            Role::No => "No",
            Role::SizeNS => "SizeNS",
            Role::SizeWE => "SizeWE",
            Role::SizeNWSE => "SizeNWSE",
            Role::SizeNESW => "SizeNESW",
            Role::SizeAll => "SizeAll",
            Role::UpArrow => "UpArrow",
            Role::Hand => "Hand",
            Role::Pin => "Pin",
            Role::Person => "Person",
        }
    }

    /// The role a registry value names (Windows ignores case); `None` for names Windows does not use.
    pub fn from_reg_name(name: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.reg_name().eq_ignore_ascii_case(name))
    }

    /// The role a cursor file's name suggests: the usual names, misspellings found in published packs included, and the
    /// registry's own.
    pub fn from_file_name(file: &str) -> Option<Role> {
        let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
        let key: String = stem
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .collect();
        Some(match key.as_str() {
            "pointer" | "default" | "normal" | "normalselect" | "arrow" => Role::Arrow,
            "help" | "helpselect" => Role::Help,
            "work" | "working" | "workinginbackground" | "appstarting" => Role::AppStarting,
            "busy" | "wait" => Role::Wait,
            "cross" | "crosshair" | "precision" | "precisionselect" => Role::Crosshair,
            "text" | "ibeam" | "beam" | "textselect" => Role::IBeam,
            "handwriting" | "nwpen" | "pen" => Role::NWPen,
            "unavailable" | "unavailiable" | "no" => Role::No,
            "vert" | "vertical" | "verticalresize" | "ns" => Role::SizeNS,
            "horz" | "horizontal" | "horizontalresize" | "ew" => Role::SizeWE,
            "dgn1" | "dng1" | "diagonal1" | "diagonalresize1" | "nwse" => Role::SizeNWSE,
            "dgn2" | "dng2" | "diagonal2" | "diagonalresize2" | "nesw" => Role::SizeNESW,
            "move" | "sizeall" => Role::SizeAll,
            "alternate" | "alt" | "altselect" | "alternateselect" | "uparrow" | "up" => Role::UpArrow,
            "link" | "linkselect" | "hand" => Role::Hand,
            "pin" | "location" | "locationselect" => Role::Pin,
            "person" | "personselect" => Role::Person,
            _ => return Role::from_reg_name(&key),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_order() {
        let names: Vec<_> = Role::ALL.iter().map(|r| r.reg_name()).collect();
        assert_eq!(
            names,
            [
                "Arrow",
                "Help",
                "AppStarting",
                "Wait",
                "Crosshair",
                "IBeam",
                "NWPen",
                "No",
                "SizeNS",
                "SizeWE",
                "SizeNWSE",
                "SizeNESW",
                "SizeAll",
                "UpArrow",
                "Hand",
                "Pin",
                "Person"
            ]
        );
    }

    #[test]
    fn registry_names() {
        assert_eq!(Role::from_reg_name("crosshair"), Some(Role::Crosshair));
        for n in ["precisionhair", "Grab", "Pan", "Grabbing", "zoom-in"] {
            assert_eq!(Role::from_reg_name(n), None, "{n}");
        }
    }

    #[test]
    fn a_file_named_like_its_registry_value_has_that_role() {
        for r in Role::ALL {
            assert_eq!(Role::from_file_name(&format!("{}.cur", r.reg_name())), Some(r));
        }
    }

    #[test]
    fn file_names_seen_in_real_packs() {
        for (f, r) in [
            ("Dng1.cur", Role::SizeNWSE),
            ("Diagonal_2.cur", Role::SizeNESW),
            ("diagonal-resize-1.cur", Role::SizeNWSE),
            ("Unavailiable.cur", Role::No),
            ("normal-select.cur", Role::Arrow),
            ("Default.cur", Role::Arrow),
            ("Work.ani", Role::AppStarting),
            ("working-in-background.ani", Role::AppStarting),
            ("beam.cur", Role::IBeam),
            ("Text.cur", Role::IBeam),
            ("precision.cur", Role::Crosshair),
            ("alt-select.cur", Role::UpArrow),
            ("Link.cur", Role::Hand),
        ] {
            assert_eq!(Role::from_file_name(f), Some(r), "{f}");
        }
        assert_eq!(Role::from_file_name("Zoom-in.cur"), None);
    }
}
