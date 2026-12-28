//! A hair followed from a click, or joined between two: the cheapest path over a place and a direction, its evidence the
//! oriented field's, a turn paid for, so it takes the hair's own bends and not the grain's.

use super::At;
use super::curve::middled;
use super::evidence::{Evidence, WAYS};
use super::straight;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// The directions a path runs in over a whole turn.
const TURN: usize = 2 * WAYS;
/// The pixels a step runs.
const STEP: f64 = 4.0;
/// How far off its hair a click may fall.
pub const SNAP: f64 = 8.0;
/// The evidence a step must hold to lengthen a hair: the best paths grain offers average 2.0.
const SHOWS: f32 = 2.6;
/// The mean evidence a path between two clicks must hold: under it grain alone joins them as well.
const JOINED: f32 = 2.8;
/// The same past the end of a hair already followed, whose faint end holds less: 99 pieces of grain in 100 stay under it.
const CARRIED: f32 = 2.4;
/// The steps of a path between two clicks, 60 pixels, that may not hold as little as grain does: a strong hair at either
/// end would carry the mean over it, and join two hairs.
const BREAK: usize = 15;
const BROKEN: f32 = 1.9;
/// What turning by a direction costs, in evidence.
const TURNING: f32 = 0.35;
/// What a step costs at the least.
const FLOOR: f32 = 0.12;
/// The cost of 40 pixels of grain, past which a hair's end is taken for its own.
const GAP: f32 = 11.7;
/// The states a search visits before it gives up, a second and some 350 MB of them: twice what a hair of 2000 pixels asks.
const LIMIT: usize = 2_500_000;
/// The states visited between two questions of whether the search is still wanted.
const ASKS: usize = 4096;
/// The farthest a click may lie from the one before, or from the end it carries on, in pixels: a hair that needs two
/// clicks at all joins over less, and grain alone past it runs to `LIMIT`.
const FAR: f64 = 400.0;
/// The pixels round two clicks a path between them may use.
const ROOM: f64 = 120.0;
/// How far the second arm of a hair stays from the first, past the first's own start.
const APART: isize = 5;
/// The light past `SHOWS` a hair adds up to at the least and the most sensitive, 8 at rest between them.
const ASKED: (f64, f64) = (25.6, 2.5);

/// The evidence past `SHOWS` a path adds up to before it is taken for a hair, for a `sensitivity` from 0 to 1.
pub fn asked(sensitivity: f64) -> f64 {
    ASKED.0 * (ASKED.1 / ASKED.0).powf(sensitivity.clamp(0.0, 1.0))
}

/// A hair followed: its path, a point a pixel, and the evidence past `SHOWS` it adds up to.
#[derive(Clone, Debug, PartialEq)]
pub struct Followed {
    pub path: Vec<At>,
    pub strength: f64,
}

/// A place and a direction of the scan as one number.
#[derive(Clone, Copy)]
struct States {
    wide: usize,
    high: usize,
}

impl States {
    fn of(self, x: usize, y: usize, way: usize) -> u64 {
        ((y * self.wide + x) * TURN + way) as u64
    }

    fn place(self, state: u64) -> (usize, usize, usize) {
        let (at, way) = (state as usize / TURN, state as usize % TURN);
        (at % self.wide, at / self.wide, way)
    }
}

/// A state's number spread over the whole word: states lie in runs, and nothing hostile picks them.
#[derive(Default)]
struct Spread(u64);

impl Hasher for Spread {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_u64(u64::from(*b)));
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0 ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    }
}

#[derive(Clone, Copy)]
struct Reached {
    cost: f32,
    gain: f32,
    /// The most gained on the way here, and what it had cost there.
    peak: f32,
    stood: f32,
    /// The turn, among `TURNS`, taken to come here; none at a root.
    turn: Option<u8>,
    done: bool,
}

/// How a step may turn from the one before.
const TURNS: [usize; 3] = [TURN - 1, 0, 1];

/// Where a search may go: to a goal, or as far as a hair shows, never over what is `shut` nor out of `room`.
struct Ask {
    goal: Option<At>,
    room: Option<[f64; 4]>,
    shut: HashSet<(isize, isize)>,
}

/// A path found: its states in order, what it gained over them all, and the least it stood at on the way.
struct Arm {
    path: Vec<u64>,
    gain: f32,
    least: f32,
}

/// The cheapest path from `roots`, each a state and its cost, to the goal or to where it gained the most. None where the goal is out of reach.
fn search(e: &mut Evidence, roots: &[(u64, f32)], ask: &Ask) -> Result<Option<Arm>, String> {
    let states = States { wide: e.scan.size.0, high: e.scan.size.1 };
    let step: Vec<(isize, isize)> = (0..TURN)
        .map(|way| (std::f64::consts::PI * way as f64 / WAYS as f64).sin_cos())
        .map(|(sin, cos)| ((STEP * cos).round_ties_even() as isize, (STEP * sin).round_ties_even() as isize))
        .collect();
    let mut reached: HashMap<u64, Reached, BuildHasherDefault<Spread>> = HashMap::default();
    let mut next = BinaryHeap::new();
    // A cost is never negative, so its bits order as it does.
    for &(state, cost) in roots {
        if reached.get(&state).is_none_or(|r| cost < r.cost) {
            reached.insert(state, Reached { cost, gain: 0.0, peak: 0.0, stood: cost, turn: None, done: false });
            next.push(Reverse((cost.to_bits(), state)));
        }
    }
    let mut best: Option<(u64, f32, f32)> = None;
    let mut visited = 0;
    let mut found = None;
    while let Some(Reverse((_, state))) = next.pop() {
        let here = reached.get_mut(&state).expect("reached before it is asked");
        if std::mem::replace(&mut here.done, true) {
            continue;
        }
        let here = *here;
        let (x, y, way) = states.place(state);
        match ask.goal {
            Some(goal) => {
                if (x as f64 - goal.0).hypot(y as f64 - goal.1) <= 3.0 {
                    found = Some((state, here.gain));
                    break;
                }
            }
            None => {
                if best.is_none_or(|(_, gain, _)| here.gain > gain) {
                    best = Some((state, here.gain, here.cost));
                }
                if best.is_some_and(|(_, _, cost)| here.cost > cost + GAP) {
                    break;
                }
                // So far past its own last gain, this path has left its hair: only the grain about it is left to search.
                if here.cost > here.stood + GAP {
                    continue;
                }
            }
        }
        visited += 1;
        if visited > LIMIT {
            break;
        }
        if visited.is_multiple_of(ASKS) {
            e.scan.wanted()?;
        }
        for (turned, turn) in TURNS.into_iter().enumerate() {
            let to = (way + turn) % TURN;
            let (nx, ny) = (x as isize + step[to].0, y as isize + step[to].1);
            if nx < 0 || ny < 0 || nx as usize >= states.wide || ny as usize >= states.high || ask.shut.contains(&(nx, ny)) {
                continue;
            }
            if ask.room.is_some_and(|[l, t, r, b]| (nx as f64) < l || (ny as f64) < t || nx as f64 > r || ny as f64 > b) {
                continue;
            }
            let (nx, ny) = (nx as usize, ny as usize);
            let shown = e.at(nx, ny, to % WAYS)?;
            let dear = if turn == 0 { 0.0 } else { TURNING };
            let cost = here.cost + 1.05 * (-shown.max(-1.0) / 1.5).exp() + FLOOR + 0.3 * dear;
            let state_to = states.of(nx, ny, to);
            if reached.get(&state_to).is_none_or(|r| !r.done && cost < r.cost) {
                let gain = here.gain + shown - SHOWS - dear;
                let (peak, stood) = if gain > here.peak { (gain, cost) } else { (here.peak, here.stood) };
                reached.insert(state_to, Reached { cost, gain, peak, stood, turn: Some(turned as u8), done: false });
                next.push(Reverse((cost.to_bits(), state_to)));
            }
        }
    }
    let end = if ask.goal.is_some() { found } else { best.map(|(state, gain, _)| (state, gain)) };
    let before = |state: &u64| {
        let ((x, y, way), turn) = (states.place(*state), reached[state].turn?);
        let (x, y) = (x as isize - step[way].0, y as isize - step[way].1);
        Some(states.of(x as usize, y as usize, (way + TURN - TURNS[usize::from(turn)]) % TURN))
    };
    Ok(end.map(|(end, gain)| {
        let mut path: Vec<u64> = std::iter::successors(Some(end), before).collect();
        path.reverse();
        let least = path.iter().map(|s| reached[s].gain).fold(0.0, f32::min);
        Arm { path, gain, least }
    }))
}

/// The states about a click, the farther and the fainter the dearer.
fn snapped(e: &mut Evidence, click: At) -> Result<Vec<(u64, f32)>, String> {
    let (wide, high) = e.scan.size;
    let states = States { wide, high };
    let near = |c: f64, n: usize| (c - SNAP).ceil().max(0.0) as usize..=((c + SNAP).floor().max(0.0) as usize).min(n - 1);
    let mut roots = Vec::new();
    for y in near(click.1, high) {
        for x in near(click.0, wide) {
            let off = (x as f64 - click.0).hypot(y as f64 - click.1);
            if off > SNAP {
                continue;
            }
            for way in 0..TURN {
                let shown = e.at(x, y, way % WAYS)?;
                roots.push((states.of(x, y, way), 3.0 * (-shown.max(-1.0) / 1.5).exp() + 0.05 * off as f32));
            }
        }
    }
    Ok(roots)
}

fn placed(states: States, path: &[u64]) -> Vec<At> {
    path.iter().map(|s| states.place(*s)).map(|(x, y, _)| (x as f64, y as f64)).collect()
}

/// The hair through a click, as far as it shows either way; none where nothing there adds up to as much as `asked`.
pub fn followed(e: &mut Evidence, click: At, asked: f64) -> Result<Option<Followed>, String> {
    let states = States { wide: e.scan.size.0, high: e.scan.size.1 };
    let roots = snapped(e, click)?;
    let Some(one) = search(e, &roots, &Ask { goal: None, room: None, shut: HashSet::new() })? else { return Ok(None) };
    // The other arm leaves the same place the other way, and may not walk back along the first.
    let (x, y, way) = states.place(one.path[0]);
    let back: Vec<(u64, f32)> = [TURN - 2, TURN - 1, 0, 1, 2].map(|t| (states.of(x, y, (way + WAYS + t) % TURN), 0.0)).to_vec();
    let first = placed(states, &one.path);
    let around = |p: &At| {
        let (x, y) = (p.0 as isize, p.1 as isize);
        (-APART..=APART).flat_map(move |dy| (-APART..=APART).map(move |dx| (x + dx, y + dy)))
    };
    let shut = first.iter().skip(3).flat_map(around).collect();
    let Some(other) = search(e, &back, &Ask { goal: None, room: None, shut })? else { return Ok(None) };
    let mut points: Vec<At> = placed(states, &other.path).into_iter().rev().collect();
    points.extend(&first[1..]);
    let strength = f64::from(one.gain) + f64::from(other.gain);
    // An arm that lost more on its way than the other holds joins a hair the click does not lie on, over grain.
    let beside = one.gain + other.least < 0.0 || other.gain + one.least < 0.0;
    if beside || strength < asked || points.len() < 5 {
        return Ok(None);
    }
    Ok(Some(Followed { path: middled(&mut e.scan, &points)?, strength }))
}

/// The hair between two clicks; none where what joins them holds no more than grain does.
pub fn joined(e: &mut Evidence, from: At, to: At) -> Result<Option<Followed>, String> {
    holding(e, from, to, JOINED)
}

/// `joined`, for a path whose evidence averages `least`, or a nearly straight one that holds enough read as one.
fn holding(e: &mut Evidence, from: At, to: At, least: f32) -> Result<Option<Followed>, String> {
    if (from.0 - to.0).hypot(from.1 - to.1) > FAR {
        return Ok(None);
    }
    match bent(e, from, to, least)? {
        None => straight::joined(&mut e.scan, from, to),
        found => Ok(found),
    }
}

fn bent(e: &mut Evidence, from: At, to: At, least: f32) -> Result<Option<Followed>, String> {
    let states = States { wide: e.scan.size.0, high: e.scan.size.1 };
    let (roots, ends) = (snapped(e, from)?, snapped(e, to)?);
    let Some(end) = ends.iter().min_by(|a, b| a.1.total_cmp(&b.1)) else { return Ok(None) };
    let (x, y, _) = states.place(end.0);
    let room = [from.0.min(to.0) - ROOM, from.1.min(to.1) - ROOM, from.0.max(to.0) + ROOM, from.1.max(to.1) + ROOM];
    let ask = Ask { goal: Some((x as f64, y as f64)), room: Some(room), shut: HashSet::new() };
    let Some(Arm { path, gain, .. }) = search(e, &roots, &ask)? else { return Ok(None) };
    let shown = path.iter().map(|state| states.place(*state)).map(|(x, y, way)| e.at(x, y, way % WAYS)).collect::<Result<Vec<f32>, _>>()?;
    let mean = |run: &[f32]| run.iter().sum::<f32>() / run.len() as f32;
    if path.len() < 3 || mean(&shown) < least || shown.windows(BREAK.min(shown.len())).any(|run| mean(run) < BROKEN) {
        return Ok(None);
    }
    Ok(Some(Followed { path: middled(&mut e.scan, &placed(states, &path))?, strength: f64::from(gain) }))
}

/// `path` carried on to `to` from its nearer end; none where nothing joins them.
pub fn extended(e: &mut Evidence, path: &[At], to: At) -> Result<Option<Vec<At>>, String> {
    let off = |a: &At, b: &At| (a.0 - b.0).hypot(a.1 - b.1);
    let (Some(first), Some(last)) = (path.first(), path.last()) else { return Ok(None) };
    let mut kept = path.to_vec();
    if off(first, &to) < off(last, &to) {
        kept.reverse();
    }
    // So near, too little lies between for its evidence to tell, and a repair looks for the hair's own end as far.
    if off(&kept[kept.len() - 1], &to) <= super::repair::OVER as f64 {
        kept.push(to);
        return middled(&mut e.scan, &kept).map(Some);
    }
    let Some(more) = holding(e, kept[kept.len() - 1], to, CARRIED)? else { return Ok(None) };
    kept.truncate(met(&kept, more.path[0]));
    kept.extend(more.path);
    middled(&mut e.scan, &kept).map(Some)
}

/// Where `kept` meets a piece that starts at `start`, off its end by a click's reach: nearest it, about that end alone, as
/// a hair may cross itself there.
pub(super) fn met(kept: &[At], start: At) -> usize {
    let off = |i: usize| (kept[i].0 - start.0).hypot(kept[i].1 - start.1);
    (kept.len().saturating_sub(3 * SNAP as usize)..kept.len()).min_by(|&a, &b| off(a).total_cmp(&off(b))).unwrap_or(0)
}
