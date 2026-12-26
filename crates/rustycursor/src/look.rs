//! Reads rustyfiles' `look.json` (theme, colours, accent, font, text size, language and window material).
//!
//! When started by rustyfiles, its path is in `RUSTYFILES_LOOK`. When started on its own from inside
//! the add-ons folder (`<add-ons>\rustycursor\<version>\rustycursor.exe`), we fall back to
//! `<add-ons>\look.json` if it exists.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{Hsla, Rgba, WindowBackgroundAppearance, hsla, px};
use serde::Deserialize;

/// Base rem size in px at `text_percent == 100` (gpui-component's default).
const BASE_REM: f32 = 16.0;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Look {
    pub version: u32,
    /// `light`, `dark` or `black`.
    pub theme: Option<String>,
    /// The language rustyfiles is currently displaying (e.g. `en`, `fr`, `de`).
    pub language: Option<String>,
    pub accent: Option<String>,
    pub font: Option<String>,
    pub text_percent: Option<u32>,
    /// `mica`, `mica_alt`, `acrylic`, `solid` or `glass`.
    pub material: Option<String>,
    pub glass: Option<GlassValues>,
    pub colors: LookColors,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GlassValues {
    pub frost: u8,
    pub tint: u8,
    pub refraction: u8,
    pub saturation: u8,
    pub surface: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LookColors {
    pub window: Option<String>,
    pub sidebar: Option<String>,
    pub content: Option<String>,
    pub card: Option<String>,
    pub text: Option<String>,
    pub text_secondary: Option<String>,
    pub text_tertiary: Option<String>,
    pub border: Option<String>,
    pub divider: Option<String>,
    pub accent: Option<String>,
    pub accent_text: Option<String>,
    pub hover: Option<String>,
    pub pressed: Option<String>,
    pub selection: Option<String>,
    pub danger: Option<String>,
}

/// File metadata stamp used to detect changes without re-parsing on every poll.
pub type Stamp = (u64, Option<SystemTime>);

/// Locates `look.json`: `RUSTYFILES_LOOK` first, else two folders above `exe`'s folder if present.
pub fn locate(env_path: Option<PathBuf>, exe: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = env_path.filter(|p| !p.as_os_str().is_empty()) {
        return Some(p);
    }
    let fallback = exe?.parent()?.parent()?.parent()?.join("look.json");
    fallback.is_file().then_some(fallback)
}

/// Reads the current metadata stamp for `path`.
pub fn stamp(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()))
}

/// Reads and parses `look.json`. Returns `None` if missing or unreadable (e.g. mid-write).
pub fn read(path: &Path) -> Option<Look> {
    let bytes = std::fs::read(path).ok()?;
    parse(&bytes)
}

pub fn parse(bytes: &[u8]) -> Option<Look> {
    serde_json::from_slice(bytes).ok()
}

/// Parses `#RRGGBB` or `#RRGGBBAA` into an `Hsla` colour.
pub fn parse_hex(s: &str) -> Option<Hsla> {
    let hex = s.trim().strip_prefix('#')?;
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    let (r, g, b, a) = match hex.len() {
        6 if hex.is_ascii() => (byte(0)?, byte(2)?, byte(4)?, 255),
        8 if hex.is_ascii() => (byte(0)?, byte(2)?, byte(4)?, byte(6)?),
        _ => return None,
    };
    Some(
        Rgba {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: f32::from(a) / 255.0,
        }
        .into(),
    )
}

impl Look {
    pub fn is_dark(&self) -> bool {
        !matches!(self.theme.as_deref(), Some("light"))
    }

    pub fn is_black(&self) -> bool {
        matches!(self.theme.as_deref(), Some("black"))
    }

    pub fn theme_mode(&self) -> ThemeMode {
        if self.is_dark() {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        }
    }

    /// True when rustyfiles asks for HyperGlass (never on the opaque `black` theme).
    pub fn wants_glass(&self) -> bool {
        !self.is_black() && matches!(self.material.as_deref(), Some("glass"))
    }

    /// The `WindowBackgroundAppearance` to use right now. While HyperGlass is starting (or if it
    /// failed), fall back to Acrylic (`Blurred`).
    pub fn background_appearance(&self, glass_running: bool) -> WindowBackgroundAppearance {
        if self.is_black() {
            return WindowBackgroundAppearance::Opaque;
        }
        match self.material.as_deref() {
            Some("glass") if glass_running => WindowBackgroundAppearance::Transparent,
            Some("glass" | "acrylic") => WindowBackgroundAppearance::Blurred,
            Some("mica") => WindowBackgroundAppearance::MicaBackdrop,
            Some("mica_alt") => WindowBackgroundAppearance::MicaAltBackdrop,
            _ => WindowBackgroundAppearance::Opaque,
        }
    }

    /// Scaled root rem size in pixels (`text_percent` clamped to `50..=200`).
    pub fn rem_size(&self) -> f32 {
        let pct = self.text_percent.unwrap_or(100).clamp(50, 200);
        BASE_REM * (pct as f32 / 100.0)
    }

    pub fn glass_params(&self) -> [u8; 5] {
        match self.glass {
            Some(g) => [
                g.frost.min(100),
                g.tint.min(100),
                g.refraction.min(100),
                g.saturation.min(100),
                g.surface.min(100),
            ],
            None => [52, 50, 67, 62, 50],
        }
    }

    /// `colors.window` and `colors.content` for what is behind the window now. The file gives them at the strength made for Mica and
    /// Acrylic; over HyperGlass rustyfiles lays them at the strength of `surface` instead.
    fn washes(&self, glass_running: bool) -> (Option<Hsla>, Option<Hsla>) {
        let col = |v: &Option<String>| v.as_deref().and_then(parse_hex);
        let (window, content) = (col(&self.colors.window), col(&self.colors.content));
        if !(glass_running && self.wants_glass()) {
            return (window, content);
        }
        let [.., surface] = self.glass_params();
        let (w, c) = glass_washes(self.is_dark(), surface);
        (window.map(|h| Hsla { a: w, ..h }), content.map(|h| Hsla { a: c, ..h }))
    }

    /// Applies this look's colours, font and text size onto gpui-component's `Theme`.
    pub fn apply_to_theme(&self, t: &mut Theme, glass_running: bool) {
        let dark = self.is_dark();
        let (window, content) = self.washes(glass_running);
        let col = |v: &Option<String>| v.as_deref().and_then(parse_hex);

        if let Some(font) = self.font.as_deref().map(str::trim).filter(|f| !f.is_empty()) {
            t.font_family = font.to_owned().into();
        }
        t.font_size = px(self.rem_size());

        let c = &mut t.colors;
        if self.is_black() {
            c.background = hsla(0., 0., 0., 1.);
            c.title_bar = hsla(0., 0., 0., 1.);
        } else if let Some(bg) = window {
            c.background = bg;
            c.title_bar = if matches!(self.material.as_deref(), Some("solid") | None) {
                bg
            } else {
                // (the title bar blends this with the background: clear black would darken it)
                Hsla { a: 0., ..bg }
            };
        }
        if let Some(fg) = col(&self.colors.text) {
            c.foreground = fg;
            c.accent_foreground = fg;
            c.secondary_foreground = fg;
            c.popover_foreground = fg;
        }
        if let Some(sec) = col(&self.colors.text_secondary) {
            c.muted_foreground = sec;
        }
        if let Some(card) = col(&self.colors.card) {
            c.secondary = card;
            // keep floating menus/popovers opaque so text remains readable over glass
            c.popover = Hsla { a: 1.0, ..card };
        }
        if let Some(content) = content {
            c.muted = content;
        } else if let Some(card) = col(&self.colors.card) {
            c.muted = card;
        }
        if let Some(border) = col(&self.colors.border) {
            c.border = border;
            c.input = border;
        }
        if let Some(divider) = col(&self.colors.divider) {
            c.title_bar_border = divider;
        }
        if let Some(hover) = col(&self.colors.hover) {
            c.accent = hover;
            c.secondary_hover = hover;
            c.list_hover = hover;
        }
        if let Some(pressed) = col(&self.colors.pressed) {
            c.secondary_active = pressed;
        }
        if let Some(selection) = col(&self.colors.selection) {
            c.selection = selection;
            c.list_active = selection;
        }
        if let Some(danger) = col(&self.colors.danger) {
            c.danger = danger;
        }
        if let Some(accent) = col(&self.colors.accent).or_else(|| col(&self.accent)) {
            let hover = shade(accent, if dark { 0.06 } else { -0.05 });
            let active = shade(accent, if dark { -0.06 } else { -0.10 });
            c.primary = accent;
            c.button_primary = accent;
            c.primary_hover = hover;
            c.button_primary_hover = hover;
            c.primary_active = active;
            c.button_primary_active = active;
            c.ring = accent;
            c.progress_bar = accent;
            c.link = accent;
        }
        if let Some(accent_text) = col(&self.colors.accent_text) {
            c.primary_foreground = accent_text;
            c.button_primary_foreground = accent_text;
        }
    }
}

/// The alpha of the window's and the content's wash over HyperGlass for `surface` (0 to 100), as rustyfiles works it out
/// (`glass_washes` in its `theme.rs`): none at 0, its usual veil at 50, the strength made for Mica at 100.
fn glass_washes(dark: bool, surface: u8) -> (f32, f32) {
    let ((w50, c50), (w100, c100)) = if dark {
        ((0.18, 0.22), (0.40, 0.45))
    } else {
        ((0.20, 0.35), (0.30, 0.50))
    };
    let at = f32::from(surface.min(100)) / 50.;
    let between = |a: f32, b: f32, t: f32| a * (1. - t) + b * t;
    if at <= 1. {
        (between(0., w50, at), between(0., c50, at))
    } else {
        (between(w50, w100, at - 1.), between(c50, c100, at - 1.))
    }
}

fn shade(c: Hsla, delta_l: f32) -> Hsla {
    Hsla {
        l: (c.l + delta_l).clamp(0.0, 1.0),
        ..c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r##"{
  "version": 1,
  "theme": "dark",
  "theme_setting": "system",
  "language": "fr",
  "accent": "#29F7FF",
  "font": "Segoe UI Variable Text",
  "text_percent": 112,
  "material": "glass",
  "glass": { "frost": 40, "tint": 50, "refraction": 60, "saturation": 70, "surface": 80 },
  "unknown_future_field": true,
  "colors": {
    "window": "#20202066",
    "sidebar": "#00000000",
    "content": "#14141473",
    "card": "#2C2C2C",
    "text": "#FFFFFFF0",
    "text_secondary": "#FFFFFFB3",
    "text_tertiary": "#FFFFFF75",
    "border": "#FFFFFF14",
    "divider": "#FFFFFF12",
    "accent": "#29F7FF",
    "accent_text": "#000000E6",
    "hover": "#FFFFFF0F",
    "pressed": "#FFFFFF1A",
    "selection": "#FFFFFF16",
    "danger": "#FF99A4"
  }
}"##;

    #[test]
    fn parses_docs_example_and_ignores_unknown_fields() {
        let look = parse(EXAMPLE.as_bytes()).unwrap();
        assert_eq!(look.version, 1);
        assert!(look.is_dark());
        assert!(!look.is_black());
        assert!(look.wants_glass());
        assert_eq!(look.language.as_deref(), Some("fr"));
        assert_eq!(look.font.as_deref(), Some("Segoe UI Variable Text"));
        assert_eq!(look.glass_params(), [40, 50, 60, 70, 80]);
        assert_eq!(look.rem_size(), 16.0 * 1.12);
        assert_eq!(look.background_appearance(false), WindowBackgroundAppearance::Blurred);
        assert_eq!(
            look.background_appearance(true),
            WindowBackgroundAppearance::Transparent
        );
    }

    #[test]
    fn black_theme_forces_opaque_and_disables_glass() {
        let look = parse(br#"{"theme":"black","material":"glass","glass":null}"#).unwrap();
        assert!(look.is_dark());
        assert!(look.is_black());
        assert!(!look.wants_glass());
        assert_eq!(look.background_appearance(true), WindowBackgroundAppearance::Opaque);
    }

    #[test]
    fn maps_all_materials() {
        let app = |m: &str| {
            let l = Look {
                theme: Some("dark".into()),
                material: Some(m.into()),
                ..Look::default()
            };
            l.background_appearance(true)
        };
        assert_eq!(app("mica"), WindowBackgroundAppearance::MicaBackdrop);
        assert_eq!(app("mica_alt"), WindowBackgroundAppearance::MicaAltBackdrop);
        assert_eq!(app("acrylic"), WindowBackgroundAppearance::Blurred);
        assert_eq!(app("solid"), WindowBackgroundAppearance::Opaque);
        assert_eq!(app("glass"), WindowBackgroundAppearance::Transparent);
    }

    #[test]
    fn surface_sets_the_washes_only_over_running_glass() {
        let look = parse(EXAMPLE.as_bytes()).unwrap();
        let alphas = |glass_running| {
            let (window, content) = look.washes(glass_running);
            [window, content].map(|c| (c.unwrap().a * 100.).round() as i32)
        };
        // Acrylic, while the glass starts or after it failed: as the file says
        assert_eq!(alphas(false), [40, 45]);
        assert_eq!(alphas(true), [31, 36]);
    }

    #[test]
    fn washes_are_those_of_rustyfiles() {
        assert_eq!(glass_washes(true, 0), (0., 0.));
        assert_eq!(glass_washes(true, 50), (0.18, 0.22));
        assert_eq!(glass_washes(false, 50), (0.20, 0.35));
        assert_eq!(glass_washes(true, 100), (0.40, 0.45));
        assert_eq!(glass_washes(false, 100), (0.30, 0.50));
    }

    #[test]
    fn parses_hex_colours() {
        let solid = parse_hex("#29F7FF").unwrap();
        assert_eq!(solid.a, 1.0);
        let clear = parse_hex("#20202066").unwrap();
        assert!((clear.a - (0x66 as f32 / 255.0)).abs() < 0.001);
        assert!(parse_hex("29F7FF").is_none());
        assert!(parse_hex("#12345").is_none());
        assert!(parse_hex("#ZZZZZZ").is_none());
    }

    #[test]
    fn locates_look_from_env_or_relative_to_exe() {
        let env = PathBuf::from("/custom/look.json");
        assert_eq!(locate(Some(env.clone()), None), Some(env));

        let d = tempfile::tempdir().unwrap();
        let look_file = d.path().join("look.json");
        let exe = d.path().join("rustycursor").join("0.1.2").join("rustycursor.exe");
        assert_eq!(locate(None, Some(&exe)), None);
        std::fs::write(&look_file, b"{}").unwrap();
        assert_eq!(locate(None, Some(&exe)), Some(look_file));
    }

    #[test]
    fn rem_size_is_clamped() {
        let small = Look {
            text_percent: Some(10),
            ..Look::default()
        };
        let large = Look {
            text_percent: Some(500),
            ..Look::default()
        };
        assert_eq!(small.rem_size(), 8.0);
        assert_eq!(large.rem_size(), 32.0);
    }
}
