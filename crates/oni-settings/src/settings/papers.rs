//! The paper a photo prints on as a hand picks it, and the papers it is offered.

use super::PipelineSettings;
use crate::paper::PaperStock;

impl PipelineSettings {
    /// These settings as a hand picks `paper`: printed on it at its own compression, as a film picked lays its own
    /// effects, its lifts kept; the paper already in use, or a black and white one on a colour photo, writes nothing.
    pub fn on_paper(&self, paper: Option<PaperStock>) -> PipelineSettings {
        if paper == self.print_paper || !self.offers(paper) {
            return self.clone();
        }
        let mut out = PipelineSettings { print_paper: paper, ..self.clone() };
        out.print.colour_compression = None;
        out
    }

    /// Whether `paper` is offered on this photo: a black and white paper on a black and white photo alone.
    pub fn offers(&self, paper: Option<PaperStock>) -> bool {
        self.is_monochrome() || !paper.is_some_and(|p| p.is_silver())
    }

    /// These settings, once `before`, on a paper their photo is offered: a colour photo never keeps a black and white
    /// paper, taking `before`'s, or its mode's rest where that one is black and white too.
    pub fn on_offered_paper(self, before: &PipelineSettings) -> PipelineSettings {
        if self.offers(self.print_paper) {
            return self;
        }
        let print_paper = if self.offers(before.print_paper) { before.print_paper } else { Self::rest(self.mode, self.decoded_from_mosaic).print_paper };
        PipelineSettings { print_paper, ..self }
    }
}
