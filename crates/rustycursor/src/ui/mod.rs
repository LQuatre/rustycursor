//! The window: what it knows, and the work it starts.

mod gallery;
mod import;
mod settings;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cursor_core::catalog::{self, Catalog, Family, Origin, Variant};
use cursor_core::library::{Installed, LibError, Library, Settings};
use cursor_core::registry::Scheme;
use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode, TitleBar, v_flex};
use gpui_kit::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;

use crate::cards::Active;
use crate::i18n::{self, Key, Lang};
use crate::import_model::ImportModel;
use crate::{pictures, trial, watch};
use cursor_core::cursor::Cursor;
use cursor_core::preview::{self, CELL, Picture, Preview};

/// Where the public list is.
const CATALOG_URL: &str = "https://raw.githubusercontent.com/LQuatre/rustycursor/main/packs.json";

/// What a running piece of work belongs to: a card's key, or the window itself.
type Place = String;
const WINDOW: &str = "";
const IMPORT: &str = "import";

/// The icon's orange, with a text colour that can be read on it.
const ACCENT: u32 = 0xEC6C38;
const ACCENT_HOVER: u32 = 0xF58253;
const ACCENT_PRESSED: u32 = 0xD45A29;
const ON_ACCENT: u32 = 0x1A0B05;

/// A card's pictures, ready to be shown.
pub struct Pictures {
    grid: Arc<RenderImage>,
    /// One turn of the busy cursor, a picture every `preview::TICK`.
    busy: Vec<Arc<RenderImage>>,
    arrow: Option<Vec<u8>>,
    hotspot: (u32, u32),
}

pub struct Main {
    lang: Lang,
    lib: Library,
    /// One change to the cursors at a time.
    turn: Arc<Mutex<()>>,
    catalog: Catalog,
    origin: Origin,
    packs: Vec<Installed>,
    schemes: Vec<Scheme>,
    active: Active,
    settings: Settings,
    /// The import screen, when it is shown.
    import: Option<ImportModel>,
    /// The variant picked on a family's card, by family id.
    chosen: HashMap<String, usize>,
    /// Work under way, with the bytes that have arrived.
    busy: HashMap<Place, Arc<AtomicU64>>,
    errors: HashMap<Place, String>,
    pictures: HashMap<String, Option<Rc<Pictures>>>,
    /// The import screen's, by file.
    file_pictures: HashMap<String, Option<Arc<RenderImage>>>,
    /// Pictures that are no longer used: the window still has to free them.
    unused: Vec<Arc<RenderImage>>,
    /// Goes up at every `preview::TICK`, for the busy cursors.
    tick: usize,
    /// Animations are off in Windows: only the card under the mouse moves.
    calm: bool,
    /// The card whose arrow is on trial.
    trial: Option<String>,
    /// Pictures of packs that were listed after this version, by variant id.
    from_web: HashMap<String, Rc<Pictures>>,
    _appearance: Subscription,
}

impl Main {
    pub fn new(
        lib: Library,
        lang: Lang,
        dark: Option<bool>,
        import: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        follow_appearance(dark, window, cx);
        if let Some(handle) = native(window) {
            trial::attach(handle);
        }
        let _appearance = cx.observe_window_appearance(window, move |_, window, cx| {
            follow_appearance(dark, window, cx);
            cx.notify();
        });
        let mut main = Main {
            lang,
            turn: Arc::default(),
            catalog: Catalog::built_in(),
            origin: Origin::Online,
            packs: Vec::new(),
            schemes: Vec::new(),
            active: Active::Unknown,
            settings: Settings::default(),
            import: None,
            chosen: HashMap::new(),
            busy: HashMap::new(),
            errors: HashMap::new(),
            pictures: HashMap::new(),
            file_pictures: HashMap::new(),
            unused: Vec::new(),
            tick: 0,
            calm: false,
            trial: None,
            from_web: HashMap::new(),
            _appearance,
            lib,
        };
        main.refresh();
        main.read_catalog(cx);
        main.animate(window, cx);
        if let Some(path) = import {
            main.open_import(path, cx);
        }
        if main.settings.follow_theme {
            main.run(WINDOW, cx, |lib, _| Ok(watch::keep_current(lib)?));
        }
        main
    }

    fn t(&self, key: Key) -> &'static str {
        i18n::t(self.lang, key)
    }

    /// Moves the busy cursors on, as long as someone may be looking.
    fn animate(&self, window: &Window, cx: &mut Context<Self>) {
        let tick = Duration::from_millis(preview::TICK.into());
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(tick).await;
                // (the first turns may come before the window is ready: only its end stops this)
                let Some(main) = this.upgrade() else { break };
                let _ = cx.update(|window, cx| {
                    let looked_at = window.is_window_active();
                    main.update(cx, |this, cx| {
                        this.calm = trial::calm();
                        if looked_at && this.import.is_none() && (!this.calm || this.trial.is_some()) {
                            this.tick = this.tick.wrapping_add(1);
                            cx.notify();
                        }
                    })
                });
            }
        })
        .detach();
    }

    /// The mouse came over a card, or left it.
    fn hover(&mut self, card: &str, over: bool, pictures: Option<&Pictures>, window: &Window) {
        if over {
            let arrow = pictures.and_then(|p| Some((p.arrow.as_ref()?, p.hotspot)));
            let cursor = arrow
                .zip(native(window))
                .and_then(|((rgba, hotspot), window)| Cursor::new(rgba, CELL, trial::side(window), hotspot));
            self.trial = cursor.is_some().then(|| card.to_owned());
            trial::show(cursor.map(Rc::new));
        } else if self.trial.as_deref() == Some(card) {
            // (the next card may have said it is under the mouse before this one says it no longer is)
            self.trial = None;
            trial::show(None);
        }
    }

    /// The built-in list shows at once; the one on the web replaces it when it has come.
    fn read_catalog(&mut self, cx: &mut Context<Self>) {
        let cache = self.lib.root().join("packs.json");
        let read = cx.background_spawn(async move { catalog::load(CATALOG_URL, &cache) });
        cx.spawn(async move |this, cx| {
            let (catalog, origin) = read.await;
            this.update(cx, |this, cx| {
                (this.catalog, this.origin) = (catalog, origin);
                this.refresh();
                this.read_pictures(cx);
                cx.notify();
            })
        })
        .detach();
    }

    /// Gets the pictures this version does not have.
    fn read_pictures(&self, cx: &mut Context<Self>) {
        let folder = self.lib.root().join("previews");
        let variants = self.catalog.families.iter().flat_map(|f| &f.variants);
        for (id, url) in variants.filter_map(|v| Some((v.id.clone(), v.preview.clone()?))) {
            if pictures::built_in(&id).is_some() {
                continue;
            }
            let (folder, name) = (folder.clone(), id.clone());
            let read = cx.background_spawn(async move { pictures::from_web(&name, &url, &folder) });
            cx.spawn(async move |this, cx| {
                if let Some(picture) = read.await.and_then(|p| Pictures::new(p).map(Rc::new)) {
                    let _ = this.update(cx, |this, cx| {
                        this.from_web.insert(id, picture);
                        cx.notify();
                    });
                }
            })
            .detach();
        }
    }

    /// Reads again what is installed and in use.
    fn refresh(&mut self) {
        self.packs = self.lib.list();
        self.settings = self.lib.settings();
        let ours = self.lib.root().join("packs");
        self.schemes = self.lib.key().schemes();
        // (our packs are listed as schemes too: they have their own cards)
        self.schemes.retain(|s| !s.files.values().any(|p| p.starts_with(&ours)));
        let mut seen = HashSet::new();
        self.schemes.retain(|s| seen.insert(s.name.clone()));
        self.active = match (self.lib.active(), self.lib.key().active_name()) {
            (Some(id), _) => Active::Pack(id),
            (None, Some(name)) if self.schemes.iter().any(|s| s.name == name) => Active::Scheme(name),
            _ => Active::Unknown,
        };
        // (what is listed looks the same; what is on this PC may have changed)
        self.forget_pictures("pack:");
        self.forget_pictures("scheme:");
    }

    /// Runs `work` off the interface thread. A second click while it runs is ignored.
    fn run(
        &mut self,
        place: &str,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Library, &AtomicU64) -> Result<(), LibError> + Send + 'static,
    ) {
        if self.busy.contains_key(place) {
            return;
        }
        let place = place.to_owned();
        let arrived = Arc::new(AtomicU64::new(0));
        self.errors.clear();
        self.busy.insert(place.clone(), arrived.clone());
        let (lib, turn) = (self.lib.clone(), self.turn.clone());
        let done = cx.background_spawn(async move {
            let _turn = turn.lock().unwrap_or_else(|e| e.into_inner());
            work(&lib, &arrived)
        });
        cx.spawn(async move |this, cx| {
            let result = done.await;
            this.update(cx, |this, cx| {
                this.busy.remove(&place);
                match result {
                    Err(e) => {
                        this.errors.insert(place, i18n::error(this.lang, &e));
                    }
                    Ok(()) if place == IMPORT => this.import = None,
                    Ok(()) => {}
                }
                this.refresh();
                cx.notify();
            })
        })
        .detach();
        self.follow_progress(cx);
        cx.notify();
    }

    /// Draws the window again while work is under way, for its progress.
    fn follow_progress(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                let more = this.update(cx, |this, cx| {
                    cx.notify();
                    !this.busy.is_empty()
                });
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn install(&mut self, place: &str, family: Family, variant: Variant, cx: &mut Context<Self>) {
        self.run(place, cx, move |lib, arrived| {
            let pack = lib.install(&family, &variant, &|n| arrived.store(n, Ordering::Relaxed))?;
            lib.apply(&pack.id)
        });
    }

    /// A card's picture, drawn once.
    fn picture(&mut self, key: String, draw: impl FnOnce() -> Option<Preview>) -> Option<Rc<Pictures>> {
        self.pictures
            .entry(key)
            .or_insert_with(|| draw().and_then(Pictures::new).map(Rc::new))
            .clone()
    }

    fn file_picture(&mut self, key: String, draw: impl FnOnce() -> Option<Picture>) -> Option<Arc<RenderImage>> {
        self.file_pictures
            .entry(key)
            .or_insert_with(|| draw().and_then(image))
            .clone()
    }

    fn forget_pictures(&mut self, kind: &str) {
        let cards = self.pictures.extract_if(|k, _| k.starts_with(kind));
        for p in cards.filter_map(|(_, p)| p) {
            self.unused.push(p.grid.clone());
            self.unused.extend(p.busy.iter().cloned());
        }
        let files = self.file_pictures.extract_if(|k, _| k.starts_with(kind));
        self.unused.extend(files.filter_map(|(_, p)| p));
    }
}

impl Pictures {
    fn new(p: Preview) -> Option<Self> {
        let cell = |rgba| {
            image(Picture {
                width: CELL,
                height: CELL,
                rgba,
            })
        };
        Some(Pictures {
            arrow: p.arrow(),
            hotspot: p.hotspot,
            grid: image(p.grid)?,
            busy: p.busy.into_iter().filter_map(cell).collect(),
        })
    }
}

/// Light or dark as `dark` says or as Windows is, with our own accent.
fn follow_appearance(dark: Option<bool>, window: &mut Window, cx: &mut App) {
    match dark {
        Some(true) => Theme::change(ThemeMode::Dark, Some(window), cx),
        Some(false) => Theme::change(ThemeMode::Light, Some(window), cx),
        None => Theme::sync_system_appearance(Some(window), cx),
    }
    Theme::update(cx, |t| {
        (t.primary, t.button_primary) = (rgb(ACCENT).into(), rgb(ACCENT).into());
        (t.primary_hover, t.button_primary_hover) = (rgb(ACCENT_HOVER).into(), rgb(ACCENT_HOVER).into());
        (t.primary_active, t.button_primary_active) = (rgb(ACCENT_PRESSED).into(), rgb(ACCENT_PRESSED).into());
        (t.primary_foreground, t.button_primary_foreground) = (rgb(ON_ACCENT).into(), rgb(ON_ACCENT).into());
    });
}

fn native(window: &Window) -> Option<HWND> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut _)),
        _ => None,
    }
}

fn image(p: Picture) -> Option<Arc<RenderImage>> {
    let mut bgra = p.rgba;
    bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|c| c.swap(0, 2));
    let frame = ImageFrame::from_bgra(p.width, p.height, bgra, Duration::ZERO).ok()?;
    Some(Arc::new(RenderImage::from_frames([frame])))
}

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for image in self.unused.drain(..) {
            cx.drop_image(image, Some(window));
        }
        if self.import.is_some() && self.trial.take().is_some() {
            trial::show(None);
        }
        let page = match self.import {
            Some(_) => self.import_screen(cx).into_any_element(),
            None => self.gallery(cx).into_any_element(),
        };
        v_flex()
            .size_full()
            .drag_over::<ExternalPaths>(|style, _, _, cx| style.bg(cx.theme().drop_target))
            .on_drop(cx.listener(|this, dropped: &ExternalPaths, _, cx| {
                if let Some(path) = dropped.paths().first() {
                    this.open_import(path.clone(), cx);
                }
            }))
            .child(TitleBar::new().child("rustycursor"))
            .child(page)
    }
}
