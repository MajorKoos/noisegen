//! Stream lifecycle and device-change recovery (VISION §6.3).
//!
//! The state machine below is fully defined because the menu needs to answer
//! "is anything playing?" truthfully from M0 onward. Opening a stream is not:
//! that is M1, the milestone whose exit test is *audible* output.

use noisegen_core::GraphParams;

pub mod device;

/// Recovery machine, run on the controller thread and never in the callback.
///
/// Windows drives the transitions through WASAPI `IMMNotificationClient`
/// (`OnDefaultDeviceChanged`, `OnDeviceStateChanged`, `OnDeviceAdded`,
/// `OnDeviceRemoved`), surfaced by cpal as `ErrorKind::DeviceChanged` and
/// `RealtimeDenied`. A sustained `CallbackInfo::xrun()` storm is also a rebuild
/// trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineState {
    /// Stream alive and producing.
    Playing,
    /// The device went away. Holds no stream; waits for the 5 s poll or a
    /// notification.
    Lost,
    /// Building a stream on the new default device.
    Rebuilding,
    /// Built, `play()` called, fading back in over 1.5 s (VISION §3.4).
    FadingIn,
    /// Deliberately Off. Distinct from `Lost`: the user asked for silence.
    Idle,
}

impl EngineState {
    /// Whether the tooltip and checkmark should claim sound is playing.
    ///
    /// `FadingIn` counts, because sound is already on its way; `Lost` does not,
    /// which is why the tooltip degrades to `no output device` rather than
    /// naming a preset that is producing nothing (VISION §3.4).
    pub fn audible(self) -> bool {
        matches!(self, Self::Playing | Self::FadingIn)
    }
}

/// Owns the cpal stream. Constructed per device, discarded on rebuild — a
/// stream is not reusable across devices, which is why the machine rebuilds
/// rather than reconnects.
pub struct AudioEngine {
    state: EngineState,
    params: GraphParams,
}

impl AudioEngine {
    pub fn idle(sample_rate: u32) -> Self {
        Self {
            state: EngineState::Idle,
            params: GraphParams::idle(sample_rate),
        }
    }

    pub fn state(&self) -> EngineState {
        self.state
    }

    pub fn params(&self) -> GraphParams {
        self.params
    }
}

/// # The single likeliest "why is there no sound" bug in this project
///
/// **cpal ≥ 0.18 returns streams paused on every backend** (UPGRADING.md).
/// Every construction path must call `stream.play()` or the app is silent
/// forever with no error. VISION §6.3 and §10 both name this; it is a
/// review-checklist item, and M1's integration test asserts audible output.
///
/// Quit path, for the same reason (VISION §3.2): fade out, then
/// `stream.stop(Some(Duration::from_millis(200)))` to drain, then exit —
/// releasing the device so other apps can take exclusive mode.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_is_not_audible_but_fading_in_is() {
        assert!(!EngineState::Idle.audible());
        assert!(!EngineState::Lost.audible());
        assert!(EngineState::FadingIn.audible());
        assert!(EngineState::Playing.audible());
    }

    #[test]
    fn engine_starts_idle_and_silent() {
        let e = AudioEngine::idle(48_000);
        assert_eq!(e.state(), EngineState::Idle);
        assert_eq!(e.params().preset, None);
        assert_eq!(e.params().fade.end, 0.0);
        // Idle must never report audible, or the checkmark would lie.
        assert!(!e.state().audible());
    }
}
