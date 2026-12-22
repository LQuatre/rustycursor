//! The row of pictures on a card.

use std::collections::BTreeMap;
use std::path::PathBuf;

use cursor_core::{render, role::Role};

/// The cursors on a card, from left to right.
pub const SHOWN: [Role; 6] = [
    Role::Arrow,
    Role::Hand,
    Role::IBeam,
    Role::Wait,
    Role::SizeAll,
    Role::No,
];
/// Drawn at twice the size it is shown at, for screens with a higher scale.
pub const CELL: u32 = 64;

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The pack's cursors side by side on a clear background; `None` if none of them can be drawn.
pub fn strip(files: &BTreeMap<Role, PathBuf>) -> Option<Picture> {
    let (width, height) = (CELL * SHOWN.len() as u32, CELL);
    let mut rgba = vec![0; (width * height * 4) as usize];
    let mut any = false;
    for (place, role) in SHOWN.iter().enumerate() {
        let Some(cell) = files.get(role).and_then(|p| render::render_file(p, CELL)) else {
            continue;
        };
        any = true;
        let (row, left) = (CELL as usize * 4, place * CELL as usize * 4);
        for (y, line) in cell.chunks(row).enumerate() {
            let start = y * width as usize * 4 + left;
            rgba[start..start + row].copy_from_slice(line);
        }
    }
    any.then_some(Picture { width, height, rgba })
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

    fn visible(p: &Picture, place: u32) -> bool {
        let cell = |x: u32, y: u32| p.rgba[((y * p.width + place * CELL + x) * 4 + 3) as usize];
        (0..CELL).any(|y| (0..CELL).any(|x| cell(x, y) > 200))
    }

    #[test]
    fn a_cur_and_an_ani_stand_in_their_places() {
        let files = [
            (Role::Arrow, windows("aero_arrow.cur")),
            (Role::Wait, windows("aero_busy.ani")),
        ]
        .into();
        let p = strip(&files).unwrap();
        assert_eq!(
            (p.width, p.height, p.rgba.len()),
            (6 * CELL, CELL, (6 * CELL * CELL * 4) as usize)
        );
        let shown: Vec<_> = (0..6).filter(|i| visible(&p, *i)).collect();
        assert_eq!(shown, [0, 3]);
        assert_eq!((SHOWN[0], SHOWN[3]), (Role::Arrow, Role::Wait));
    }

    #[test]
    fn nothing_to_draw_is_no_picture() {
        assert!(strip(&[(Role::Arrow, windows("nothing.cur"))].into()).is_none());
        assert!(strip(&BTreeMap::new()).is_none());
    }
}
