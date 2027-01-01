//! A hair lying on the film as it was scanned: a dark line or a mark, followed from a click, the light it blocks given back
//! so the film's own detail and grain stay, and what holds no more light filled from the film beside it. It writes nothing.

pub mod curve;
pub mod evidence;
pub mod follow;
pub mod mark;
pub mod repair;
pub mod scan;
pub mod straight;

/// A place on the scan, in pixels: a pixel's middle lies at its own column and row.
pub type At = (f64, f64);

/// The hair through a click, bent or nearly straight: of the two ways to follow it, the path that holds more evidence, both
/// read alike, with the stronger's strength where both follow one line. None where neither adds up to as much as `asked`.
pub fn followed(e: &mut evidence::Evidence, click: At, asked: f64) -> Result<Option<follow::Followed>, String> {
    let (bent, straight) = (follow::followed(e, click, asked)?, straight::followed(&mut e.scan, click, asked)?);
    let (Some(bent), Some(straight)) = (&bent, &straight) else { return Ok(bent.or(straight)) };
    let scan = &mut e.scan;
    let past = straight::beyond(scan, &straight.path, &bent.path)?;
    // Two lines that cross or run close, each shown where the other does not go: the one the click lies on.
    let two = past >= straight::LOST && straight::beyond(scan, &bent.path, &straight.path)? >= straight::LOST;
    let nearer = straight::nearest(&bent.path, click).1 - straight::nearest(&straight.path, click).1;
    let holds = if two && nearer.abs() >= straight::APART {
        nearer > 0.0
    } else {
        straight::held(scan, &straight.path)? > straight::held(scan, &bent.path)?
    };
    // Some straight way through a speck always holds a little more, over film that shows no line.
    let more = straight.strength >= follow::asked(0.5) && past > 0.0 && holds;
    let kept = if more { straight } else { bent };
    // The other way's strength tells of the line kept only where it follows the same one, and shows by itself.
    let same = !two && (past == 0.0 || straight.strength >= follow::asked(0.5));
    let strength = if same { bent.strength.max(straight.strength) } else { kept.strength };
    Ok(Some(follow::Followed { path: kept.path.clone(), strength }))
}

#[cfg(test)]
mod tests;
