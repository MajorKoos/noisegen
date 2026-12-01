# NoiseGen — Adaptive Mode

**Status:** built. The numbers in this spec were the opening guess; the ones that ship are in
`src/settings.rs` (`NIGHTMASKER`, each with a `NOISEGEN_*` override) and drift is what this
section got wrong once already, so nothing is restated here. What follows is the design and its
traps, which still hold. If this grows sections, it is becoming the old over-engineered spec again.

Prior art this copies, in whole or in part: **Ted-678/NightMasker** (Swift) — the 8-octave-band
architecture; **evilegi/adaptive-white-noise** (JS) — the fast-up/slow-down level law. Read both
sources before coding; do not redesign what they already proved.

What it is: one menu item, **Adaptive**. When on, the mic listens to the room and the selected
colour's per-band gains rise to cover loud bands — masking, like the office-masking systems
commercial buildings already ship. When off, NoiseGen is exactly what it is today. No window,
no slider, no calibration dialog, no new crate; the only persisted value is the last-colour selection (`HKCU\Software\NoiseGen\Colour`, see `src/prefs.rs`).

## Mic gating

The mic opens ONLY while a colour is playing AND Adaptive is checked — `adaptive_should_open` in
`src/main.rs` is the one rule: `wanted && current.is_some()`. This is the "Off is off" rule:
Off never has the mic open, whatever the checkmark says.

- The Adaptive checkmark is the user's *intent*, not the mic's state. `sync_checks` renders
  `adaptive_wanted`, so "checked" never silently means "mic is open".
- The mic starts only through `sync_adaptive`, which is called on every selection change. When the
  mic stream fails to open (unplugged, busy, …), the intent is honestly dropped (`adaptive_wanted = false`)
  and the item unchecks rather than lie about the mic being open.
- Picking Off drops the mic stream, and a later pick of a colour re-opens it.
- When the mic dies mid-session (`on_adaptive_lost`), adaptation stops, the sound keeps playing
  static, and the item unchecks.

## What we will do

- **One menu item.** `Adaptive`, checkable, next to the colours. Item count is the roadmap;
  this is the roadmap item. Tooltip stays `NoiseGen — Pink` format.
- **Zero new crates.** cpal 0.18 has `default_input_device` + `build_input_stream` (verified in
  registry source). fundsp 0.23 has `bandpass()` (`prelude64.rs:1969`, an `Svf` — runtime-
  settable cutoff/Q, verified). That is the whole feature's inventory.
- **Two streams, one shared atomic per band.** Input callback runs the analyser, output callback
  shapes the sound. They meet through 8 `AtomicU32` (f32 bits), written by input, read by
  output. No mutex in any audio path — existing DSP §1 hard rule extends to this.
- **8 fixed octave bands, 63 Hz–8 kHz** (NightMasker's set: 63/125/250/500/1k/2k/4k/8k). Cascaded
  bandpass `Svf`s per band, Q ≈ 1.414, measuring per-band energy. No FFT — the filter bank *is*
  the analyser, which is why rustfft is not needed.
- **Generate, don't store.** NightMasker pre-renders 12 s band-limited loop buffers. We do not:
  the existing `fundsp` generator feeds 8 parallel bandpass branches with live gains, summed.
  PRODUCT.md: "the product's value is generation, not storage." Keeping this also keeps
  nothing-loops-audibly true.
- **Calibration = the menu click.** For the first calibration window after enabling, the per-band
  mic RMS *is* the baseline floor (captured while the static colour already plays, so our own
  output is inside the floor and adaptation means *above what we already produce*). No calibration
  binary, table or provenance — the same cut DSP §5 made for level trims.
- **Level law** (adaptive-white-noise's, simplified): per-band target gain rises toward the band's
  excess-over-floor, dead below a gate and clamped at a hard cap; smoothing fast up, slow down.
  Because the floor already contains our own output, the gate is subtracted rather than used as a
  switch — see the note in `src/adaptive.rs` on why NightMasker's numbers can't both be literal.
  Total output keeps the existing true-peak guard; with adaptive off the shaped chain
  must sit inside the existing 1.5 LU level-match gate.
- **Graceful absence.** No default input device at startup → the item is not added. Input stream
  dies (unplug is a real boundary) → adaptive stops, sound continues static, item unchecks. That
  is the entire error story.
- **Privacy line:** mic samples are analysed inside the callback and dropped. Nothing buffered,
  nothing written, nothing sent. This never changes.

## What we will not do

- **No active noise cancellation.** Anti-phase output needs mic→speaker transfer-function
  estimation (`aec`-class work); wrong sign makes it louder. Ruled out earlier this project;
  it stays ruled out. The word "cancellation" does not appear in copy.
- **No ML.** No DeepFilterNet/ONNX/tract (that is ClearMic's world — a mic *voice cleaner*, a
  different product, ruled out as prior art).
- **No UI.** No window, no tray-popover slider, no per-band anything. Adaptive is a boolean.
- **No Adaptive persistence.** Adaptive stays off at every start; the mic never reopens on its
  own. No profile files, no %APPDATA% entries, no learned baselines carried across sessions.
  (The last-colour selection is persisted separately — see `src/prefs.rs` — and is not part of Adaptive.)
- **No user EQ, no presets, no band editing.** If 8 fixed bands prove insufficient in real use,
  that is a new decision with demonstrated evidence — not a slider added now.
- **No resampler, no device chooser.** Each stream takes its device's own default config; the
  analyser does not need to share the output's rate.
- **No loop buffers / audio assets.** See "Generate, don't store" above.
- **No device-loss recovery machinery** beyond the two-line fallback above. The rebuild-on-error
  loop stays parked; it returns only if a real day proves it.
- **No sixth crate, no webview.** If the five-crate ceiling blocks the feature, the feature
  loses.

## Traps we will not fall into

1. **Endless test cycles.** Rule: tests only our glue — band-RMS smoothing, gain mapping,
   caps, monotonicity — fed *synthetic* buffers (a 1 kHz tone must land in the 1 k band; gain
   mapping must be monotonic and respect the +6 dB cap). Never test fundsp's filters or cpal's
   WASAPI (upstream's job, DSP §6 rule). No mic in CI. No spectral-shape CI. A test exists only
   with a named bug it would have caught — the standing "prove we need it" rule, applied before
   writing, not after the fifth round of churn.
2. **Recompiling the world after a one-line change.** `cargo check` between edits, dev profile
   only. `lto = "thin"` release builds happen when producing an artifact (installer), not while
   iterating. New code lives in `src/adaptive.rs`, not smeared through `main.rs`; unit tests are
   `#[cfg(test)]` in-module (no lib target — it's a bin crate and stays one).
3. **Wiring code we should get off the shelf.** Decided: cpal input, fundsp `bandpass`/`pink`,
   std atomics. Do **not** hand-roll an SVF biquad, do not add rustfft/rubato/rodio/realfft to
   "help". Before using any API, read it in the pinned registry source (`~/.cargo/registry/.../
   cpal-0.18.2`, `fundsp-0.23.0`) — including the claims in this document; this doc is not
   authority over source.
4. **Not using the examples.** cpal 0.18.2's `examples/recording.rs` is the canonical
   input-stream setup (device, config, error callback) — copy its shape. NightMasker's
   `BandFilter`/`AnalyzerBank` types are the algorithm template — port their math, not their
   AVAudioEngine plumbing. adaptive-white-noise's peak-hold/decay + hold-duration thresholds are
   the level law. All three are read *as source*, per the standing rule.
5. **The feedback howl.** Our output re-enters our mic; naive loops pump the loud bands and grow.
   Defences already in the design: floor captured with our own sound playing, per-band hard cap,
   slow release. If it still pumps on real hardware, that is a *demonstrated* failure — fix it
   then, with the recording as proof, not by pre-emptive speculative damping now.
6. **Speculative machinery creep.** No calibration pipeline, no generated tables, no param-hash
   provenance, no rebuild-on-any-error loop — every one of these existed in the old spec and was
   deleted as over-engineering. Adaptive mode inherits that cut, not a new one.
7. **Resurrecting Plan A.** The EQ-curve webview editor is not "part two" of this. If adaptive
   mode works, the editor may never be needed. It returns only by explicit decision.
8. **Overstated claims.** This is comfort masking measured by one real day, not DSP heroics and
   not health. Copy stays flat: the item says `Adaptive`, the tooltip says the state, nothing
   promises quiet.

## Acceptance

`cargo test` green on synthetic glue tests, then **one** hardware session: enable Adaptive in a
real room with speech/traffic present; the sound audibly thickens toward the room and never
howls or pumps faster than ~1 Hz; disable → identical to today. That session is the milestone.

## Sources

- Ted-678/NightMasker — Swift, 8-octave adaptive masking (`BandFilter`, `AnalyzerBank`,
  `NoiseFactory`). https://github.com/Ted-678/NightMasker
- evilegi/adaptive-white-noise — JS, level-only adaptation (peak-hold decay, hold-duration
  debounce, fast-up/slow-down). https://github.com/evilegi/adaptive-white-noise
- abdulmanan69/active-noise-cancellation ("ClearMic") — ruled out as prior art: DeepFilterNet
  voice denoiser, not masking. https://github.com/abdulmanan69/active-noise-cancellation
- `fundsp` 0.23.0 `bandpass`/`pink` — registry source, `prelude64.rs`, `svf.rs`.
- `cpal` 0.18.2 input API + `examples/recording.rs` — registry source.
