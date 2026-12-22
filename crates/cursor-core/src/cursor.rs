//! A cursor made from a picture, to show over our own window. It changes no setting of Windows.

use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HGDIOBJ};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyCursor, HCURSOR, ICONINFO};

pub struct Cursor(HCURSOR);

impl Cursor {
    /// `rgba` is `from` x `from`; the cursor is `side` x `side`. `hotspot` is a point of `rgba`.
    pub fn new(rgba: &[u8], from: u32, side: u32, hotspot: (u32, u32)) -> Option<Self> {
        if from == 0 || side == 0 || rgba.len() != (from * from * 4) as usize {
            return None;
        }
        let mut bgra = resize(rgba, from, side);
        bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
        // (one bit a pixel, each line on a whole number of 16 bits; the picture's alpha is what counts)
        let mask = vec![0u8; (side.div_ceil(16) * 2 * side) as usize];
        // SAFETY: both bitmaps are read from buffers of their size, and deleted after Windows has copied them.
        unsafe {
            let n = side as i32;
            let colour = CreateBitmap(n, n, 1, 32, Some(bgra.as_ptr().cast()));
            let mask = CreateBitmap(n, n, 1, 1, Some(mask.as_ptr().cast()));
            let info = ICONINFO {
                fIcon: false.into(),
                xHotspot: hotspot.0 * side / from,
                yHotspot: hotspot.1 * side / from,
                hbmMask: mask,
                hbmColor: colour,
            };
            let made = CreateIconIndirect(&info);
            let _ = DeleteObject(HGDIOBJ(colour.0));
            let _ = DeleteObject(HGDIOBJ(mask.0));
            Some(Cursor(HCURSOR(made.ok()?.0)))
        }
    }

    pub fn handle(&self) -> HCURSOR {
        self.0
    }
}

impl Drop for Cursor {
    fn drop(&mut self) {
        // SAFETY: made by `new`, and not used after this.
        let _ = unsafe { DestroyCursor(self.0) };
    }
}

/// `rgba` at another size, each pixel the mean of those it covers.
fn resize(rgba: &[u8], from: u32, side: u32) -> Vec<u8> {
    let scale = f64::from(from) / f64::from(side);
    // the source pixels a pixel covers, with how much of each
    let covered = |i: u32| {
        let (start, end) = (f64::from(i) * scale, f64::from(i + 1) * scale);
        (start as u32..from.min(end.ceil() as u32)).map(move |p| {
            let part = end.min(f64::from(p + 1)) - start.max(f64::from(p));
            (p, part)
        })
    };
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let (mut colour, mut alpha) = ([0.; 3], 0.);
            for (sy, h) in covered(y) {
                for (sx, w) in covered(x) {
                    let p = &rgba[((sy * from + sx) * 4) as usize..][..4];
                    let a = f64::from(p[3]) * w * h;
                    alpha += a;
                    (0..3).for_each(|i| colour[i] += f64::from(p[i]) * a);
                }
            }
            let mean = |c: f64| if alpha > 0. { (c / alpha).round() as u8 } else { 0 };
            out.extend(colour.map(mean));
            out.push((alpha / (scale * scale)).round() as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render;

    #[test]
    fn a_clear_neighbour_does_not_darken_an_edge() {
        // two red pixels and two clear ones make a half-clear red
        let from = [[255, 0, 0, 255], [0; 4], [255, 0, 0, 255], [0; 4]].concat();
        let small = resize(&from, 2, 1);
        assert_eq!(small[..3], [255, 0, 0]);
        assert!((127..=128).contains(&small[3]));
        assert_eq!(resize(&from, 2, 2), from);
    }

    #[test]
    fn it_looks_like_its_picture_and_clicks_at_its_point() {
        let mut rgba = vec![0; 64 * 64 * 4];
        for y in 0..32 {
            for x in 0..32 {
                rgba[(y * 64 + x) * 4..][..4].copy_from_slice(&[10, 200, 30, 255]);
            }
        }
        let c = Cursor::new(&rgba, 64, 32, (20, 40)).unwrap();
        assert_eq!(render::hotspot_of(c.handle()), Some((10, 20)));
        let shown = render::render(c.handle(), 32, 0).unwrap();
        assert_eq!(shown[..4], [10, 200, 30, 255]);
        assert_eq!(shown[31 * 4 + 3], 0);
    }

    #[test]
    fn a_picture_of_the_wrong_length_is_no_cursor() {
        assert!(Cursor::new(&[0; 12], 64, 32, (0, 0)).is_none());
        assert!(Cursor::new(&[], 0, 32, (0, 0)).is_none());
    }
}
