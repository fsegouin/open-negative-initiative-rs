//! The scan a scratch or a hair is measured on, read back a window at a time.

use super::*;

impl Engine {
    /// The decoded scan itself read back over `window`, its left, top, width and height: what a scratch is measured on.
    pub fn scan_region(&mut self, full: &Source, window: [u32; 4]) -> Result<Vec<[f32; 4]>, String> {
        let e = full.extent();
        let region = Rect::new(e.x + window[0] as i32, e.y + window[1] as i32, window[2], window[3]);
        self.graph.render(&Image::new(full), region, None).map_err(|e| e.to_string())
    }

    /// The decoded scan over `window` with the repairs of `settings` whose patches are made laid: what a scratch or a hair is
    /// measured on, over those repaired before it, so its patch never lays their light back.
    pub fn repaired_region(&mut self, full: &Source, settings: &PipelineSettings, window: [u32; 4]) -> Result<Vec<[f32; 4]>, String> {
        self.read_custom(settings);
        let inputs = Inputs { patches: patches_for(&self.patches, settings), ..Inputs::default() };
        let repaired = self.pipeline.patched(&mut self.graph, Image::new(full), settings, 1.0, &inputs).map_err(|e| e.to_string())?;
        let e = repaired.extent();
        let region = Rect::new(e.x + window[0] as i32, e.y + window[1] as i32, window[2], window[3]);
        self.graph.render(&repaired, region, None).map_err(|e| e.to_string())
    }
}
