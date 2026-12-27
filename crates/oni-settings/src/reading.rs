//! How a frame's file is read before any stage: the decode's choices, which the decode and the dust
//! patches cut on it both read from this one value, so the two cannot drift apart.

use crate::frame::RgbPasses;
use crate::{PipelineSettings, SourceEncoding};
use serde::Serialize;

/// How a frame's sidecar asks a file outside the RAW engine to be read.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Reading {
    /// Its channels converted to the working primaries: a scan whose windows were measured so, and every digital photo,
    /// whose colours are its scene's.
    pub primaries_converted: bool,
    /// The encoding the hand chose for a file naming no profile.
    pub source_encoding: Option<SourceEncoding>,
    /// The three passes a lead names, decoded and laid as one frame.
    pub passes: Option<RgbPasses>,
    /// A positive's RAW, balanced at `oni_decode::SLIDE_KELVIN`.
    pub slide: bool,
    /// A RAW read in its camera's own channels, no colour matrix; unwritten at rest, so a reading's stamp stays its own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub camera_channels: bool,
}

impl Reading {
    pub fn of(s: &PipelineSettings) -> Reading {
        let slide = s.mode.is_slide();
        let primaries_converted = s.primaries_converted || s.mode.is_digital();
        Reading { primaries_converted, source_encoding: s.source_encoding, passes: s.rgb_passes.clone(), slide, camera_channels: s.camera_channels }
    }

    /// The stamp of what bare film's light stands on: the colours, the encoding, and three passes or one shot, whichever
    /// files they are.
    pub fn film(&self) -> u64 {
        let nameless = |_: &RgbPasses| RgbPasses { red: String::new(), green: String::new(), blue: String::new(), registration: None };
        Reading { passes: self.passes.as_ref().map(nameless), ..self.clone() }.stamp()
    }

    /// FNV-1a over the reading: another reading stamps another decode.
    pub fn stamp(&self) -> u64 {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_through_the_camera_s_matrix_keeps_its_stamp_and_its_own_channels_stamp_another() {
        let rest = Reading::default();
        assert!(serde_json::to_value(&rest).unwrap().get("camera_channels").is_none(), "the rest writes no key, so a stamp already cut stays");
        // Twin: the camera's own channels are another decode.
        assert_ne!(Reading { camera_channels: true, ..rest.clone() }.stamp(), rest.stamp());
    }

    #[test]
    fn bare_film_gives_one_light_whatever_files_the_passes_are_and_another_on_another_reading() {
        let passes = |red: &str| Some(RgbPasses { red: red.into(), green: "G.NEF".into(), blue: "B.NEF".into(), registration: None });
        let (a, b) = (Reading { passes: passes("A.NEF"), ..Reading::default() }, Reading { passes: passes("R.NEF"), ..Reading::default() });
        assert_eq!(a.film(), b.film());
        // Twins: the decodes are two, and one shot, another encoding or the camera's own channels give another light.
        assert_ne!(a.stamp(), b.stamp());
        let encoded = Reading { source_encoding: Some(SourceEncoding::Linear), ..a.clone() };
        for other in [Reading::default(), encoded, Reading { camera_channels: true, ..a.clone() }] {
            assert_ne!(other.film(), a.film(), "{other:?}");
        }
    }
}
