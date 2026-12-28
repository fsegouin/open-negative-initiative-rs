//! A hair's repair on the decoded scan, over the repairs made before it: measured along its curve, then cut to its parts
//! as a scratch's is.

use oni_measure::hair::repair::{OVER, Repair, Unfit, Window, repaired};
use oni_measure::hair::{At, curve};
use oni_settings::cg::Point;
use oni_settings::frame::Scratch;

/// A place in pixels of a scan of `size`, a pixel's middle at its own column and row, as a path keeps it.
pub fn kept(at: At, size: (f64, f64)) -> Point {
    Point::new(((at.0 + 0.5) / size.0).clamp(0.0, 1.0), ((at.1 + 0.5) / size.1).clamp(0.0, 1.0))
}

pub fn pixel(at: &Point, size: (f64, f64)) -> At {
    (at.x * size.0 - 0.5, at.y * size.1 - 0.5)
}

/// `hair` measured on `pixels`, its `window` of a scan of `size`, or why the line there cannot be given its light back.
pub fn measured(hair: &Scratch, size: (f64, f64), window: [u32; 4], pixels: &[[f32; 4]]) -> Result<Repair, Unfit> {
    let points: Vec<At> = hair.path.iter().map(|p| pixel(p, size)).collect();
    let mut path = curve::through(&points);
    let on_scan = |p: &At| p.0 > -0.5 && p.1 > -0.5 && p.0 < size.0 - 0.5 && p.1 < size.1 - 0.5;
    // An end the scan's own edge cuts is carried on to it; any other lies within the film.
    let open = [false, true].map(|last| {
        if last {
            path.reverse();
        }
        let on: Vec<At> = curve::onward(&path, OVER).collect();
        let within = on.iter().all(on_scan);
        if !within {
            path.splice(0..0, on.into_iter().take_while(on_scan).collect::<Vec<_>>().into_iter().rev());
        }
        if last {
            path.reverse();
        }
        within
    });
    let (left, top) = (f64::from(window[0]), f64::from(window[1]));
    path.iter_mut().for_each(|p| *p = (p.0 - left, p.1 - top));
    repaired(&Window { pixels, width: window[2] as usize }, &path, open)
}

#[cfg(test)]
mod tests;
