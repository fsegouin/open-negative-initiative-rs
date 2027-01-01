//! A mark too short for a line to be followed along it: a hair's end, a curl, a fibre on its own. Found from a click as the
//! dark that holds together there, and told by the two ends of it.

use super::At;
use super::follow::{Followed, SNAP};
use super::repair::plane::{Plane, quantile, spread};
use super::scan::Scan;

/// The film read either side of a click.
const ABOUT: usize = 72;
/// How far from the click a mark may run, and where the film it is told from starts.
const REACH: f64 = 24.0;
/// The mark's own darkness, in the film's spread, that starts one and that carries it on.
const STARTS: f32 = 5.0;
const CARRIES: f32 = 2.4;
/// The least it blocks where it is darkest, in natural log light, and the fewest pixels it holds.
const BLOCKS: f32 = 0.2;
const FEWEST: usize = 6;
/// What a mark as dark as one that starts adds up to, on the scale a line's strength is read on.
const STRENGTH: f64 = 8.0;
/// How far off a line a mark's ends lie where the line runs along it: the grain that holds to them adds some 5 pixels.
const ALONG: f64 = 6.0;

/// The mark a click lies on, or the short line `faint` followed there where a mark along it shows; none where nothing there
/// stands out of the film as one.
pub fn found(scan: &mut Scan, click: At, faint: Option<&Followed>) -> Result<Option<Followed>, String> {
    // A line longer than a mark may be is no mark: it is told by its own strength.
    let Some(line) = faint.filter(|line| line.path.len() as f64 <= 2.0 * REACH) else { return at(scan, click) };
    for (k, on) in [click].into_iter().chain([1, 2, 3].map(|k| line.path[line.path.len() * k / 4])).enumerate() {
        let Some(mark) = at(scan, on)? else { continue };
        let ends = [mark.path[0], mark.path[mark.path.len() - 1]];
        if ends.iter().all(|end| line.path.iter().any(|p| apart(*p, *end) <= ALONG)) {
            return Ok(Some(Followed { path: line.path.clone(), ..mark }));
        }
        // Off the click, a mark that leaves the line is another one.
        if k == 0 {
            return Ok(Some(mark));
        }
    }
    Ok(None)
}

fn at(scan: &mut Scan, click: At) -> Result<Option<Followed>, String> {
    let (w, h) = scan.size;
    let from = |at: f64, n: usize| (at.max(0.0) as usize).min(n - 1).saturating_sub(ABOUT);
    let (left, top) = (from(click.0, w), from(click.1, h));
    let (wide, high) = ((2 * ABOUT + 1).min(w - left), (2 * ABOUT + 1).min(h - top));
    let light = scan.block((left as isize, top as isize), (wide, high))?;
    let plane = Plane { wide, high, film: vec![true; light.len()] };
    let at = |i: usize| ((i % wide + left) as f64, (i / wide + top) as f64);
    let off = |i: usize| (at(i).0 - click.0).hypot(at(i).1 - click.1);
    let (film, mut hole) = ((0..light.len()).filter(|&i| off(i) > REACH).collect::<Vec<_>>(), (0..light.len()).map(|i| off(i) <= SNAP).collect::<Vec<_>>());
    let mut mark = Vec::new();
    let mut darkest = 0.0f32;
    // Once with the tone read about the click, then about the mark itself.
    for _ in 0..2 {
        let dark: Vec<f32> = plane.tone(&light, &hole, 5.0).iter().zip(&light).map(|(t, v)| t - v).collect();
        let soft = plane.averaged(&dark, |_| true, 0.8);
        let beside: Vec<f32> = film.iter().map(|&i| soft[i]).collect();
        let level = quantile(&mut beside.clone(), 0.5);
        // The picture's own dark detail counts as the film's spread does.
        let noise = spread(&beside).max((quantile(&mut beside.clone(), 0.97) - level) / 1.88).max(1e-3);
        let told: Vec<bool> = (0..light.len()).map(|i| off(i) <= REACH && soft[i] > CARRIES * noise).collect();
        let starts = |i: &usize| off(*i) <= SNAP && soft[*i] > (STARTS * noise).max(BLOCKS);
        let nearest = |mark: &Vec<usize>| mark.iter().filter(|i| starts(i)).map(|&i| off(i)).fold(f64::MAX, f64::min);
        let held = plane.marks(&told).into_iter().filter(|mark| mark.len() >= FEWEST && mark.iter().any(&starts));
        let Some(one) = held.min_by(|a, b| nearest(a).total_cmp(&nearest(b))) else { return Ok(None) };
        darkest = one.iter().map(|&i| soft[i]).fold(0.0, f32::max) / noise;
        let mut marked = vec![false; light.len()];
        one.iter().for_each(|&i| marked[i] = true);
        hole = plane.grown(&plane.grown(&marked));
        mark = one;
    }
    // Its two ends: the pixel farthest from its darkest, then the one farthest from that.
    let far = |from: usize| *mark.iter().max_by(|&&a, &&b| apart(at(a), at(from)).total_cmp(&apart(at(b), at(from)))).expect("a mark holds pixels");
    let one = far(mark[0]);
    let path = super::curve::resampled(&[at(one), at(far(one))], 1.0);
    Ok(Some(Followed { path, strength: STRENGTH * f64::from(darkest / STARTS) }))
}

fn apart(a: At, b: At) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
