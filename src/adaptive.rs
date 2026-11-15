//! Mic-adaptive masking (docs/ADAPTIVE.md): one checkable `Adaptive` item that
//! raises the per-band level of the selected colour toward the room's loud bands.
//!
//! Two cpal streams meet through `Gains`: the input callback analyses the room and
//! publishes 8 linear gains; the output callback reads them and shapes the colour
//! through 8 parallel bandpass chains. No mutex, no allocation, no buffer of mic
//! audio — samples are analysed inside the callback and dropped.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use fundsp::prelude::*;
use tao::event_loop::EventLoopProxy;

use crate::AppEvent;

/// NightMasker's octave set, 63 Hz–8 kHz (docs/ADAPTIVE.md).
pub const BANDS: [f32; 8] = [63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];
pub const Q: f32 = 1.414;

/// Seconds of listening before adaptation starts. The floor is captured while the
/// static colour already plays, so our own output sits *inside* the floor and the
/// adaptation can never pump itself (ADAPTIVE.md, trap 5).
pub const CALIBRATION_SECS: f32 = 3.0;

/// Hard per-band cap, chosen to fit the existing true-peak guard.
pub const MAX_BOOST_DB: f32 = 6.0;

/// The trim for the *shaped* chain that lands it on the same −33 LUFS as the direct
/// generator (§5). Eight bandpass Svf stages off a noise source do not sum to the
/// source's loudness, so the shaped path needs its own measured literal — the same
/// hand-measured-constant move as `TRIMS`, kept honest by `shaped_chain_matches_direct`.
pub const SHAPED_TRIMS: [f32; 3] = [0.033_225, 0.116_436, 0.349_506];

/// adaptive-white-noise's asymmetric law: react fast, relax slowly, so the sound
/// leans toward the room without fluttering at ~1 Hz.
const ATTACK_SECS: f32 = 0.3;
const RELEASE_SECS: f32 = 3.0;

/// Boost a band gets for a room level `rms` measured against its calibrated `floor`:
/// the excess over the floor in dB, clamped to no cut and to the +6 dB cap.
pub fn boost_db(rms: f32, floor: f32) -> f32 {
    if rms <= 0.0 || floor <= 0.0 {
        return 0.0;
    }
    (20.0 * (rms / floor).log10()).clamp(0.0, MAX_BOOST_DB)
}

/// One-pole move of `current` toward `target` over `dt` seconds.
pub fn smooth(current: f32, target: f32, dt: f32, tau: f32) -> f32 {
    current + (target - current) * (1.0 - (-dt / tau).exp())
}

struct Band {
    /// dt-weighted running mean square during calibration.
    energy: f32,
    span: f32,
    floor: f32,
    gain_db: f32,
}

impl Band {
    fn new() -> Self {
        Band { energy: 0.0, span: 0.0, floor: 0.0, gain_db: 0.0 }
    }

    fn calibrated(&self) -> bool {
        // `dt` arrives as a float, so 300 windows of 0.01 s sum to 2.9999998. The
        // window is a threshold, not an identity.
        self.span >= CALIBRATION_SECS - 1e-4
    }

    fn observe(&mut self, rms: f32, dt: f32) -> f32 {
        if !self.calibrated() {
            self.energy += rms * rms * dt;
            self.span += dt;
            if self.calibrated() {
                self.floor = (self.energy / self.span).sqrt();
            }
            return 1.0;
        }
        let target = boost_db(rms, self.floor);
        let tau = if target > self.gain_db { ATTACK_SECS } else { RELEASE_SECS };
        self.gain_db = smooth(self.gain_db, target, dt, tau);
        10.0f32.powf(self.gain_db / 20.0) // dB of band amplitude → linear gain
    }
}

/// The whole adaptive law over all 8 bands: calibration, then fast-up/slow-down.
/// Pure — fed per-band RMS, hands back linear gains, so the glue is testable with
/// synthetic numbers (ADAPTIVE.md, trap 1).
pub struct Adapt {
    bands: [Band; 8],
}

impl Adapt {
    pub fn new() -> Self {
        Adapt { bands: std::array::from_fn(|_| Band::new()) }
    }

    /// Test-only: the sound must stay static until every band has a floor.
    #[cfg(test)]
    pub fn ready(&self) -> bool {
        self.bands.iter().all(Band::calibrated)
    }

    /// `rms[b]` is the band's mic RMS over the last `dt` seconds.
    pub fn observe(&mut self, rms: &[f32; 8], dt: f32) -> [f32; 8] {
        let mut gains = [1.0f32; 8];
        for b in 0..8 {
            gains[b] = self.bands[b].observe(rms[b], dt);
        }
        gains
    }
}

/// The one hand-off between the two audio threads: 8 gains as f32 bits, relaxed,
/// plus the on/off bit the output callback needs to pick its path.
pub struct Gains {
    on: AtomicBool,
    bands: [AtomicU32; 8],
}

impl Gains {
    pub fn new() -> Self {
        Gains {
            on: AtomicBool::new(false),
            bands: std::array::from_fn(|_| AtomicU32::new(1.0f32.to_bits())),
        }
    }

    pub fn set_on(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
    }

    /// Where the direct↔shaped mix wants to be; the output callback ramps toward it so
    /// toggling never swaps noise streams on a discontinuity (§4's forbidden click).
    pub fn mix_target(&self) -> f32 {
        if self.on.load(Ordering::Relaxed) { 1.0 } else { 0.0 }
    }

    fn set_band(&self, i: usize, gain: f32) {
        self.bands[i].store(gain.to_bits(), Ordering::Relaxed);
    }

    pub fn read(&self) -> [f32; 8] {
        std::array::from_fn(|i| f32::from_bits(self.bands[i].load(Ordering::Relaxed)))
    }
}

/// The output-side mark: the selected colour through 8 parallel bandpass chains,
/// each carrying its published gain. The direct generator in `main.rs` stays alive
/// beside it and the callback crossfades between the two (see `mix` above).
pub struct Shaper {
    bands: [[Box<dyn AudioUnit>; 8]; 3],
}

fn bandpass(fc: f32) -> An<FixedSvf<f64, BandpassMode<f64>>> {
    bandpass_hz(fc as f64, Q as f64)
}

impl Shaper {
    pub fn new(rate: f64) -> Self {
        let mut s = Shaper {
            bands: [
                std::array::from_fn(|b| {
                    Box::new(white() >> bandpass(BANDS[b]) >> bandpass(BANDS[b])) as Box<dyn AudioUnit>
                }),
                std::array::from_fn(|b| {
                    Box::new(pink::<f32>() >> bandpass(BANDS[b]) >> bandpass(BANDS[b])) as Box<dyn AudioUnit>
                }),
                std::array::from_fn(|b| {
                    Box::new(brown::<f32>() >> bandpass(BANDS[b]) >> bandpass(BANDS[b])) as Box<dyn AudioUnit>
                }),
            ],
        };
        for chain in s.bands.iter_mut().flatten() {
            chain.set_sample_rate(rate);
        }
        s
    }

    /// One sample of slot `i` (`COLOURS` order), shaped by `gains`.
    pub fn sample(&mut self, i: usize, gains: &[f32; 8]) -> f32 {
        let mut mixed = 0.0f32;
        for b in 0..8 {
            mixed += gains[b] * self.bands[i][b].get_mono();
        }
        mixed
    }
}

/// The input-side analyser: 8 bandpass chains over the mic frame, accumulating
/// energy for `Adapt`. Lives in the input callback's thread, like `GENS`.
struct Analyser {
    chains: [Box<dyn AudioUnit>; 8],
    sumsq: [f32; 8],
    adapt: Adapt,
}

impl Analyser {
    fn new(rate: f64) -> Self {
        let mut a = Analyser {
            chains: std::array::from_fn(|b| {
                Box::new(bandpass(BANDS[b]) >> bandpass(BANDS[b])) as Box<dyn AudioUnit>
            }),
            sumsq: [0.0; 8],
            adapt: Adapt::new(),
        };
        for chain in a.chains.iter_mut() {
            chain.set_sample_rate(rate);
        }
        a
    }
}

thread_local! {
    /// One per input thread. cpal spawns a thread per stream, so dropping and
    /// rebuilding the stream starts a fresh calibration — which is the rule: nothing
    /// is persisted, every enable re-listens to the room (ADAPTIVE.md).
    static ANALYSER: RefCell<Option<Analyser>> = const { RefCell::new(None) };
}

/// Open the default input device at its own default config. The mic frames are
/// summed to mono, filtered into the 8 bands, and reduced to per-band RMS right
/// here: nothing is buffered, written or sent anywhere, and dropped at return.
pub fn build_input_stream(
    gains: &Arc<Gains>,
    proxy: &EventLoopProxy<AppEvent>,
) -> Option<cpal::Stream> {
    let device = cpal::default_host().default_input_device()?;
    let config = device.default_input_config().ok()?;
    let rate = config.sample_rate() as f64;
    // Written like `build_stream` rather than `.max(1)`: fundsp's prelude `Num` trait is
    // in scope here and collides with `Ord::max` on the u16 channel count.
    let channels = if config.channels() == 0 {
        1
    } else {
        config.channels() as usize
    };

    let gains = gains.clone();
    let data_fn = move |data: &[f32], _info: &cpal::InputCallbackInfo| {
        ANALYSER.with(|slot| {
            let mut cell = slot.borrow_mut();
            let a = cell.get_or_insert_with(|| Analyser::new(rate));
            let frames = data.len() / channels;
            if frames == 0 {
                return;
            }
            a.sumsq.fill(0.0);
            for frame in data.chunks(channels) {
                let mono = frame.iter().sum::<f32>() / frame.len() as f32;
                for i in 0..8 {
                    let mut out = [0.0f32; 1];
                    a.chains[i].tick(&[mono], &mut out);
                    a.sumsq[i] += out[0] * out[0];
                }
            }
            let inv = (1.0 / frames as f32).sqrt();
            let mut rms = [0.0f32; 8];
            for i in 0..8 {
                rms[i] = a.sumsq[i].sqrt() * inv;
            }
            let published = a.adapt.observe(&rms, frames as f32 / rate as f32);
            for i in 0..8 {
                gains.set_band(i, published[i]);
            }
        });
    };

    let err_fn = {
        let proxy = proxy.clone();
        move |e: cpal::Error| {
            // The same three kinds and only those mean the stream is dead (§4.3);
            // the whole error story is "adaptive stops, the sound keeps playing".
            let dead = matches!(
                e.kind(),
                cpal::ErrorKind::DeviceNotAvailable
                    | cpal::ErrorKind::HostUnavailable
                    | cpal::ErrorKind::StreamInvalidated
            );
            if dead {
                let _ = proxy.send_event(AppEvent::AdaptiveLost);
            }
        }
    };

    let stream = device
        .build_input_stream::<f32, _, _>(config.config(), data_fn, err_fn, None)
        .ok()?;
    stream.play().ok()?;
    Some(stream)
}

/// docs/ADAPTIVE.md trap 1: tests cover *our* glue — the level law, the caps, the
/// analyser's band wiring, and that the shaped chain at unity still lands inside
/// the §5 gate. Nothing tests `fundsp`'s filters or cpal's WASAPI.
#[cfg(test)]
mod tests {
    use super::*;
    use ebur128::{EbuR128, Mode};

    const DT: f32 = 0.01; // one analysis window
    const GAIN_CAP: f32 = 3.981_071_7; // 10^(6/20)

    /// `n` windows of `rms`, then the published gains.
    fn feed(adapt: &mut Adapt, rms: f32, n: usize) -> [f32; 8] {
        let mut gains = [1.0; 8];
        for _ in 0..n {
            gains = adapt.observe(&[rms; 8], DT);
        }
        gains
    }

    #[test]
    fn boost_maps_excess_and_caps() {
        assert_eq!(boost_db(1.0, 1.0), 0.0, "at the floor, no change");
        assert_eq!(boost_db(0.5, 1.0), 0.0, "below the floor, never a cut");
        // +6.02 dB excess clamps to the cap; a dead floor can't divide.
        assert_eq!(boost_db(2.0, 1.0), MAX_BOOST_DB);
        assert_eq!(boost_db(0.0, 0.0), 0.0);
        assert_eq!(boost_db(1.0, 0.0), 0.0);
        let mut prev = f32::NEG_INFINITY;
        for e in 0..40 {
            let db = boost_db((1.0 + e as f32 * 0.01).powi(10), 1.0);
            assert!(db >= prev, "mapping must be monotonic in the excess");
            assert!((0.0..=MAX_BOOST_DB).contains(&db), "{db} dB outside the cap");
            prev = db;
        }
    }

    #[test]
    fn calibration_happens_first() {
        let mut adapt = Adapt::new();
        feed(&mut adapt, 1.0, ((CALIBRATION_SECS / DT) as usize) - 1);
        assert!(!adapt.ready(), "calibration must last the full window");
        // During calibration the sound is untouched: static, gains at unity.
        assert_eq!(feed(&mut adapt, 8.0, 1), [1.0; 8]);
        assert!(adapt.ready());
    }

    #[test]
    fn gains_rise_fast_and_fall_slow() {
        // The law smooths in dB, so assert in dB: one time constant covers 63 % of the
        // distance to the target.
        let db = |g: f32| 20.0f32 * g.log10();
        let mut adapt = Adapt::new();
        feed(&mut adapt, 1.0, (CALIBRATION_SECS / DT) as usize);
        assert!(adapt.ready());
        // One 0.3 s attack constant toward a capped 6 dB excess → ~3.8 dB.
        let rising = feed(&mut adapt, 8.0, (ATTACK_SECS / DT) as usize);
        assert!(db(rising[0]) > 3.5, "after 0.3 s up: {:.2} dB", db(rising[0]));
        assert!(rising.iter().all(|&g| g <= GAIN_CAP + 1e-4), "cap breached: {rising:?}");
        // Back to the floor: over the same 0.3 s window a 3 s release keeps 90 % of the
        // gain, where the attack had moved 63 % of the way.
        let holding = feed(&mut adapt, 1.0, (ATTACK_SECS / DT) as usize);
        assert!(db(holding[0]) > 3.0, "release must lag the attack: {:.2} dB", db(holding[0]));
        // Three release constants later it is essentially quiet.
        let falling = feed(&mut adapt, 1.0, (3.0 * RELEASE_SECS / DT) as usize);
        assert!(db(falling[0]) < 0.2, "after 9 s down: {:.2} dB", db(falling[0]));
    }

    #[test]
    fn gains_are_monotonic_in_room_level() {
        let mut prev = 0.0;
        for step in 0..6 {
            let mut adapt = Adapt::new();
            feed(&mut adapt, 1.0, (CALIBRATION_SECS / DT) as usize);
            let loud = 2.0f32.powi(step);
            let gains = feed(&mut adapt, loud, (1.0 / DT) as usize);
            assert!(gains[0] >= prev - 1e-4, "a louder band must not gain less");
            prev = gains[0];
        }
    }

    /// The wiring this cannot get wrong without a named bug: which filter gets which
    /// frequency. A 1 kHz tone must be dominated by the 1 k band (index 4).
    /// One-off §5 derivation, like `level_match::derive_trims`: the shaped chain is a
    /// different filter from the direct generator, so its trims are measured here, by
    /// hand, and pasted into `SHAPED_TRIMS`. No generated table, no calibration binary.
    #[test]
    #[ignore = "one-off derivation: run with --include-ignored --nocapture"]
    fn derive_shaped_trims() {
        const TARGET: f64 = -33.0;
        let mut shaper = Shaper::new(48_000.0);
        for i in 0..3 {
            let mut meter = EbuR128::new(1, 48_000, Mode::M | Mode::TRUE_PEAK).unwrap();
            let mut peak = 0.0f32;
            let mut block = vec![0.0f32; 4_800];
            for _ in 0..(30 * 48_000 / block.len()) {
                for b in block.iter_mut() {
                    *b = shaper.sample(i, &[1.0; 8]);
                    peak = peak.max(b.abs());
                }
                meter.add_frames_f32(&block).unwrap();
            }
            let unity = meter.loudness_momentary().unwrap();
            let tp = meter.true_peak(0).unwrap();
            let trim = 10f64.powf((TARGET - unity) / 20.0) as f32;
            println!(
                "colour {i}: unity {unity:+.3} LUFS peak {peak:.4} tp {:.2} dBTP -> trim {trim:.6}",
                tp.log10() * 20.0
            );
        }
    }

    #[test]
    fn a_one_khz_tone_lands_in_the_one_k_band() {
        let rate = 48_000.0f32;
        let mut chains: [Box<dyn AudioUnit>; 8] =
            std::array::from_fn(|b| Box::new(bandpass(BANDS[b]) >> bandpass(BANDS[b])) as _);
        for chain in chains.iter_mut() {
            chain.set_sample_rate(rate as f64);
        }
        let mut energy = [0.0f32; 8];
        let n = (rate * 0.5) as usize;
        for k in 0..n {
            let t = k as f32 / rate;
            if t < 0.05 {
                continue; // let the filters settle before measuring
            }
            let s = (2.0 * std::f32::consts::PI * 1000.0 * t).sin();
            for (i, chain) in chains.iter_mut().enumerate() {
                let mut out = [0.0f32; 1];
                chain.tick(&[s], &mut out);
                energy[i] += out[0] * out[0];
            }
        }
        let loudest = energy
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
            .unwrap()
            .0;
        assert_eq!(loudest, 4, "band energies {energy:?}");
    }

    /// The shaped chain at its trim is what plays while calibration runs and at every
    /// toggle's far end, so it must land inside the §5 gate on its own: the same
    /// 30 s / 48 kHz / −33 LUFS recipe, the same −1 dBTP ceiling.
    #[test]
    fn shaped_chain_at_unity_holds_the_level_gate() {
        const MAX_DBTP: f64 = -1.0;
        const TARGET: f64 = -33.0;
        let mut shaper = Shaper::new(48_000.0);
        for (i, trim) in SHAPED_TRIMS.iter().enumerate() {
            let mut meter = EbuR128::new(1, 48_000, Mode::M | Mode::TRUE_PEAK).unwrap();
            let mut peak = 0.0f32;
            let mut block = vec![0.0f32; 4_800];
            for _ in 0..(30 * 48_000 / block.len()) {
                for b in block.iter_mut() {
                    *b = trim * shaper.sample(i, &[1.0; 8]);
                    peak = peak.max(b.abs());
                }
                meter.add_frames_f32(&block).unwrap();
            }
            let shaped = meter.loudness_momentary().unwrap();
            assert!(shaped.is_finite(), "colour {i} metered {shaped}");
            assert!(peak <= 1.0, "colour {i} shaped peaks at {peak}");
            assert!(
                meter.true_peak(0).unwrap().log10() * 20.0 <= MAX_DBTP,
                "colour {i} shaped true peak over {MAX_DBTP} dBTP"
            );
            assert!(
                (shaped - TARGET).abs() < 0.5,
                "colour {i}: shaped {shaped:.2} LUFS, target {TARGET} — re-measure SHAPED_TRIMS"
            );
        }
    }
}
