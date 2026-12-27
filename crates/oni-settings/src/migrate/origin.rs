//! Which build wrote a stored document. This one numbers its formats from 10097 on; the one it is forked from goes on
//! from 95, the last both share, so a number between the two is that build's: read, never rewritten.

use super::{Standing, scratch_readings};
use crate::PipelineSettings;
use crate::document::VERSION;
use crate::tolerant::{self, Object};
use serde_json::Value;

/// The last format both builds write alike.
pub const SHARED_VERSION: i64 = 95;
/// The format this build once wrote its scratches at, which the other build gave to a change of its own.
pub const TWICE_GIVEN_VERSION: i64 = 97;

/// The first format this build numbers for itself: every one from here to the current is its own.
pub const FIRST_VERSION: i64 = 10097;

/// What the other build alone keeps in a roll's reference.
const REFERENCE_KEYS: [&str; 3] = ["film", "lights", "whites"];

/// Where a document of `version` stands, `named` when it names its format; `stored` is asked only at the number both
/// builds gave, told apart by the keys it holds.
pub fn classified(version: i64, named: bool, stored: impl FnOnce() -> Option<Value>) -> Standing {
    classified_by(VERSION, version, named, stored)
}

/// `classified` by the build whose format is `current`.
fn classified_by(current: i64, version: i64, named: bool, stored: impl FnOnce() -> Option<Value>) -> Standing {
    let older = version <= SHARED_VERSION
        || (FIRST_VERSION..=current).contains(&version)
        || (version == TWICE_GIVEN_VERSION && !stored().is_some_and(|s| of_other_build(&s)));
    match older {
        true if named && version == current => Standing::Current,
        true => Standing::Older(version),
        false => Standing::Newer(version),
    }
}

/// Whether a file last read at `version` may be brought, as far as the number alone tells.
pub fn older(version: i64) -> bool {
    matches!(classified(version, true, || None), Standing::Older(_))
}

/// The number the steps both builds share read a document by, this build's own at the shared format; its own steps
/// (`own_steps`) read the number it was stored at.
pub(super) fn shared(version: i64) -> i64 {
    if version == TWICE_GIVEN_VERSION || version >= FIRST_VERSION { SHARED_VERSION } else { version }
}

/// This build's own steps, after every shared one, each by the number the document was stored at.
pub(super) fn own_steps(from: i64, settings: PipelineSettings) -> PipelineSettings {
    scratch_readings::caught_up(from, settings)
}

/// The version a document says, 0 for one that is no integer, as the oldest carried none.
pub(super) fn version(stored: &Object) -> i64 {
    tolerant::ns_integer(stored.get("version")).unwrap_or(0)
}

/// Whether `value` holds a key the other build alone writes, a version kept or a balance's reference included.
fn of_other_build(value: &Value) -> bool {
    let here = |key: &str, held: &Value| match key {
        "rollReference" | "reference" => REFERENCE_KEYS.iter().any(|k| held.get(k).is_some()),
        "flatField" => held.get("kept").is_some(),
        _ => false,
    };
    match value {
        Value::Object(map) => map.iter().any(|(key, held)| here(key, held) || of_other_build(held)),
        Value::Array(list) => list.iter().any(of_other_build),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_both_builds_share_reads_this_builds_files_at_the_last_format_both_wrote() {
        assert_eq!([94, 95, 97, FIRST_VERSION, FIRST_VERSION + 5].map(shared), [94, 95, 95, 95, 95]);
        // Twin: by its own number, such a file would pass a step coming at 96.
        assert!(shared(FIRST_VERSION) < 96 && FIRST_VERSION >= 96);
    }

    #[test]
    fn every_format_this_build_ever_numbered_is_brought_once_the_next_one_comes() {
        let next = FIRST_VERSION + 1;
        let by = |current, version| classified_by(current, version, true, || None);
        assert_eq!([by(next, FIRST_VERSION), by(next, next), by(next, next + 1)], [Standing::Older(FIRST_VERSION), Standing::Current, Standing::Newer(next + 1)]);
        assert_eq!(by(next, FIRST_VERSION - 1), Standing::Newer(FIRST_VERSION - 1), "the other build's");
        // Twin: the same file is no older one to the build that wrote it, and a newer one to the build before.
        assert_eq!([by(FIRST_VERSION, FIRST_VERSION), by(FIRST_VERSION, next)], [Standing::Current, Standing::Newer(next)]);
    }
}
