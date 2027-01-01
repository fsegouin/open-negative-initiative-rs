//! A thumbnail turned as its photo is: a quarter turn or a flip moves its pixels, and needs no render of the photo.

use oni_settings::frame::Geometry;
use oni_settings::geometry::placing::orientation;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// `picture`, which shows its photo framed as `from`, turned and flipped as `to` lays it; `None` where both lay it alike.
/// The crop and the angle are the render's: a tile holds no pixel past its own.
pub fn turned(picture: &Image, from: &Geometry, to: &Geometry) -> Option<Image> {
    let unit = (1.0, 1.0);
    let (a, b) = (orientation(from, unit).0, orientation(to, unit).0);
    // From the new picture to the scan, then from the scan to the held one: a turn's inverse is its transpose.
    let m = [a[0] * b[0] + a[2] * b[2], a[0] * b[1] + a[2] * b[3], a[1] * b[0] + a[3] * b[2], a[1] * b[1] + a[3] * b[3]];
    if m == [1, 0, 0, 1] {
        return None;
    }
    let held = picture.to_rgba8()?;
    let (w, h) = (held.width() as i32, held.height() as i32);
    let (wide, high) = if m[0] == 0 { (h, w) } else { (w, h) };
    let (left, top) = (if m[0] + m[1] < 0 { w - 1 } else { 0 }, if m[2] + m[3] < 0 { h - 1 } else { 0 });
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(wide as u32, high as u32);
    let (read, write) = (held.as_slice(), out.make_mut_slice());
    for y in 0..high {
        for x in 0..wide {
            let (sx, sy) = (m[0] * x + m[1] * y + left, m[2] * x + m[3] * y + top);
            write[(y * wide + x) as usize] = read[(sy * w + sx) as usize];
        }
    }
    Some(Image::from_rgba8(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: u32, h: u32, value: impl Fn(u32, u32) -> u8) -> Image {
        let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
        for (i, p) in out.make_mut_slice().iter_mut().enumerate() {
            let v = value(i as u32 % w, i as u32 / w);
            *p = Rgba8Pixel { r: v, g: v, b: v, a: 255 };
        }
        Image::from_rgba8(out)
    }

    fn values(picture: &Image) -> (u32, u32, Vec<u8>) {
        let held = picture.to_rgba8().unwrap();
        (held.width(), held.height(), held.as_slice().iter().map(|p| p.r).collect())
    }

    /// The picture stage 0 lays of a 3 by 2 scan numbered along its rows.
    fn laid(g: &Geometry) -> Image {
        let (a, b, (w, h)) = orientation(g, (3.0, 2.0));
        let at = |i: usize, x: u32, y: u32| f64::from(a[i]) * f64::from(x) + f64::from(a[i + 1]) * f64::from(y);
        picture(w as u32, h as u32, |x, y| ((at(2, x, y) + b[1]) * 3.0 + at(0, x, y) + b[0]) as u8)
    }

    #[test]
    fn a_tile_turned_is_the_one_its_photo_lays() {
        let every: Vec<Geometry> = (0..16)
            .map(|i| Geometry { quarter_turns: i % 4, mirrored: i & 4 != 0, mirrored_vertically: i & 8 != 0, ..Geometry::default() })
            .collect();
        for from in &every {
            for to in &every {
                let shown = turned(&laid(from), from, to).unwrap_or_else(|| laid(from));
                assert_eq!(values(&shown), values(&laid(to)), "{from:?} to {to:?}");
            }
        }
        // Twin: the turn taken the other way round is another picture.
        assert_ne!(values(&turned(&laid(&every[0]), &every[1], &every[0]).unwrap()), values(&laid(&every[1])));
        // A crop moves no pixel here: its render does.
        let cropped = Geometry { crop: oni_settings::cg::Rect::new(0.1, 0.1, 0.5, 0.5), ..every[1] };
        assert!(turned(&laid(&every[1]), &every[1], &cropped).is_none());
    }
}
