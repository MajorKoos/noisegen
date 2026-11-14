# NoiseGen — DSP Specification

**Purpose:** the single place that records *how* every sound is produced, with constants, so that generators are reproducible, the loudness table is regenerable, and the §9 tests in [VISION.md](VISION.md) assert against numbers instead of vibes.

This is the missing middle between VISION §4 (recipe names) and VISION §9 (tolerances).

**Scope:** V1 only — white, pink, brown, grey, rain-on-window, fan, plus the mixer, limiter, fades, and calibration that wrap them. V2 generators get their own sections when they are built.

---

## 1. Conventions

| Item | Decision |
|---|---|
| Sample format internally | `f32`, nominal range **−1.0 … +1.0** |
| Channels | Mono generated, duplicated to the device channel count. Stereo width is a V2 idea, not a V1 one. |
| Rate | Generated **directly at the device rate** (`fs`). No resampler. Every coefficient is derived from `fs` at stream build; nothing is hard-coded to 48 kHz except the loudness-measurement filters (§9). |
| Block size | **256 frames**. All parameter smoothing happens per block; per-sample work is only the filter/recursion. |
| Sample index | `n`, sample period `T = 1/fs` |
| "Corner" of a one-pole | `fc = (1 − a) / (2π) · fs` for `y[n] = a·y[n−1] + (1−a)·x[n]`, valid for `a → 1` |
| Hard rule | The audio callback performs **no allocation, no locking of UI-held mutexes, no I/O**. All coefficients are precomputed. |

### 1.1 The reuse rule

A primitive in this file is not a thing to write; it is a thing to *name*. If a maintained crate already does it, the crate is the implementation and this spec says which one — same licence terms as everything else here (MIT / Apache-2.0, see NOTICE.md), and `cargo deny` in CI refuses anything else.

| Concern | Crate | What is still ours |
|---|---|---|
| Biquad coefficients + state (§3.1) | `biquad` | which stage, at what corner and Q |
| Loudness measurement (§9.1) | `ebur128` | the targets in §9.3, and the trim table |
| Distributions (§2, §5) | `rand_distr` | which distribution fits the physics |
| FFT for the §10 tests | `rustfft` (dev only) | the Welch averaging |

Explicitly **not** used: `fundsp` — it is a filter-graph framework with its own allocation model, which collides with the §1 hard rule and our fixed 256-frame blocks. Take primitives, not frameworks. And `noise` on crates.io is Perlin/value noise for terrain, not audio colour; it looks exactly right in a `Cargo.toml` and is the wrong crate.

What a crate cannot give us is §4–§6: which spectrum, modulated how, shaped into what, so that a sound reads as rain rather than as filtered hiss. That is the product, and it is the only part of this file that is written as design rather than as a pointer.

---

## 2. Random source & determinism

- One independent PRNG **per generator instance**: `rand_chacha::ChaCha12Rng`, pinned. Not `SmallRng` — its backend is chosen by target features, so a §10.5 golden file rendered on one machine would not match another's. Never share one stream between layers — it would correlate the layers and is a debugging trap.
- Seed: random per run in production; **fixed per test** in CI. Same seed ⇒ bit-identical buffer (golden file).
- Colours use **uniform** white: `w = 2u − 1`, variance `1/3`. Do not hand-roll this; `Rng::random::<f32>()` then one subtraction.
- Anywhere a distribution other than uniform is needed — Gaussian (Box–Muller), log-normal droplet intervals, exponential inter-arrival times — use [`rand_distr`](https://docs.rs/rand_distr) (`rand_distr::Normal`, `LogNormal`, `Exp1`, `Poisson`). It samples from the same `ChaCha12Rng` and is deterministic under a fixed seed, so §10.5 still holds. **Do not implement Box–Muller.**
- "Uniform vs Gaussian" does not change the spectrum. Colour = spectrum, not histogram.

---

## 3. Filter primitives

> **Do not implement a filter.** Coefficients and state come from [`biquad`](https://docs.rs/biquad) (`no_std`, MIT OR Apache-2.0). Every filter in this file — rain HPF/LPF/shelf, droplet BPF, the grey peaking cascade, Light Focus's LPF, the fan turbulence stages — is one `Type` and a `Q`. The sections below specify *which* filter, at *what* corner and *what* Q; they deliberately do not specify coefficients, because transcribing the RBJ cookbook by hand is a per-row chance at being wrong and the crate has already been checked against scipy.

### 3.1 RBJ biquad — via `biquad`

```rust
let c = biquad::Coefficients::<f32>::from_params(
    biquad::Type::LowPass, fs.hz(), f0.hz(), biquad::Q_BUTTERWORTH_F32)?;
let mut lp = biquad::DirectForm2Transposed::<f32>::new(c);   // per channel, built once
```

| Spec item | Decision |
|---|---|
| Form | `DirectForm2Transposed` — cheapest and most stable for a filter whose coefficients are static, which is every filter we build. `DirectForm1` only if a stage ever has to be retuned mid-note; ours don't (§3.1 anti-pattern below). |
| Normalisation | The crate pre-divides by `a0`. Store `Coefficients`, never raw `b/a` arrays. |
| Retuning | `update_coefficients` / `replace_coefficients` (the latter returns the old pair so it can be freed off the audio thread — see §1 hard rule). |
| Guard rails | `from_params` already returns `Err(OutsideNyquist)` / `Err(NegativeQ)`. Propagate at stream build; never unwrap on the audio thread. The crate's Nyquist bound is `f0 < fs/2`; we still clamp to `f0 ≤ 0.45·fs` for margin. |
| **`Q` default** | `Q_BUTTERWORTH_F32` (= 1/√2) for every LPF/HPF/Peaking/shelf stage unless a row elsewhere says otherwise. It is the flattest-passband choice, so it adds no colour the calibration table then has to undo. The droplet resonator is the sole exception — §6.1. |

**Shelf and peaking gain convention.** `biquad` takes the gain **in dB** and applies `A = 10^(dB/40)` internally for `LowShelf`, `HighShelf` **and** `PeakingEQ`. Earlier revisions of this file stated `A = 10^(dB/20)` for `Peaking` and gave `a0 = 1+α`, `a2 = 1−α`; that is not the RBJ cookbook (which is `1+α/A`, `1−α/A`) and a cascade built from it lands off the §4.4 grey target. The row has been deleted rather than corrected, so there is nothing left to transcribe wrong.

**Anti-pattern:** recomputing coefficients per sample. Coefficients are recomputed only when `fs` or a tone parameter changes, written into a double-buffered slot, and picked up at a block boundary.

### 3.2 One-pole lowpass / leaky integrator

```
y[n] = a·y[n−1] + (1−a)·x[n]
```

### 3.3 DC blocker

```
y[n] = R·( y[n−1] + x[n] − x[n−1] ),   R = 0.9995
```
`fc ≈ (1−R)/(2π) · fs ≈ 3.8 Hz @ 48 kHz`. Applied to **pink and brown only**. Their one-pole banks contain near-DC poles, so any DC bias in the white source accumulates over hours of runtime — the symptom is a slow drift that only shows up after lunch, which is exactly the kind of bug a soak test must catch.

---

## 4. Colours

### 4.1 White
`out = 2u − 1`. Flat PSD. Spectral flatness target **≥ 0.9** over 100 Hz – 8 kHz.

### 4.2 Pink — Paul Kellet's parallel one-pole cascade (1999)

```
b0 = 0.99886·b0 + w·0.0555179
b1 = 0.99332·b1 + w·0.0750759
b2 = 0.96900·b2 + w·0.1538520
b3 = 0.86650·b3 + w·0.3104856
b4 = 0.55000·b4 + w·0.5329522
b5 = −0.7616·b5 − w·0.0168980
pink = b0+b1+b2+b3+b4+b5+b6 + w·0.5362
b6 = w·0.115926
```
- Rate-independent (pure recursion, no `fs` term). Do not "improve" it.
- Kellet notes peak amplitude ≈ 0.2, so a **×5** pre-trim is the traditional nominal. The *authoritative* level comes from §9 calibration, never from this constant.
- Lowest pole 0.99886 → flattens below ≈ 9 Hz. Inaudible; leave it.
- Follow with the §3.3 DC blocker.

### 4.3 Brown — leaky integrator

```
lastout = (lastout + w·k) / (1 + k),      k = 0.02     (nominal)
brown   = lastout · 3.5
```
Equivalent to one-pole `a = 1/(1+k)` with DC gain 1, so the corner is
`fc = k / (2π(1+k)) · fs ≈ 150 Hz @ 48 kHz`.

**The trap, stated plainly:** brown noise is `1/f²`, which never flattens, but *any* finite leak makes it flat below `fc`. With `k = 0.02` you get a genuine `−6 dB/oct` shelf from 150 Hz up and a plateau beneath. Two honest options:

| Option | `k` | fc @48k | Trade-off |
|---|---|---|---|
| **Comfortable (recommended)** | 0.02 | ≈ 150 Hz | No rumble under 150 Hz; laptop speakers don't just buzz; no long settle |
| Deep | 0.002 | ≈ 15 Hz | Audibly more "underwater", but settle time ≈ `1/((1−a)·fs)` ≈ 8 s and DC risk if the source is biased |

`k` **must scale with `fs`** to hold `fc` constant across devices (`k = 2π·fc/fs` approximately). Changing `k` invalidates the `3.5` normalisation — recalibrate (§9).

### 4.4 Grey — inverse equal-loudness-weighted white

Grey noise is white passed through the **inverse of a loudness weighting curve**, so that every octave band is perceived as equally loud rather than electrically equal.

Reference curve: **A-weighting** (IEC 61672-1), tabulated as dB relative to 1 kHz — the practical stand-in for the 40-phon ISO 226 contour from which it derives.

| f (Hz) | 63 | 125 | 250 | 500 | 1k | 2k | 4k | 8k | 16k |
|---|---|---|---|---|---|---|---|---|---|
| A(f) dB | −26.2 | −16.1 | −8.6 | −3.2 | 0 | +1.2 | +1.0 | −1.1 | −6.6 |
| grey gain = −A(f) | +26.2 | +16.1 | +8.6 | +3.2 | 0 | −1.2 | −1.0 | +1.1 | +6.6 |

Implementation decisions:

1. **Approximate with 3–4 RBJ peaking filters** (cascaded) fitted to the −A(f) table over 63 Hz – 16 kHz. A 512-tap FIR fits the curve better but costs ≈ 24.6 M MAC/s at 48 kHz, which alone would consume most of the < 1 % CPU budget (§7). Use the FIR **offline only**, as the reference target the biquad cascade is measured against.
2. **Clamp the low end at 63 Hz.** Extrapolating inverse-A to 20 Hz asks for +50 dB of bass; that is a heater, not a sound. Hold the 63 Hz value below 63 Hz and accept the documented deviation.
3. **Renormalise.** Inverse-A raises electrical power by a large margin; the §9 calibration is what puts grey at the reference loudness. Never ship grey at unity.
4. **Honesty note for the UI and this file:** A-weighting is defined for *low-level* tones, so grey built this way is "perceptually flat at moderate level", not flat at all levels. §9 tests it with the same weighting so the assertion stays self-consistent.

### 4.5 Blue / Violet (not in V1, cheap to add)
`blue[n] = w[n] − w[n−1]` (and one more difference for violet), then DC-block and calibrate. Kept here so nobody re-derives them.

---

## 5. Modulation doctrine — the anti-loop law

The product bet (§1 VISION) is *nothing ever loops*. That is a property of the modulators, not the noise.

> **No modulation source may be periodic.** All swells, gusts, breathing, and RPM drift are driven by **pink or brown noise through a one-pole**, never by an LFO, sine, `sin(n·…)`, or a fixed-interval scheduler.

| Modulation | Source | One-pole fc | Depth |
|---|---|---|---|
| Bed swell (rain, surf, wind) | pink | 0.05 – 0.2 Hz | ±1.5 dB (≤ ±3 dB max) |
| Machine RPM / amplitude drift | brown | 0.02 – 0.05 Hz | ±0.5 % frequency, ±1.5 dB |
| Droplet / crackle timing | Poisson or Cox (doubly-stochastic) process | — | log-uniform amplitudes |

Both halves of that row are `rand_distr`: a Cox process is a Poisson arrival stream (`Exp1` inter-arrival times) whose rate is itself noise, and the log-uniform amplitudes are `LogNormal`. Writing the sampling by hand is where "metronomic droplets" bugs hide.

Rules:
- Modulator bandwidth must be **below 0.5 Hz**. Anything faster becomes a rhythm you can count, and a countable rhythm is a loop with extra steps.
- Frequency jitter must stay **< 1 %** of the fundamental, or it beats audibly against its own harmonics.
- Random durations come from **log-normal**, not uniform — uniform intervals read as a machine.
- **Verification** is automated (§10.3); if the envelope spectrum has a bump, the sound fails CI.

---

## 6. V1 sound generators

### 6.1 Rain on window
Chain: `white → HPF → LPF → low-shelf → AM(pink) → + droplets`

| Param | Default | Range | Meaning |
|---|---|---|---|
| `hp_hz` | 400 | 200–800 | Removes the "washing machine" low end |
| `lp_hz` | 7000 | 4k–10k | The "is it indoors or on glass" control |
| `shelf_hz` | 200 | | Corner of the low-shelf below. The `hp_hz` slope alone is only 12 dB/oct, so the shelf is what actually stops the bed sounding like a washing machine. |
| `shelf_db` | −3 | −8…+2 | Dullness vs hiss |
| `am_depth_db` | 1.5 | 0–3 | Swell (§5) |
| `drop_rate` | 45 /s | 0–120 | Mean Poisson arrival rate |
| `drop_burst_p` | 0.15 | 0–0.4 | Probability an arrival is a cluster of 2–5 (a *Cox* process; plain Poisson still sounds metronomic to attentive ears) |
| `drop_decay_ms` | 1…8 log-uniform | | Each droplet: 2–6 ms noise burst through a BPF at 1.5–6 kHz, exponential decay |
| `drop_q` | 5 | | Droplet BPF Q. The §3.1 default of 0.707 is wrong here: a wide resonator turns a 2 ms burst into a whoosh, and a droplet must read as a *tick*. |
| `drop_gain_db` | +6 over bed RMS | | Burst peak relative to the bed's RMS. Below +3 the droplets vanish into the hiss and the sound reads as rain-without-glass; above +9 it becomes a dripping tap. |

The droplets are what makes it read as rain rather than hiss. Without them it is pink noise with a shelf, and users notice.

### 6.2 Fan / hum
Chain: `(harmonic stack + blade tone) + (turbulence bed) → AM(brown) → HPF 30 Hz`

| Param | Default | Range | Meaning |
|---|---|---|---|
| `f0_hz` | 55 | 40–90 | Motor fundamental |
| `harmonics` | 8 | 4–12 | Amplitude `1/k^1.3` |
| `blade_mult` | 5 | 3–7 | Blade-pass tone at `blade_mult · f0`, +6 dB — this is the "fan" cue |
| `turb_lp_hz` | 300 | 200–600 | Rumble bed level |
| `turb_bpf_hz` | 1800 | 1k–3k | Air hiss, low level (−18 dB) |
| `jitter_pct` | 0.4 | 0–0.9 | Brown-driven drift of `f0` (§5, must stay < 1 %) |

A pure tone stack sounds synthetic; a pure noise bed sounds like nothing. The harmonic stack *plus* turbulence plus sub-Hz jitter is what makes it a fan.

### 6.3 Presets are data, not code
`Preset { name, layers: [Layer { generator, params, trim_db }] }` in one table. Preset layer counts: Deep Focus 2 (brown + pink, HPF'd), Light Focus 1, Rainy Window 2 (+faint brown rumble), Cabin 2 (brown rumble + filtered white hiss), Sleep 1, White 1, Grey 1. **Adding a V2 sound should normally be a new row, not a new generator** — that is the point of the recipe taxonomy in VISION §4.

Light Focus's "gentler top end" (VISION §4) is one §3.1 LPF at `lp_hz = 6000`, `Q = 0.707`, after the pink generator. Not a shelf and not a second pole — the point is only to remove the pink hiss at the top without dulling it, and 6 kHz is where that hiss lives.

---

## 7. Master chain

```
per-layer: layer_out · 10^(trim_db/20)              (§9 supplies trim_db)
mix:       x = Σ layers
limiter:   see below
fade:      y = limiter(x) · g[n],  g ramped per block (§8)
```

**Soft-knee limiter** — always on, no user control, `T = 0.7`, `C = 0.891` (−1 dBFS):

```
|x| ≤ T          → y = x
|x| > T          → y = T + (C − T) · tanh( (|x| − T) / (C − T) )   · sgn(x)
```
Unity below 0.7 (so no colour change at reference levels), monotonically asymptotic to `C`, therefore **`|y| < C` for any input** — clipping is structurally impossible even with three layers at full trim. It stays in the build even though there is no volume UI, precisely because the *sum* is ours to break.

---

## 8. Fades & crossfades — why equal-power

Two **uncorrelated** noise sources sum in *power*: `p(t) = g₁(t)² + g₂(t)²`.

With a **linear** crossfade `g₁ = 1−t`, `g₂ = t`: at `t = 0.5`, `p = 0.25 + 0.25 = 0.5` → **−3.01 dB dip**. That dip is the "gap" people hear when switching sounds.

With an **equal-power** crossfade `g₁ = √(1−t)`, `g₂ = √t`: `p = 1` for all `t`. Constant. Required for all preset switches.

| Transition | Curve | Duration |
|---|---|---|
| Fade in (Off → sound) | equal-power, `g = √t` | 1.5 s |
| Fade out (sound → Off) | equal-power, `g = √(1−t)` | 1.0 s, *then* stop the stream |
| Preset switch | equal-power crossfade, both layers alive | 1.0 s |
| Sleep timer expiry | equal-power | final 30 s |
| Quit | equal-power | 0.6 s, then `Stream::stop(Some(200 ms))` to drain |

**Implementation rule (the lovable rule):** gain is never assigned. A block stores `g_start`, `g_end`, and interpolates per sample; a target change re-anchors `g_start` to the current value. A direct assignment is a step, a step is a click, and a click at 2 a.m. is a one-star review. This is a product rule enforced by the §10.4 click detector, not a stylistic preference.

---

## 9. Loudness calibration — producing the trim table

VISION §7 #4 requires **preset switching to change perceived level by < 1.5 dB**. Hand-tuned constants cannot hold that across generator changes, so the table is **generated**.

### 9.1 Measure — ITU-R BS.1770-4 integrated loudness, via `ebur128`

```rust
let mut m = ebur128::EbuR128::new(1, fs, ebur128::Mode::M)?;  // mono, any fs
m.add_frames_f32(&render)?;
let lufs = m.loudness_global()?;
```

[`ebur128`](https://docs.rs/ebur128) (MIT) implements the whole procedure — the two-stage K-weighting, 400 ms blocks at 75 % overlap, the −70 LUFS absolute and −10 LU relative gates, and the −0.691 offset — and, per its own docs, *"supports all samplerates by recalculation of the filter coefficients"*. That closes the trap this section used to warn about: there is no 44.1 kHz problem, so no resampling of the measurement input and no hand-derived coefficient sets. Verified against the source, not the readme: the non-test `energy_to_loudness` is `10·log₁₀(energy) − 0.691`.

Keep the constants as provenance only; nothing in `calibrate` computes them:

| Item | Value |
|---|---|
| Stage 1 (pre-filter) @48 kHz | `b = [1.53512485958697, −2.69169618940638, 1.19839281085285]`, `a = [1, −1.69065929318241, 0.73248077421585]` |
| Stage 2 (RLB HP) @48 kHz | `b = [1, −2, 1]`, `a = [1, −1.99004745483398, 0.99007226037020]` |
| Gates | −70 LUFS absolute, −10 LU relative, 400 ms / 75 % overlap |

**Do not implement K-weighting or the gating.** If a measurement ever disagrees with `ebur128`, the generator is wrong, not the meter.

The one judgement left to us is `Mode`: use `Mode::M` (momentary) for the 60 s render, which is what `loudness_global` integrates, and `Mode::I` when §10.2 asserts a finished preset. Mono `new(1, …)` is correct because the generators are mono (§1); if stereo width ever lands in V2, the channel weights `Gᵢ` start mattering and the call must say so.

### 9.2 Compute the trim
```
trim_db(g) = TARGET_LUFS − measured_LUFS(g)
```
Render each generator 60 s at nominal params with a fixed seed, measure, emit `trim_db` into the preset table **together with** `measured_LUFS`, the parameter hash, and the tool version. Any parameter change forces regeneration — the row that lies about its own inputs is how a loudness bug survives review.

### 9.3 Targets

| Preset group | Target |
|---|---|
| Focus / colour presets | **−33.0 LUFS** |
| Sleep, Cabin | **−36.0 LUFS** (3 dB lower; nightly use, VISION §11) |
| CI assertion | every preset within **1.5 LU** of its group target, and every pair within 1.5 LU of each other |

Regenerate with `cargo run --bin calibrate -- --fs 48000 --seconds 60` (the binary is part of M2; the *procedure* is normative now).

---

## 10. Measurement & test thresholds

Offline, deterministic, no audio device. 60 s render, fixed seed, `fs = 48000` unless stated.

**10.1 Spectra** — Welch PSD: Hann windows, 1 s segments, 50 % overlap, via [`rustfft`](https://docs.rs/rustfft) (dev-dependency only — it never enters the shipped binary). `RealFftPlanner` + a per-generator FFT plan built once in the test harness; the windowing and averaging around it are ours, and are ~30 lines of test code, not a primitive.

| Generator | Assertion |
|---|---|
| White | spectral flatness ≥ 0.9 over 100 Hz–8 kHz |
| Pink | per-octave-band slope within **±1.5 dB/oct** of −3 dB/oct, 63 Hz–8 kHz |
| Brown | per-octave band within **±2 dB** of −6 dB/oct from `fc` to 8 kHz; flat below `fc` |
| Grey | per-octave band, after A-weighting, flat within **2 dB**, 63 Hz–8 kHz |
| Grey vs FIR | biquad cascade within **3 dB** of the offline FIR reference |

**10.2 Level & integrity** — `|x| ≤ 1.0` always; brown/grey DC mean < 1e-3 over 60 s; 0 NaN/inf; RMS stable within 1 dB over 30 min soak; every preset within 1.5 LU of §9.3.

**10.3 Modulation periodicity** (enforces §5) — envelope = 100 ms RMS contour, detrended; its PSD across 0.01–2 Hz must not exceed its own 1/f trend by more than **3 dB** anywhere. A periodic LFO produces an enormous narrow bump; 1/f does not.

**10.4 Click detector** — across every fade, crossfade, preset switch, timer expiry, device rebuild and quit: `max|x[n] − x[n−1]|` below the threshold recorded from a known-good reference render. Any step discontinuity spikes it by orders of magnitude, so the threshold is not delicate.

**10.5 Determinism** — same seed ⇒ byte-identical 1 s buffer vs golden file.

**10.6 CPU** — ns/sample bench with a hard CI ceiling, budgeted at **< 1 % of one core for 3 layers @ 48 kHz** (VISION §7).

---

## 11. Open / must-verify-on-hardware

1. Does the WASAPI stream survive **resume from sleep**, or must we rebuild? Decides whether M4 needs an explicit resume hook.
2. Measured pink/brown slopes at **44.1 kHz and 96 kHz** — recursions are rate-independent but the *bands* we assert on are not.
3. Real CPU cost of the grey biquad cascade + rain droplet scatter on a 2015 dual-core.
4. Whether `f0 = 55 Hz` fan hum is reproducible on **laptop speakers** (it may be inaudible, in which case raise `f0` or strengthen the blade tone).
5. The `k` choice for brown (comfortable vs deep, §4.3) — needs ears, not math.

---

## 12. Sources

**Fetched and verified this session**
- Dependency/stream APIs: https://github.com/rustaudio/cpal (`UPGRADING.md` — 0.18 paused streams, `play()` required; `examples/beep.rs` — `CallbackInfo::xrun()`, `ErrorKind::DeviceChanged`, `Stream::stop(Some(Duration))`; `src/host/wasapi/stream.rs` — `IMMNotificationClient`)
- Crate licence fields: https://github.com/rustaudio/cpal · https://github.com/tauri-apps/tray-icon · https://github.com/tauri-apps/muda · https://github.com/tauri-apps/tao (`Cargo.toml`)

**Vendored and read this session (API surface confirmed against the crate source, not the readme)**
- `biquad` 0.6.0 — `Type` variants, `from_params` Nyquist/Q guards, DF1 vs DF2T trade-off, and the `A = 10^(dB/40)` shelf **and peaking** convention (`coefficients.rs`)
- `ebur128` 0.1.11 — "supports all samplerates by recalculation of the filter coefficients" (`lib.rs`); `energy_to_loudness` = `10·log₁₀(e) − 0.691` (`utils.rs`)
- `global-hotkey` 0.10.0 / `auto-launch` 0.6.0 — `GlobalHotKeyManager::register`, `AutoLaunchBuilder::build` + `enable`/`disable`/`is_enabled`

**Standard / published — implement against the primary text, not this summary**
- Paul Kellet, "Pink noise filters", 1999 — http://www.firstpr.com.au/dsp/pink-noise/ (cascade constants **and** the brown-noise recipe, reproduced in §4.2–4.3; re-check digits against the page before M3)
- R. Bristow-Johnson, Audio EQ Cookbook — biquad coefficient formulas (§3.1)
- ITU-R **BS.1770-4** — K-weighting coefficients, gating, LUFS definition (§9)
- IEC **61672-1** — A-weighting table (§4.4); ISO **226** — equal-loudness contours that A-weighting approximates
- Welch periodogram / PSD estimation (§10.1)
