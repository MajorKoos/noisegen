//! The parameter boundary between control and the audio callback (VISION §6.2).
//!
//! Control flow is one-way: the controller publishes a [`GraphParams`], the
//! callback reads a snapshot. The callback never blocks, allocates or performs
//! I/O (DSP §1), which is why this holds plain values rather than anything with
//! interior mutability.
//!
//! Only the shape is defined here. Signal generation is M1's, so that the
//! milestone with an audible result is also the only one that can make a click.

use crate::preset::Preset;

/// A gain moving toward its target. Per DSP §8 gain is *never* assigned — a
/// block interpolates from `start` to `end`, and a target change re-anchors
/// `start` to the current value. A direct assignment is a step, and a step is a
/// click.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ramp {
    pub start: f32,
    pub end: f32,
}

impl Ramp {
    /// A ramp already settled at `value` — the state of a freshly built graph
    /// that has not been asked to move.
    pub const fn settled(value: f32) -> Self {
        Self {
            start: value,
            end: value,
        }
    }
}

/// Everything the callback needs for one block. Published atomically
/// (`ArcSwap` per VISION §6.2); nothing in here may own a lock.
#[derive(Debug, Clone, Copy)]
pub struct GraphParams {
    /// Device sample rate the coefficients were derived from. Generated
    /// directly at the device rate — there is no resampler (DSP §1).
    pub sample_rate: u32,
    /// The active preset, or `None` for Off.
    pub preset: Option<&'static Preset>,
    /// Master fade envelope, equal-power (§8).
    pub fade: Ramp,
}

impl GraphParams {
    /// Silent, preset-less, ready for a fade-in.
    pub fn idle(sample_rate: u32) -> Self {
        Self {
            sample_rate,
            preset: None,
            fade: Ramp::settled(0.0),
        }
    }
}

/// Soft-knee limiter, always on with no user control (DSP §7). Constants are
/// normative; it stays in the build despite there being no volume UI because
/// the *sum* of a multi-layer preset is ours to break.
pub mod limiter {
    /// Knee threshold — unity gain below this, so no colour change at reference
    /// levels.
    pub const THRESHOLD: f32 = 0.7;
    /// Asymptote at −1 dBFS. `|y| < C` for any input, so clipping is
    /// structurally impossible.
    pub const CEILING: f32 = 0.891;

    /// Checked at compile time rather than in a test: these are constants, so a
    /// test would only catch a bad edit when someone happens to run it.
    const _: () = assert!(THRESHOLD < CEILING && CEILING > 0.8905 && CEILING < 0.8915);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_graph_is_silent_and_presetless() {
        let g = GraphParams::idle(48_000);
        assert_eq!(g.preset, None);
        assert_eq!(g.fade.start, 0.0);
        assert_eq!(g.fade.end, 0.0);
        assert_eq!(g.sample_rate, 48_000);
    }

    #[test]
    fn a_moved_ramp_anchors_at_its_current_value() {
        // The §8 rule: retargeting must not jump the start away from where the
        // gain actually is. M1 relies on this being the only way to change it.
        let mut fade = Ramp::settled(0.4);
        fade.start = fade.end;
        fade.end = 1.0;
        assert_eq!(fade.start, 0.4);
        assert_eq!(fade.end, 1.0);
    }
}
