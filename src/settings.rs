//! Every tunable in one place, with a `NOISEGEN_*` environment override on each.
//!
//! Tuning this app by ear meant rebuilding the exe and reinstalling it; an env var
//! read once at startup means a restart with `$env:NOISEGEN_RELEASE_SECS = "3"` is
//! the whole loop. Values are validated (a garbage value falls back to the default,
//! a hostile one is clamped) but never repaired silently in some other way: what
//! `Settings::describe` logs is what runs.
//!
//! The defaults follow NightMasker (github.com/Ted-678/NightMasker), which ships
//! `coef 0.45/0.03` on a 0.5 s tick — an exponential with coefficient `c` stepped
//! every `dt` has time constant `-dt/ln(1-c)`, so that is τ_attack 0.84 s and
//! τ_release 16.4 s, and a 14 dB gate over the floor. Its cap is an absolute volume
//! (`maxVol 0.4`) which has no equivalent in our normalized chain; ours stays the
//! +6 dB ceiling the true-peak guard was measured against.

use std::str::FromStr;
use std::sync::LazyLock;

/// Shape of the adaptive law. `Copy` so the audio callback can carry one on the
/// stack instead of touching the environment or a lock mid-buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// Seconds of listening that set the floor before any band may move.
    pub calibration_secs: f32,
    /// Time constant chasing a louder room.
    pub attack_secs: f32,
    /// Time constant relaxing back toward the floor.
    pub release_secs: f32,
    /// Ceiling on any band's excess over its floor.
    pub max_boost_db: f32,
    /// How far above the floor a band must be before the law reacts at all.
    /// Below it the band holds its floor — a passing door slam is not a room.
    pub gate_db: f32,
}

/// NightMasker's shipped values, converted to time constants (see module docs).
pub const NIGHTMASKER: Tuning = Tuning {
    calibration_secs: 1.2,
    attack_secs: 0.84,
    release_secs: 16.4,
    max_boost_db: 6.0,
    gate_db: 14.0,
};

/// Everything a build might want to vary. Fades are milliseconds because that is
/// how the ramp code counts them.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub tuning: Tuning,
    pub fade_in_ms: f32,
    pub fade_out_ms: f32,
    pub crossfade_ms: f32,
    /// Silence given the fade to land before the process exits.
    pub quit_ms: u64,
    /// Requested output ring depth in frames. `0` means ask the host for its
    /// default. The default here is deliberately deep: in WASAPI shared mode the
    /// callback *period* is the device period no matter what we ask (cpal
    /// wasapi/device.rs:847), and `BufferSize::Default` passes 0 — the device
    /// period — so the ship build had a ring exactly one callback long, zero
    /// slack for a late wake-up. Deeper costs latency a masking noise does not
    /// care about and buys the right to be descheduled.
    pub ring_frames: u32,
}

impl Settings {
    fn read(lookup: &impl Fn(&str) -> Option<String>) -> Self {
        Settings {
            tuning: Tuning {
                calibration_secs: num(
                    lookup,
                    "CALIBRATION_SECS",
                    NIGHTMASKER.calibration_secs,
                    0.05..=60.0,
                ),
                attack_secs: num(lookup, "ATTACK_SECS", NIGHTMASKER.attack_secs, 0.01..=60.0),
                release_secs: num(
                    lookup,
                    "RELEASE_SECS",
                    NIGHTMASKER.release_secs,
                    0.01..=120.0,
                ),
                max_boost_db: num(lookup, "MAX_BOOST_DB", NIGHTMASKER.max_boost_db, 0.0..=24.0),
                gate_db: num(lookup, "GATE_DB", NIGHTMASKER.gate_db, 0.0..=40.0),
            },
            fade_in_ms: num(lookup, "FADE_IN_MS", 1500.0, 1.0..=60_000.0),
            fade_out_ms: num(lookup, "FADE_OUT_MS", 1000.0, 1.0..=60_000.0),
            crossfade_ms: num(lookup, "CROSSFADE_MS", 1000.0, 1.0..=60_000.0),
            quit_ms: num(lookup, "QUIT_MS", 600u64, 0..=60_000),
            ring_frames: num(lookup, "RING_FRAMES", 4096, 0..=192_000),
        }
    }

    /// The knobs as they will be applied, for the startup log.
    pub fn describe(&self) -> String {
        let t = &self.tuning;
        format!(
            "calibration {cal:.2} s, attack {attack:.2} s, release {release:.1} s, cap {cap:.1} dB, gate {gate:.1} dB, fades {fin:.0}/{fout:.0}/{xf:.0} ms, ring {ring} frames",
            cal = t.calibration_secs,
            attack = t.attack_secs,
            release = t.release_secs,
            cap = t.max_boost_db,
            gate = t.gate_db,
            fin = self.fade_in_ms,
            fout = self.fade_out_ms,
            xf = self.crossfade_ms,
            ring = self.ring_frames,
        )
    }
}

/// One read of the environment, at startup, before any audio thread exists.
pub static SETTINGS: LazyLock<Settings> =
    LazyLock::new(|| Settings::read(&|k| std::env::var(k).ok()));

/// A value, or the default if the variable is absent, unparseable, NaN, or outside
/// the range that still means what the name says.
fn num<T>(
    lookup: &impl Fn(&str) -> Option<String>,
    key: &str,
    default: T,
    range: std::ops::RangeInclusive<T>,
) -> T
where
    T: FromStr + PartialOrd + Copy,
{
    lookup(&format!("NOISEGEN_{key}"))
        .and_then(|v| v.trim().parse::<T>().ok())
        .filter(|v| range.contains(v))
        .unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded(pairs: &[(&str, &str)]) -> Settings {
        Settings::read(&|k| {
            pairs
                .iter()
                .find(|(name, _)| *name == k)
                .map(|(_, v)| (*v).to_string())
        })
    }

    #[test]
    fn no_environment_means_nightmasker() {
        let s = loaded(&[]);
        assert_eq!(s.tuning, NIGHTMASKER);
        assert_eq!(s.fade_in_ms, 1500.0);
        assert_eq!(s.ring_frames, 4096);
    }

    #[test]
    fn variables_override_only_themselves() {
        let s = loaded(&[("NOISEGEN_RELEASE_SECS", "3"), ("NOISEGEN_GATE_DB", "0")]);
        assert_eq!(s.tuning.release_secs, 3.0);
        assert_eq!(
            s.tuning.gate_db, 0.0,
            "a closed gate is a choice, not a typo"
        );
        assert_eq!(s.tuning.attack_secs, NIGHTMASKER.attack_secs);
        assert_eq!(s.tuning.calibration_secs, NIGHTMASKER.calibration_secs);
    }

    #[test]
    fn garbage_and_out_of_range_fall_back() {
        let s = loaded(&[
            ("NOISEGEN_ATTACK_SECS", "fast"),
            ("NOISEGEN_RELEASE_SECS", "nan"),
            ("NOISEGEN_CALIBRATION_SECS", "-3"),
            ("NOISEGEN_RING_FRAMES", "999999999"),
            ("NOISEGEN_FADE_IN_MS", "0"),
        ]);
        assert_eq!(s.tuning.attack_secs, NIGHTMASKER.attack_secs);
        assert_eq!(
            s.tuning.release_secs, NIGHTMASKER.release_secs,
            "NaN must not reach exp()"
        );
        assert_eq!(s.tuning.calibration_secs, NIGHTMASKER.calibration_secs);
        assert_eq!(s.ring_frames, 4096);
        assert_eq!(s.fade_in_ms, 1500.0, "a 0 ms fade is the click §4 forbids");
    }

    #[test]
    fn whitespace_and_namespaced_keys_tolerated() {
        let s = loaded(&[
            ("NOISEGEN_MAX_BOOST_DB", " 4.5 "),
            ("SOMEONE_ELSES_GATE_DB", "1"),
        ]);
        assert_eq!(s.tuning.max_boost_db, 4.5);
        assert_eq!(
            s.tuning.gate_db, NIGHTMASKER.gate_db,
            "only our prefix is ours"
        );
    }
}
