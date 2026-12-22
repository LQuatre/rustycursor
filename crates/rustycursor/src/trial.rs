//! A pack's arrow in place of the user's while the mouse is over its card. Only our window shows it: no setting changes.

use std::cell::RefCell;
use std::rc::Rc;

use cursor_core::cursor::Cursor;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    HTCLIENT, IDC_ARROW, LoadCursorW, SM_CXCURSOR, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SetCursor, SystemParametersInfoW, WM_NCDESTROY, WM_SETCURSOR,
};
use windows::core::BOOL;

const ID: usize = 1;

thread_local! {
    static SHOWN: RefCell<Option<Rc<Cursor>>> = const { RefCell::new(None) };
}

/// Lets `show` choose the cursor over `window`, which belongs to this thread.
pub fn attach(window: HWND) {
    // SAFETY: called on the window's thread; `answer` takes itself off when the window goes.
    let _ = unsafe { SetWindowSubclass(window, Some(answer), ID, 0) };
}

/// Shows `cursor` over our window, or the usual one again.
pub fn show(cursor: Option<Rc<Cursor>>) {
    // SAFETY: the new cursor is kept in SHOWN, and the old one is freed only after it has been replaced.
    unsafe {
        let handle = match &cursor {
            Some(c) => Some(c.handle()),
            None => LoadCursorW(None, IDC_ARROW).ok(),
        };
        let old = SHOWN.replace(cursor);
        SetCursor(handle);
        drop(old);
    }
}

/// The size cursors have on `window`'s screen, with the size chosen in Windows' accessibility settings.
pub fn side(window: HWND) -> u32 {
    let chosen = windows_registry::CURRENT_USER
        .open(r"Control Panel\Cursors")
        .and_then(|k| k.get_u32("CursorBaseSize"));
    // SAFETY: plain reads.
    let usual = unsafe { GetSystemMetricsForDpi(SM_CXCURSOR, GetDpiForWindow(window)) };
    scaled(u32::try_from(usual).unwrap_or(0), chosen.unwrap_or(32))
}

/// Whether animations are off in Windows' settings.
pub fn calm() -> bool {
    let mut on = BOOL(1);
    // SAFETY: this question is answered with one BOOL, written to `on`.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut on).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    asked.is_ok() && !on.as_bool()
}

fn scaled(usual: u32, chosen: u32) -> u32 {
    let usual = if usual == 0 { 32 } else { usual };
    (usual * chosen.clamp(32, 256) / 32).min(256)
}

unsafe extern "system" fn answer(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_SETCURSOR && l.0 as u32 & 0xFFFF == HTCLIENT {
        let handle = SHOWN.with_borrow(|s| s.as_ref().map(|c| c.handle()));
        if handle.is_some() {
            // SAFETY: SHOWN keeps this cursor alive.
            unsafe { SetCursor(handle) };
            return LRESULT(1);
        }
    }
    // SAFETY: the message goes on as it came.
    unsafe {
        if message == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(window, Some(answer), ID);
        }
        DefSubclassProc(window, message, w, l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_follows_the_screen_and_the_users_choice() {
        assert_eq!(scaled(32, 32), 32);
        assert_eq!(scaled(48, 32), 48);
        assert_eq!(scaled(32, 64), 64);
        assert_eq!(scaled(0, 0), 32);
        assert_eq!(scaled(64, u32::MAX), 256);
    }
}
