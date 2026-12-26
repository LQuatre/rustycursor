#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod args;
mod cards;
mod glass;
mod i18n;
mod import_model;
mod look;
mod pictures;
mod trial;
mod ui;
mod watch;

use args::Task;
use cursor_core::library::{LibError, Library, Settings};
use cursor_core::registry::CursorKey;
use gpui_kit::component::TitleBar;
use gpui_kit::*;
use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};

/// The language of Windows' own interface.
fn language() -> i18n::Lang {
    let mut name = [0; 85];
    // SAFETY: the buffer has the longest length a locale name can have (LOCALE_NAME_MAX_LENGTH).
    let len = unsafe { LCIDToLocaleName(u32::from(GetUserDefaultUILanguage()), Some(&mut name), 0) };
    i18n::Lang::from_locale(&String::from_utf16_lossy(
        &name[..usize::try_from(len).unwrap_or(0).saturating_sub(1)],
    ))
}

fn run_task(task: Task, lib: &Library) -> Result<(), LibError> {
    match task {
        Task::Restore => {
            watch::give_up(lib)?;
            lib.restore_original()
        }
        Task::Follow(on) => {
            let settings = Settings {
                follow_theme: on,
                ..lib.settings()
            };
            watch::change(lib, &settings)
        }
    }
}

fn main() {
    // another data folder, for tests
    let root = std::env::var_os("RUSTYCURSOR_DATA").map_or_else(Library::default_root, Into::into);
    let args = args::read(std::env::args_os().skip(1));
    if args.watch {
        return watch::run(&Library::attach(root, CursorKey::real()));
    }
    if args.uninstall {
        let lib = Library::attach(root, CursorKey::real());
        let _ = lib.stop_following();
        let _ = watch::disable();
        let _ = lib.restore_original();
        return;
    }
    if let Some(task) = args.task {
        let done = run_task(task, &Library::attach(root, CursorKey::real()));
        std::process::exit(i32::from(done.is_err()));
    }
    let look_path = look::locate(
        std::env::var_os("RUSTYFILES_LOOK").map(Into::into),
        std::env::current_exe().ok().as_deref(),
    );
    let initial_look = look_path.as_deref().and_then(look::read);
    let window_background = initial_look
        .as_ref()
        .map_or(WindowBackgroundAppearance::Opaque, |l| l.background_appearance(false));
    let lang = initial_look
        .as_ref()
        .and_then(|l| l.language.as_deref())
        .or(args.lang.as_deref())
        .map_or_else(language, i18n::Lang::from_locale);
    let lib = Library::open(root, CursorKey::real()).expect("the data folder can be made");
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            let base = TitleBar::window_options();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(864.), px(680.)),
                    cx,
                ))),
                window_min_size: Some(size(px(560.), px(420.))),
                window_background,
                titlebar: base.titlebar.map(|t| TitlebarOptions {
                    title: Some("rustycursor".into()),
                    ..t
                }),
                ..base
            };
            let opening = gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| ui::Main::new(lib, lang, args.dark, look_path, initial_look, args.import, window, cx))
            });
            cx.spawn(async move |cx| {
                opening.await.expect("the window opens");
                cx.update(|cx| cx.activate(true));
            })
            .detach();
        });
}
