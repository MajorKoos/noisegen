//! Procedural audio for NoiseGen.
//!
//! Deliberately free of device, UI and windowing types (VISION §6.1) so the DSP
//! suite runs on a machine with no audio hardware.

pub mod graph;
pub mod preset;

pub use graph::GraphParams;
pub use preset::{Generator, Layer, Preset, V1_PRESETS};

/// Frames per processing block. All parameter smoothing happens per block;
/// per-sample work is only the filter recursion (DSP §1).
pub const BLOCK_SIZE: usize = 256;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_catalogue_has_seven_presets() {
        assert_eq!(V1_PRESETS.len(), 7);
    }
}
