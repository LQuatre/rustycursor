//! The pictures on a card.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::{ani, render, role::Role};

/// The cursors on a card, row by row.
pub const SHOWN: [Role; 6] = [
    Role::Arrow,
    Role::Hand,
    Role::IBeam,
    Role::Wait,
    Role::SizeAll,
    Role::No,
];
pub const COLUMNS: u32 = 3;
pub const ROWS: u32 = 2;
/// Drawn larger than it is shown, for screens with a higher scale.
pub const CELL: u32 = 64;
/// The place of the busy cursor among `SHOWN`.
pub const BUSY: u32 = 3;
/// How long each picture of the busy cursor is shown, in milliseconds.
pub const TICK: u32 = 80;
pub const MAX_BUSY: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    /// `COLUMNS` x `ROWS` cells. The busy cursor's place is empty: it is drawn over it.
    pub grid: Picture,
    /// The busy cursor's pictures, one cell each, for one turn.
    pub busy: Vec<Vec<u8>>,
    /// The point of the arrow that clicks.
    pub hotspot: (u32, u32),
}

/// The pack's cursors on a clear background; `None` if none of them can be drawn.
pub fn draw(files: &BTreeMap<Role, PathBuf>) -> Option<Preview> {
    let mut grid = Picture::clear(COLUMNS * CELL, ROWS * CELL);
    let mut any = false;
    for (place, role) in SHOWN.iter().enumerate().filter(|(_, r)| **r != Role::Wait) {
        if let Some(cell) = files.get(role).and_then(|p| render::render_file(p, CELL)) {
            grid.put(place, &cell);
            any = true;
        }
    }
    let busy = files.get(&Role::Wait).and_then(|p| busy(p)).unwrap_or_default();
    let hotspot = files.get(&Role::Arrow).and_then(|p| render::hotspot(p, CELL));
    (any || !busy.is_empty()).then_some(Preview {
        grid,
        busy,
        hotspot: hotspot.filter(in_cell).unwrap_or_default(),
    })
}

fn busy(path: &Path) -> Option<Vec<Vec<u8>>> {
    let steps = std::fs::read(path).ok().and_then(|b| ani::steps(&b));
    let steps = steps.map_or(vec![0], |s| ani::at_ticks(&s, TICK, MAX_BUSY));
    // (a file that says more steps than it has still shows its first picture)
    render::render_steps(path, CELL, &steps).or_else(|| render::render_steps(path, CELL, &[0]))
}

fn in_cell(point: &(u32, u32)) -> bool {
    point.0 < CELL && point.1 < CELL
}

impl Picture {
    fn clear(width: u32, height: u32) -> Self {
        let rgba = vec![0; (width * height * 4) as usize];
        Picture { width, height, rgba }
    }

    /// The bytes of each line of the cell at `place`.
    fn lines(&self, place: usize) -> impl Iterator<Item = std::ops::Range<usize>> + use<> {
        let (width, place) = (self.width, place as u32);
        let (left, top) = (place % COLUMNS * CELL, place / COLUMNS * CELL);
        (0..CELL).map(move |y| {
            let start = (((top + y) * width + left) * 4) as usize;
            start..start + (CELL * 4) as usize
        })
    }

    fn put(&mut self, place: usize, cell: &[u8]) {
        for (line, from) in self.lines(place).zip(cell.chunks((CELL * 4) as usize)) {
            self.rgba[line].copy_from_slice(from);
        }
    }

    fn cell(&self, place: usize) -> Vec<u8> {
        self.lines(place).flat_map(|l| &self.rgba[l]).copied().collect()
    }
}

impl Preview {
    /// The arrow alone, one cell; `None` if the pack has none.
    pub fn arrow(&self) -> Option<Vec<u8>> {
        let cell = self.grid.cell(0);
        cell.iter().skip(3).step_by(4).any(|a| *a > 0).then_some(cell)
    }

    /// All of it as one picture: the grid, then the busy cursor's pictures in rows below.
    pub fn sheet(&self) -> Picture {
        let mut sheet = Picture::clear(self.grid.width, sheet_height(self.busy.len()));
        sheet.rgba[..self.grid.rgba.len()].copy_from_slice(&self.grid.rgba);
        for (i, cell) in self.busy.iter().enumerate() {
            sheet.put(SHOWN.len() + i, cell);
        }
        sheet
    }

    /// What `sheet` made; `None` if the picture does not have the shape for `busy` pictures.
    pub fn from_sheet(sheet: &Picture, busy: usize, hotspot: (u32, u32)) -> Option<Self> {
        let fits = busy <= MAX_BUSY && in_cell(&hotspot);
        if !fits || (sheet.width, sheet.height) != (COLUMNS * CELL, sheet_height(busy)) {
            return None;
        }
        let mut grid = Picture::clear(COLUMNS * CELL, ROWS * CELL);
        let len = grid.rgba.len();
        grid.rgba.copy_from_slice(sheet.rgba.get(..len)?);
        let busy = (0..busy).map(|i| sheet.cell(SHOWN.len() + i)).collect();
        Some(Preview { grid, busy, hotspot })
    }
}

/// The height of a sheet with `busy` pictures.
pub fn sheet_height(busy: usize) -> u32 {
    CELL * (ROWS + (busy as u32).div_ceil(COLUMNS))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL_BYTES: usize = (CELL * CELL * 4) as usize;

    fn windows(file: &str) -> PathBuf {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join("Cursors")
            .join(file)
    }

    fn some() -> Preview {
        let files = [
            (Role::Arrow, windows("aero_arrow.cur")),
            (Role::Wait, windows("aero_busy.ani")),
            (Role::No, windows("aero_unavail.cur")),
        ];
        draw(&files.into()).unwrap()
    }

    fn visible(p: &Picture, place: u32) -> bool {
        let (left, top) = (place % COLUMNS * CELL, place / COLUMNS * CELL);
        let alpha = |x: u32, y: u32| p.rgba[(((top + y) * p.width + left + x) * 4 + 3) as usize];
        (0..CELL).any(|y| (0..CELL).any(|x| alpha(x, y) > 200))
    }

    #[test]
    fn cursors_stand_in_their_places_and_the_busy_one_apart() {
        let p = some();
        assert_eq!((p.grid.width, p.grid.height), (3 * CELL, 2 * CELL));
        let shown: Vec<_> = (0..6).filter(|i| visible(&p.grid, *i)).collect();
        assert_eq!(shown, [0, 5]);
        assert_eq!(SHOWN[BUSY as usize], Role::Wait);
        assert!(p.busy.len() > 1 && p.busy.len() <= MAX_BUSY, "{}", p.busy.len());
        assert!(p.busy.iter().all(|b| b.len() == CELL_BYTES));
        assert_ne!(p.busy[0], p.busy[p.busy.len() / 2]);
    }

    #[test]
    fn a_busy_cursor_that_stands_still_has_one_picture() {
        let p = draw(&[(Role::Wait, windows("aero_arrow.cur"))].into()).unwrap();
        assert_eq!(p.busy.len(), 1);
        assert_eq!(p.arrow(), None);
    }

    #[test]
    fn the_arrow_can_be_taken_out() {
        let arrow = some().arrow().unwrap();
        assert_eq!(Some(arrow), render::render_file(&windows("aero_arrow.cur"), CELL));
    }

    #[test]
    fn a_sheet_gives_back_what_it_was_made_from() {
        let p = some();
        let sheet = p.sheet();
        assert_eq!((sheet.width, sheet.height), (3 * CELL, sheet_height(p.busy.len())));
        assert_eq!(Preview::from_sheet(&sheet, p.busy.len(), p.hotspot), Some(p.clone()));
        assert_eq!(Preview::from_sheet(&sheet, p.busy.len() + 3, p.hotspot), None);
        assert_eq!(Preview::from_sheet(&sheet, usize::MAX, p.hotspot), None);
        assert_eq!(Preview::from_sheet(&sheet, p.busy.len(), (CELL, 0)), None);
    }

    #[test]
    fn nothing_to_draw_is_no_picture() {
        assert!(draw(&[(Role::Arrow, windows("nothing.cur"))].into()).is_none());
        assert!(draw(&BTreeMap::new()).is_none());
    }
}
