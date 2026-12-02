//! Compare's before: the bar's reset frame with its dust and scratches bare, so the after shows what each repair healed.

use crate::parameters::{reset_blank, version_on};
use oni_settings::PipelineSettings;

pub fn reference(live: &PipelineSettings) -> PipelineSettings {
    PipelineSettings { corrections: Vec::new(), scratches: Vec::new(), ..reset_blank(live) }
}

/// A version compared: laid on the photo as it stands, on the framing shown, so both sides hold the same region.
pub fn against(kept: &PipelineSettings, live: &PipelineSettings) -> PipelineSettings {
    PipelineSettings { geometry: live.geometry, ..version_on(kept, live) }
}
