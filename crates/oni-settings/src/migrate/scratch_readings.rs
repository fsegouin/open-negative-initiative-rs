//! The step a scratch came to keep the reading of the file its base was measured on: one stored without it was measured
//! on its photo's own, as the photo reads now.

use super::chain::SCRATCH_READINGS_VERSION;
use crate::settings::PipelineSettings;

pub fn caught_up(version: i64, mut s: PipelineSettings) -> PipelineSettings {
    if version < SCRATCH_READINGS_VERSION {
        let now = s.film_reading();
        s.scratches.iter_mut().for_each(|one| one.reading = one.reading.or(Some(now)));
    }
    s
}
