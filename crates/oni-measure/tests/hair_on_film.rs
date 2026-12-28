//! A real hair on a real scan, followed from one click in its middle and a second at its faint end, then repaired: what
//! is left along it is no more than the film beside it holds.

use oni_measure::hair::evidence::Evidence;
use oni_measure::hair::scan::Scan;
use oni_measure::hair::{At, curve, follow, followed, repair};

/// Where the hair runs on the scan, a click in its middle, and its two ends.
const CLICK: At = (1090.0, 135.5);
const ENDS: [At; 2] = [(1220.0, 52.0), (946.0, 206.0)];
/// The row from which the film 29 pixels off the hair is clear of the holder and its blur.
const CLEAR: f64 = 85.0;

#[test]
fn a_real_hair_is_followed_to_its_ends_and_given_its_light_back() {
    let Some(dir) = oni_fixtures::present(oni_fixtures::HAIR_DIR, "a_real_hair_is_followed_to_its_ends_and_given_its_light_back") else { return };
    let scan = oni_decode::container::linear(&dir.join("hair.tif"), None).expect("the scan");
    let (wide, size) = (scan.width, (scan.width, scan.height));
    let log = |p: &[f32; 4]| p[..3].iter().map(|v| v.max(1e-6).ln()).sum::<f32>() / 3.0;
    let read = |[x, y, w, h]: [usize; 4]| Ok((y..y + h).flat_map(|r| (x..x + w).map(move |c| r * wide + c)).map(|i| log(&scan.pixels[i])).collect());
    let began = std::time::Instant::now();
    let one = followed(&mut Evidence::new(Scan::new(size, &read)), CLICK, follow::asked(0.5)).unwrap().expect("a hair");
    println!("followed in {:?}, strength {:.1}, {} px", began.elapsed(), one.strength, one.path.len());
    let off = |path: &[At], at: At| path.iter().map(|p| (p.0 - at.0).hypot(p.1 - at.1)).fold(f64::MAX, f64::min);
    let mut path = one.path;
    for end in ENDS {
        if off(&path, end) > 8.0 {
            path = follow::extended(&mut Evidence::new(Scan::new(size, &read)), &path, end).unwrap().expect("carried on to its end");
        }
        assert!(off(&path, end) < 8.0, "{end:?}: {}", off(&path, end));
    }
    let given = repair::repaired(&repair::Window { pixels: &scan.pixels, width: wide }, &path, [true, true]).expect("a repair");
    let mut after = scan.pixels.clone();
    for (at, gain) in &given.gains {
        after[*at].iter_mut().zip(gain).for_each(|(v, g)| *v *= g);
    }
    // The log light `by` off the path less the film 9 off it either side, by runs of 30 pixels.
    let ways = curve::ways(&path);
    let line = |pixels: &[[f32; 4]], by: f64, from: f64| {
        let at = |i: usize, by: f64| {
            let (x, y) = (path[i].0 - ways[i].1 * by, path[i].1 + ways[i].0 * by);
            f64::from(log(&pixels[y.round() as usize * wide + x.round() as usize]))
        };
        let over: Vec<f64> = (12..path.len() - 12).filter(|&i| path[i].1 >= from).map(|i| at(i, by) - (at(i, by - 9.0) + at(i, by + 9.0)) / 2.0).collect();
        let runs: Vec<f64> = over.chunks_exact(30).map(|run| run.iter().sum::<f64>() / 30.0).collect();
        (runs.iter().map(|r| r * r).sum::<f64>() / runs.len() as f64).sqrt()
    };
    let (before, left, beside) = (line(&scan.pixels, 0.0, 0.0), line(&after, 0.0, 0.0), (line(&after, 20.0, CLEAR) + line(&after, -20.0, CLEAR)) / 2.0);
    println!("{} px: {before:.4} before, {left:.4} left, {beside:.4} beside", path.len());
    assert!(left < 1.3 * beside && given.blocked == 0.0, "{left:.4} left, {beside:.4} beside");
    // Twin: the hair as scanned stands well out of the film.
    assert!(before > 3.0 * beside);
}
