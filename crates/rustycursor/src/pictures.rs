//! Pictures of packs that are not installed: built in, or from the web for packs listed after this version.

use std::path::Path;

use cursor_core::download;
use cursor_core::preview::{CELL, COLUMNS, MAX_BUSY, Picture, Preview, sheet_height};

// `BUILT_IN: &[(&str, &[u8])]`, by id: the files of previews/
include!(concat!(env!("OUT_DIR"), "/previews.rs"));

const MAX_BYTES: u64 = 256 * 1024;

pub fn built_in(id: &str) -> Option<&'static [u8]> {
    BUILT_IN.iter().find(|(i, _)| *i == id).map(|(_, bytes)| *bytes)
}

/// The picture at `url`, kept in `folder` once it has come. Blocking.
pub fn from_web(id: &str, url: &str, folder: &Path) -> Option<Preview> {
    let kept = folder.join(format!("{id}.png"));
    if let Some(p) = std::fs::read(&kept).ok().and_then(|b| decode(&b)) {
        return Some(p);
    }
    let bytes = download::read(url, MAX_BYTES).ok()?;
    let picture = decode(&bytes)?;
    // (one that cannot be kept is read again the next time)
    let _ = std::fs::create_dir_all(folder);
    let _ = std::fs::write(kept, bytes);
    Some(picture)
}

/// Reads a sheet, as `examples/previews.rs` writes it. Its text says how many busy pictures it has, and the arrow's point.
pub fn decode(bytes: &[u8]) -> Option<Preview> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().ok()?;
    let (width, height) = (reader.info().width, reader.info().height);
    let rgba = (png::ColorType::Rgba, png::BitDepth::Eight);
    // (the size is checked before memory is taken for it)
    if width != COLUMNS * CELL || height > sheet_height(MAX_BUSY) || reader.output_color_type() != rgba {
        return None;
    }
    let texts = &reader.info().uncompressed_latin1_text;
    let text = &texts.iter().find(|t| t.keyword == "rustycursor")?.text;
    let numbers: Vec<u32> = text.split(' ').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let [busy, x, y] = numbers[..] else { return None };
    let mut pixels = vec![0; (width * height * 4) as usize];
    reader.next_frame(&mut pixels).ok()?;
    let sheet = Picture {
        width,
        height,
        rgba: pixels,
    };
    Preview::from_sheet(&sheet, busy as usize, (x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cursor_core::catalog::Catalog;

    #[test]
    fn every_listed_pack_has_a_built_in_picture() {
        for v in Catalog::built_in().families.iter().flat_map(|f| &f.variants) {
            let p = decode(built_in(&v.id).unwrap_or_else(|| panic!("no picture for {}", v.id))).unwrap();
            assert!(p.arrow().is_some(), "{}", v.id);
            assert!(p.busy.len() > 1, "{}", v.id);
            // (a left arrow clicks at its top left, a right one at its top right; Google's is a dot)
            assert!(p.hotspot.1 < CELL * 2 / 3, "{} {:?}", v.id, p.hotspot);
        }
        assert!(built_in("nothing").is_none());
    }

    #[test]
    fn only_a_picture_of_the_right_shape_is_shown() {
        assert!(decode(b"<html>").is_none());
        let mut small = Vec::new();
        let mut e = png::Encoder::new(&mut small, 1, 1);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&[0; 4]).unwrap();
        assert!(decode(&small).is_none());
    }

    #[test]
    fn a_kept_picture_needs_no_connection() {
        let d = tempfile::tempdir().unwrap();
        let bytes = built_in("bibata-modern-ice").unwrap();
        std::fs::write(d.path().join("new-pack.png"), bytes).unwrap();
        assert!(from_web("new-pack", "http://127.0.0.1:9/x.png", d.path()).is_some());
        assert!(from_web("other", "http://127.0.0.1:9/x.png", d.path()).is_none());
    }
}
