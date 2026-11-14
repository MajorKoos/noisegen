//! Following the OS default output device.
//!
//! NoiseGen never stores a device id (VISION §6.4): the OS default is looked up
//! on every build, which deletes the whole class of broken-state bugs where a
//! remembered device is gone, disabled, or no longer preferred.

use cpal::traits::{DeviceTrait, HostTrait};

/// The device NoiseGen should be on right now, which is whatever Windows says
/// it is. `Err` here means there is no output device at all — VISION §3.4 says
/// stay Off internally, keep the preset checked, retry every 5 s, and let the
/// tooltip read `no output device`. No dialog, no toast.
pub fn default_output() -> Result<cpal::Device, HostError> {
    cpal::default_host()
        .default_output_device()
        .ok_or(HostError::NoOutputDevice)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostError {
    /// No output device exists. Not an error to report to the user — it is a
    /// state to wait out.
    NoOutputDevice,
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoOutputDevice => write!(f, "no output device available"),
        }
    }
}

impl std::error::Error for HostError {}

/// Sample rate to build at. Read from the device rather than assumed: there is
/// no resampler, so every coefficient is derived from the actual `fs` (DSP §1).
pub fn sample_rate(device: &cpal::Device) -> Result<u32, HostError> {
    device
        .default_output_config()
        .map(|c| c.sample_rate())
        .map_err(|_| HostError::NoOutputDevice)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CI has no audio hardware, so the only honest assertion is that probing
    /// for a device does not panic — it returns Err on a headless runner.
    #[test]
    fn probing_without_hardware_is_an_err_not_a_panic() {
        let _ = default_output();
    }
}
