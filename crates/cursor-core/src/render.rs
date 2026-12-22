//! Cursors as pictures.

use std::path::Path;

use windows::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    HGDIOBJ, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DI_NORMAL, DestroyCursor, DrawIconEx, GetIconInfo, HCURSOR, HICON, ICONINFO, IMAGE_CURSOR, LR_LOADFROMFILE,
    LoadCursorW, LoadImageW,
};
use windows::core::{HSTRING, PCWSTR};

use crate::role::Role;

/// A cursor file's picture (an animation's first), `size` x `size`, as RGBA bytes. `None` if Windows does not read it.
pub fn render_file(path: &Path, size: u32) -> Option<Vec<u8>> {
    render_steps(path, size, &[0])?.pop()
}

/// The pictures of an animation's `steps`, each as `render_file` gives it.
pub fn render_steps(path: &Path, size: u32, steps: &[u32]) -> Option<Vec<Vec<u8>>> {
    with_file(path, size, |cursor| {
        steps.iter().map(|step| render(cursor, size, *step)).collect()
    })
}

/// The point of the cursor that clicks, when it is drawn `size` x `size`.
pub fn hotspot(path: &Path, size: u32) -> Option<(u32, u32)> {
    with_file(path, size, hotspot_of)
}

fn with_file<T>(path: &Path, size: u32, read: impl FnOnce(HCURSOR) -> Option<T>) -> Option<T> {
    let side = size as i32;
    // SAFETY: the path is a valid string, and the cursor made from it is destroyed here, after its last use.
    unsafe {
        let image = LoadImageW(None, &HSTRING::from(path), IMAGE_CURSOR, side, side, LR_LOADFROMFILE).ok()?;
        let cursor = HCURSOR(image.0);
        let out = read(cursor);
        let _ = DestroyCursor(cursor);
        out
    }
}

pub(crate) fn hotspot_of(cursor: HCURSOR) -> Option<(u32, u32)> {
    let mut info = ICONINFO::default();
    // SAFETY: `info` lives through the call; the two bitmaps it receives are ours to delete.
    unsafe {
        GetIconInfo(HICON(cursor.0), &mut info).ok()?;
        let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
        let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
    }
    Some((info.xHotspot, info.yHotspot))
}

/// The picture of the cursor Windows shows now for `role`, 32 x 32.
pub fn render_in_use(role: Role) -> Option<Vec<u8>> {
    let id: u16 = match role {
        Role::Arrow => 32512,
        Role::IBeam => 32513,
        Role::Wait => 32514,
        Role::Crosshair => 32515,
        Role::UpArrow => 32516,
        Role::NWPen => 32631,
        Role::SizeNWSE => 32642,
        Role::SizeNESW => 32643,
        Role::SizeWE => 32644,
        Role::SizeNS => 32645,
        Role::SizeAll => 32646,
        Role::No => 32648,
        Role::Hand => 32649,
        Role::AppStarting => 32650,
        Role::Help => 32651,
        Role::Pin => 32671,
        Role::Person => 32672,
    };
    // SAFETY: a system cursor's number in place of a name; a shared cursor is not destroyed.
    unsafe { render(LoadCursorW(None, PCWSTR(id as usize as *const u16)).ok()?, 32, 0) }
}

/// Draws the cursor on black and on white: where the two differ it is clear.
pub(crate) fn render(cursor: HCURSOR, size: u32, step: u32) -> Option<Vec<u8>> {
    let (black, white) = (draw(cursor, size, step, 0x00)?, draw(cursor, size, step, 0xFF)?);
    let mut out = Vec::with_capacity(black.len());
    for (b, w) in black.as_chunks::<4>().0.iter().zip(white.as_chunks::<4>().0) {
        let clear = (0..3).map(|i| w[i].saturating_sub(b[i])).max().unwrap_or(0);
        let alpha = 255 - clear;
        // (the DIB is BGR, and its colours are already multiplied by the alpha)
        let colour = |i: usize| {
            if alpha == 0 {
                0
            } else {
                (u32::from(b[i]) * 255 / u32::from(alpha)).min(255) as u8
            }
        };
        out.extend([colour(2), colour(1), colour(0), alpha]);
    }
    Some(out)
}

fn draw(cursor: HCURSOR, size: u32, step: u32, background: u8) -> Option<Vec<u8>> {
    let side = size as i32;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let len = (size * size * 4) as usize;
    // SAFETY: `bits` points to the bitmap's `len` bytes from its creation to its deletion; everything made here is freed here.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let picture = bitmap.ok().and_then(|bitmap| {
            let old = SelectObject(dc, HGDIOBJ(bitmap.0));
            std::ptr::write_bytes(bits.cast::<u8>(), background, len);
            let drawn = DrawIconEx(dc, 0, 0, HICON(cursor.0), side, side, step, None, DI_NORMAL).is_ok();
            let picture = drawn.then(|| std::slice::from_raw_parts(bits.cast::<u8>(), len).to_vec());
            SelectObject(dc, old);
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            picture
        });
        let _ = DeleteDC(dc);
        picture
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn windows(file: &str) -> PathBuf {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join("Cursors")
            .join(file)
    }

    #[test]
    fn cursors_have_visible_and_clear_pixels() {
        for f in ["aero_arrow.cur", "aero_busy.ani"] {
            let rgba = render_file(&windows(f), 48).unwrap();
            assert_eq!(rgba.len(), 48 * 48 * 4);
            let alpha = rgba.iter().skip(3).step_by(4);
            assert!(alpha.clone().any(|a| *a > 200), "{f}");
            assert!(alpha.clone().any(|a| *a == 0), "{f}");
        }
    }

    #[test]
    fn an_arrow_is_white_with_a_dark_edge() {
        let rgba = render_file(&windows("aero_arrow.cur"), 32).unwrap();
        let solid: Vec<_> = rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 230).collect();
        assert!(solid.iter().any(|p| p[..3] == [255, 255, 255]));
        assert!(solid.iter().any(|p| p[..3].iter().all(|c| *c < 60)));
    }

    #[test]
    fn the_steps_of_an_animation_differ() {
        let steps = render_steps(&windows("aero_busy.ani"), 32, &[0, 4, 0]).unwrap();
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[0], steps[2]);
        assert_ne!(steps[0], steps[1]);
    }

    #[test]
    fn the_click_point_follows_the_size() {
        assert_eq!(hotspot(&windows("aero_arrow.cur"), 32), Some((0, 0)));
        let (small, large) = (
            hotspot(&windows("aero_move.cur"), 32),
            hotspot(&windows("aero_move.cur"), 64),
        );
        let (small, large) = (small.unwrap(), large.unwrap());
        assert!(
            small.0 > 4 && large.0 >= small.0 * 2 - 2 && large.0 <= small.0 * 2 + 2,
            "{small:?} {large:?}"
        );
        assert_eq!(hotspot(&windows("nothing.cur"), 32), None);
    }

    #[test]
    fn no_file_no_picture() {
        assert_eq!(render_file(&windows("nothing.cur"), 32), None);
    }

    #[test]
    fn every_cursor_in_use_can_be_drawn() {
        for r in Role::ALL {
            assert!(render_in_use(r).is_some(), "{r:?}");
        }
    }
}
