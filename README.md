# NoiseGen

A tray icon with a list of sounds. Pick one, it plays. Pick **Off**, it stops. Nothing else.

No window. No volume slider (Windows has one). No output-device picker (Windows has that too). No audio files — every sound is generated procedurally, so nothing ever loops.

**Windows first. macOS in V2.**

---

## Status

**Design complete, implementation not started.** This repository currently contains documentation only — no code builds yet. The build instructions below describe the intended layout and are marked as such.

| Milestone | State |
|---|---|
| Vision, UX, V1/V2 scope | ✅ [docs/VISION.md](docs/VISION.md) |
| DSP specification | ✅ [docs/DSP.md](docs/DSP.md) |
| M0 — workspace, `tao` + `tray-icon` + `muda` shell, CI | ⬜ |
| M1 — first preset audible, fades and crossfade working | ⬜ |
| M2–M5 — presets, calibration, device recovery, installer | ⬜ see VISION §13 |

## Read this first

1. **[docs/VISION.md](docs/VISION.md)** — what the product is and is *not*. §3 is the exact end-user experience; §7 is the V1 feature list with acceptance criteria; §12 is the non-goals list, and it is load-bearing: several entries exist because they were proposed and rejected.
2. **[docs/DSP.md](docs/DSP.md)** — constants, formulas, modulation doctrine, and the calibration procedure behind the loudness table.
3. **[NOTICE.md](NOTICE.md)** — dependency licences.

## Design constraints worth knowing before you touch code

- **The app never opens a window.** Not on install, not on first run, not on error. The Windows 11 tray-overflow situation is accepted deliberately (VISION §3.5) — do not "fix" it with a tutorial dialog.
- **No volume or device UI.** Those belong to the OS. The internal soft limiter stays, because a multi-layer preset can still sum past 0 dBFS.
- **One active preset.** Layers exist *inside* presets, never as a user-facing mixer.
- **Gain is never assigned, only ramped.** Every level change is a per-block interpolation. This is what prevents clicks, and there is a CI test for it (DSP §8, §10.4).
- **No periodic modulation. Ever.** All swells come from pink/brown noise through a one-pole. This is what makes the "nothing loops" claim true, and it is also tested (DSP §5, §10.3).

## Intended layout

```
crates/
  noisegen-core/     pure DSP: rng, filters, generators, mixer, limiter, fades. No cpal, no tauri.
  noisegen-audio/    cpal stream lifecycle, device enumeration, device-change recovery machine
  noisegen-app/      tao event loop, tray icon, menu, hotkey, autostart, single instance, config
  calibrate/         offline tool that generates the per-preset trim table (DSP §9)
ui/                  — absent by design; there is no webview
docs/                VISION.md, DSP.md, NOTICE.md
```

`noisegen-core` must stay free of device and UI types so that the DSP tests run on any machine with no audio hardware.

## Building (planned — not yet wired up)

Prerequisites when M0 lands:

- Rust stable (MSVC toolchain on Windows)
- Visual Studio Build Tools, for the `windows`-crate links
- No WebView2 or Node.js requirement — the app has no webview

```sh
cargo build                          # debug
cargo run --package noisegen-app     # tray icon appears; menu lists presets
cargo run --bin calibrate            # regenerate the loudness trim table (DSP §9)
cargo test                           # hardware-free DSP suite
```

Release packaging: NSIS installer, no WebView2 prerequisite. The exact bundling tool is chosen at M5 (VISION §14).

## Where things live at runtime

- Icon: the system tray / notification area, including inside the Windows 11 overflow flyout. Left-click or right-click opens the same menu.
- Tooltip reads `NoiseGen — <preset>`, or `NoiseGen — no output device`.
- Config: `%APPDATA%\noisegen\config.json` (final path depends on the product name — an open item, VISION §14). Written atomically, versioned, migrated on load. It does **not** store an output device; the app follows the OS default.

## Licence

**Not yet chosen.** See NOTICE.md for the third-party licences we must comply with regardless. Picking the app's own licence is an open decision (VISION §14) and it needs to happen before a public release, not before M0.
