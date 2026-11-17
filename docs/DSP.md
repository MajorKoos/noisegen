# NoiseGen — DSP Spec

**Purpose:** how the three colours are produced and made to behave (matched level, clickless fades), so the code and the few tests have fixed numbers to hit.

**Scope:** V1 is three single sounds — **White, Pink, Brown**. One generator each, one gain, one fade. No layers, no modulation, no composites. The old spec's grey noise, rain/fan generators, Cox-process droplets, harmonic stacks, sub-Hz modulation doctrine and the calibration *pipeline* are gone: they were the over-engineering, and they existed to serve named multi-layer presets this app no longer has.

---

## 1. Conventions

| Item | Decision |
|---|---|
| Sample format | `f32`, range −1.0…+1.0 |
| Channels | Mono, duplicated to the device count. |
| Rate | Generated straight at the device rate. No resampler. Nothing hard-coded to 48 kHz except the §5 test render rate. |
| Hard rule | The cpal callback does **no allocation, no lock of a UI-held mutex, no I/O**. Coefficients are precomputed at stream build. |

### 1.1 What we buy

The whole product bet is to buy the DSP, not re-derive it. That reverses the old spec, which banned `fundsp` on allocation grounds — `fundsp` is an `AudioNode` graph that samples per-frame and holds no allocator in the hot path once built, so the ban was wrong. We use it.

| Concern | Crate | What is still ours |
|---|---|---|
| White / pink / brown | **`fundsp`** (`white()`, `pink()`, `brown()`) | picking the unit, setting its seed |
| Level matching (§5) | **`ebur128`** (test only) | the three hardcoded trims |
| Stream / device | **`cpal`** | the callback and the fade |

`fundsp::pink()` *is* Paul Kellet's cascade; `fundsp::brown()` *is* a leaky lowpole with the standard corner. We do not transcribe those recursions — the crate ships them, tested. What a crate can't give us is only the glue: routing, gain, equal-power fade.

---

## 2. Determinism — free

`fundsp`'s `Noise` holds a `seed: Option<u64>` and advances by a counter hash, so it is reproducible without our own PRNG. Set it through the node's `Setting`/`Parameter::Seed`; call `reset()` and the same seed replays bit-identically. Production uses a random seed; the §6 golden test uses a fixed one. There is no `rand_chacha` pinning — that whole section existed to make a hand-rolled RNG reproducible that we no longer own.

---

## 3. The three colours

All three are one generator → one gain (§5). f32.

### 3.1 White
`fundsp::white()` → `An<Noise>`. Flat. Gain from §5.

### 3.2 Pink
`fundsp::pink::<f32>()` → white through `pinkpass` (Kellet's parallel one-pole cascade, −3 dB/oct). Rate-independent, needs nothing from us.

### 3.3 Brown
`fundsp::brown::<f32>()` → white through `lowpole_hz(10) * dc(13.7)` (−6 dB/oct). Low corner is built in, so it does not run away to DC; the only reason to add our own DC blocker is a soak test that *shows* drift — if there is none, don't.

---

## 4. Fades — the interface (equal-power)

Tray-only means the fade is the *only* feedback a click gets, so it's a product rule, not polish. Two uncorrelated sources sum in **power**, so linear crossfades dip −3 dB at the midpoint — the "gap" people hear on a switch. Use equal-power:

| Transition | Curve | Length |
|---|---|---|
| Off → colour | `g = √t` | 1.5 s |
| colour → Off | `g = √(1−t)`, **then** stop the stream | 1.0 s |
| switch colour | equal-power crossfade, both generators alive | 1.0 s |

**Rule:** gain is never assigned, only ramped. A block carries `g_start`/`g_end` and interpolates per sample; a new target re-anchors `g_start` to the current value. A direct assignment is a step; a step is a click; a click at 2 a.m. is a one-star review. This is enforced by the §6 click test.

---

## 5. Level matching

Three hand-measured gain constants, one target. Switching colours must not change perceived level — brown at unity is a wall, white at unity is a hiss, so a raw table would be unusable.

- Target: all three to **−33 LUFS** (one value; there is no sleep preset to sit lower).
- Produce the three constants **once**, by hand, with `ebur128` (`Mode::M` over a 30 s render per colour at 48 kHz), and commit them as literals in the preset table.
- **No `calibrate` binary, no generated table, no param-hash/tool-version provenance.** That machinery existed to keep a 7-preset multi-layer catalogue in sync automatically. Three static colours are re-measured by hand when §3 changes, which is rare enough that a build step is the over-engineering. §6's test is what keeps them honest when someone edits a filter.

---

## 6. Tests (hardware-free, deterministic)

We test **our** code — routing, gain, fade, determinism — not `fundsp`'s DSP, which is correct upstream. So there is no spectral-shape CI (no Welch/rustfft re-proving that pink is −3 dB/oct) and no CPU-ceiling gate yet; add one only if real hardware is short.

| Test | Assertion |
|---|---|
| Determinism | same seed ⇒ byte-identical 1 s buffer vs a golden file (§2) |
| Bounded & clean | \|x\| ≤ 1.0 always; 0 NaN/inf; brown DC mean < 1e-3 over 60 s |
| Level match | all three colours within **1.5 LU** of each other (`ebur128`) — catches a re-tuned filter breaking §5 |
| Click | `max|x[n]−x[n−1]|` across fade-in/out and every colour switch stays under a reference threshold — catches an assigned gain (§4) |

A plain `cargo test`. Run `check.ps1` before committing: rustfmt, `clippy --all-targets -D
warnings`, then the tests — nothing in git enforces them, so the script and the habit are
the gate. A soak run (30 min, watch RMS + memory) before shipping, by hand.

---

## 7. Must verify on hardware

1. **cpal ≥ 0.18 returns streams paused — `stream.play()` is mandatory.** Miss it, the app is silent forever. The likeliest "no sound" bug in the project.
2. Does a WASAPI stream survive **resume from sleep**, or must we rebuild it?
3. Brown sounds right on **laptop speakers** (deep brown may be inaudible there — that's a level/gain judgement, not a math one).

---

## 8. Sources

- `fundsp` 0.23 — `white`/`pink`/`brown` and `Noise{ seed, Parameter::Seed }` read from `prelude.rs`/`noise.rs`, not the readme: https://github.com/SamiPerttu/fundsp
- `ebur128`, `cpal` — APIs verified against crate source; cpal pause-on-return: https://github.com/rustaudio/cpal `UPGRADING.md`
- Paul Kellet, "Pink noise filters" (1999) — inside `fundsp::pink`: http://www.firstpr.com.au/dsp/pink-noise/
- ITU-R BS.1770-4 (via `ebur128`).
