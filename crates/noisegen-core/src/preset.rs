//! Presets are data, not code (DSP §6.3). Adding a V2 sound should be a new row
//! in [`V1_PRESETS`], not a new generator.

/// A generator recipe and its parameters. Variants exist only for the recipes
/// named in DSP §4 and §6 — no speculative parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Generator {
    /// DSP §4.1 — `out = 2u − 1`.
    White,
    /// DSP §4.2 — Paul Kellet's parallel one-pole cascade. Rate-independent.
    Pink,
    /// DSP §4.3 — leaky integrator. `k` scales with `fs` to hold the corner.
    Brown {
        /// Nominal 0.02 → ≈150 Hz corner. Must be derived as `2π·fc/fs`.
        k: f32,
    },
    /// DSP §4.4 — white through inverse A-weighting, low end clamped at 63 Hz.
    Grey,
    /// DSP §6.1 — white → HPF → LPF → low-shelf → AM(pink) → droplets.
    RainOnWindow {
        /// Nominal 400 Hz. Removes the "washing machine" low end.
        hp_hz: f32,
        /// Nominal 7000 Hz. The "indoors or on glass" control.
        lp_hz: f32,
        /// Nominal −3 dB. Dullness vs hiss.
        shelf_db: f32,
        /// Nominal 1.5 dB swell (DSP §5).
        am_depth_db: f32,
        /// Nominal 45/s mean Poisson arrival rate.
        drop_rate: f32,
        /// Nominal 0.15 — probability an arrival is a cluster of 2–5.
        drop_burst_p: f32,
    },
    /// DSP §6.2 — (harmonic stack + blade tone) + turbulence bed → AM(brown) → HPF.
    Fan {
        /// Nominal 55 Hz motor fundamental.
        f0_hz: f32,
        /// Nominal 8, amplitude `1/k^1.3`.
        harmonics: u32,
        /// Nominal 5 — blade-pass tone at `blade_mult · f0`, +6 dB.
        blade_mult: f32,
        /// Nominal 300 Hz rumble bed.
        turb_lp_hz: f32,
        /// Nominal 1800 Hz air hiss at −18 dB.
        turb_bpf_hz: f32,
        /// Nominal 0.4 % brown-driven drift of `f0`. Must stay < 1 %.
        jitter_pct: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
    pub generator: Generator,
    /// Applied as `10^(trim_db/20)` per layer (DSP §7).
    ///
    /// Zero everywhere until M2: DSP §9 makes this table *generated* by the
    /// calibrate tool, and a hand-tuned constant here would be a row that lies
    /// about its own inputs.
    pub trim_db: f32,
}

/// Per-preset loudness group (DSP §9.3). The target is normative; the trim that
/// reaches it is not known until measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoudnessGroup {
    /// −33.0 LUFS.
    Focus,
    /// −36.0 LUFS — 3 dB lower for nightly use (VISION §11).
    Night,
}

impl LoudnessGroup {
    pub fn target_lufs(self) -> f32 {
        match self {
            Self::Focus => -33.0,
            Self::Night => -36.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub group: LoudnessGroup,
    pub layers: &'static [Layer],
}

/// DSP §6.3 fixes the layer counts: Deep Focus 2, Light Focus 1, Rainy Window 2,
/// Cabin 2, Sleep 1, White 1, Grey 1.
pub const V1_PRESETS: &[Preset] = &[
    Preset {
        id: "deep-focus",
        name: "Deep Focus",
        group: LoudnessGroup::Focus,
        // brown + pink, high-passed so laptop speakers don't just buzz (VISION §4).
        layers: &[
            Layer {
                generator: Generator::Brown { k: 0.02 },
                trim_db: 0.0,
            },
            Layer {
                generator: Generator::Pink,
                trim_db: 0.0,
            },
        ],
    },
    Preset {
        id: "light-focus",
        name: "Light Focus",
        group: LoudnessGroup::Focus,
        layers: &[Layer {
            generator: Generator::Pink,
            trim_db: 0.0,
        }],
    },
    Preset {
        id: "rainy-window",
        name: "Rainy Window",
        group: LoudnessGroup::Focus,
        // rain + droplets + faint rumble.
        layers: &[
            Layer {
                generator: Generator::RainOnWindow {
                    hp_hz: 400.0,
                    lp_hz: 7000.0,
                    shelf_db: -3.0,
                    am_depth_db: 1.5,
                    drop_rate: 45.0,
                    drop_burst_p: 0.15,
                },
                trim_db: 0.0,
            },
            Layer {
                generator: Generator::Brown { k: 0.02 },
                trim_db: 0.0,
            },
        ],
    },
    Preset {
        id: "cabin",
        name: "Cabin",
        group: LoudnessGroup::Night,
        // airplane: rumble + hiss.
        layers: &[
            Layer {
                generator: Generator::Brown { k: 0.02 },
                trim_db: 0.0,
            },
            Layer {
                generator: Generator::White,
                trim_db: 0.0,
            },
        ],
    },
    Preset {
        id: "sleep",
        name: "Sleep",
        group: LoudnessGroup::Night,
        layers: &[Layer {
            generator: Generator::Brown { k: 0.02 },
            trim_db: 0.0,
        }],
    },
    Preset {
        id: "white",
        name: "White",
        group: LoudnessGroup::Focus,
        layers: &[Layer {
            generator: Generator::White,
            trim_db: 0.0,
        }],
    },
    Preset {
        id: "grey",
        name: "Grey",
        group: LoudnessGroup::Focus,
        layers: &[Layer {
            generator: Generator::Grey,
            trim_db: 0.0,
        }],
    },
];

impl Preset {
    pub fn by_id(id: &str) -> Option<&'static Preset> {
        V1_PRESETS.iter().find(|p| p.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// VISION §3.1 lists the menu labels; they must match the table exactly, in
    /// order, because the menu is generated from this data.
    #[test]
    fn preset_names_and_order_match_the_menu() {
        let names: Vec<&str> = V1_PRESETS.iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            [
                "Deep Focus",
                "Light Focus",
                "Rainy Window",
                "Cabin",
                "Sleep",
                "White",
                "Grey",
            ]
        );
    }

    /// DSP §6.3 states the layer counts; drift here changes the sound silently.
    #[test]
    fn layer_counts_match_dsp_6_3() {
        let counts: Vec<usize> = V1_PRESETS.iter().map(|p| p.layers.len()).collect();
        assert_eq!(counts, [2, 1, 2, 2, 1, 1, 1]);
    }

    #[test]
    fn cabin_and_sleep_sit_3db_below_the_focus_group() {
        assert_eq!(LoudnessGroup::Focus.target_lufs(), -33.0);
        assert_eq!(LoudnessGroup::Night.target_lufs(), -36.0);
        assert_eq!(Preset::by_id("cabin").unwrap().group, LoudnessGroup::Night);
        assert_eq!(Preset::by_id("sleep").unwrap().group, LoudnessGroup::Night);
    }

    #[test]
    fn preset_ids_are_unique_and_lookup_works() {
        for p in V1_PRESETS {
            assert_eq!(
                V1_PRESETS.iter().filter(|o| o.id == p.id).count(),
                1,
                "duplicate id {}",
                p.id
            );
            assert!(Preset::by_id(p.id).is_some());
        }
        assert!(Preset::by_id("nope").is_none());
    }
}
