# NoiseGen

A Windows tray app that plays a steady background sound — white, pink, or brown noise — for comfort.

## What it is and why

NoiseGen is a small tray app for a steady, non-jarring background sound — speech, traffic, or tinnitus — the way you'd reach for a fan. The noise is synthesised live; there are no audio assets, the binary is a few MB, and there is no account and no network access. It makes no medical or cognitive claim; it is a comfort tool.

## The menu

The menu is the only interface, in this order: `Off`, a separator, `White`, `Pink`, `Brown`, `Adaptive` (present only while an input device exists), a separator, `Start with Windows`, `Quit`. One checkmark among `Off` and the three colours; `Adaptive` and `Start with Windows` carry independent checkmarks.

The tooltip carries the state: `NoiseGen — Pink` (any colour), `NoiseGen — Off`, or `NoiseGen — no output device`. The last appears only after a mid-session device-loss event, not at startup: on launch the tooltip shows `NoiseGen — Off` even when no output device is present.

## Install

The repo ships a per-user Inno Setup installer (`installer.iss`):

- `PrivilegesRequired=lowest`
- Installs to `%LOCALAPPDATA%\Programs\NoiseGen`
- Adds a Start-menu entry
- The uninstaller removes the Start-with-Windows Run key and the `HKCU\Software\NoiseGen\Colour` value

Inno Setup's compiler (`ISCC.exe`) is not on `PATH`. Point the build at it explicitly, e.g. `%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe`. The installer's one-time wizard is the sole exception to the no-window rule.

## Build from source

```
cargo build --release
& "<path-to>\ISCC.exe" installer.iss
```

(or `ISCC.exe installer.iss` if it is on your `PATH`)

The installer is written to `target\NoiseGen-Setup.exe`.

## Run / use

Launch the app. On first install it plays nothing until you pick a colour; on later launches it resumes the last colour; Adaptive always starts off. On startup the tooltip shows `NoiseGen — Off`; if a colour was restored from the registry, the tooltip and the tray icon's tint then reflect that colour. Left- or right-click the tray icon to open the menu.

Windows 11 may park the icon in the notification-overflow flyout. That is accepted — the icon is named and operable from inside the flyout.

## Development

```
powershell -NoProfile -File check.ps1
```

This runs rustfmt, clippy with `-D warnings`, and `cargo test`. It must be green. `cargo test` runs the suite — in-module `#[cfg(test)]` tests and the `tests/ico_layout.rs` integration test (which checks the generated `.ico`'s byte layout). Two one-off DSP trim-derivation tests are `#[ignore]`d; run them manually with `--include-ignored --nocapture` when re-deriving the trims.

## Release

The public repo publishes v0.1.0 with two release assets: `noisegen.exe` (portable) and `NoiseGen-Setup.exe` (installer). The installer built in this repository is written to the gitignored `target\` directory, so the release assets — not a local build — are the distribution. Neither asset is code-signed.

## Build prerequisites

- Rust (cargo)
- The Windows SDK's `rc.exe` (or set the `RC_EXE` environment override — `build.rs` supports it) to compile the icon resource; without it the build still succeeds but the app is built without the app icon
- Inno Setup 6 (`ISCC.exe`) for the installer

## Environment overrides

Every knob in `src/settings.rs` has a `NOISEGEN_*` environment variable override. Defaults shown; values are validated at startup and out-of-range values fall back to the default.

- `NOISEGEN_CALIBRATION_SECS` — seconds of listening before any band may move (default 1.2)
- `NOISEGEN_ATTACK_SECS` — time constant chasing a louder room (default 0.84)
- `NOISEGEN_RELEASE_SECS` — time constant relaxing back toward the floor (default 16.4)
- `NOISEGEN_MAX_BOOST_DB` — ceiling on any band's excess over its floor (default 6.0)
- `NOISEGEN_GATE_DB` — how far above the floor a band must be before the law reacts (default 14.0)
- `NOISEGEN_FADE_IN_MS` — fade-in length in ms (default 1500)
- `NOISEGEN_FADE_OUT_MS` — fade-out length in ms (default 1000)
- `NOISEGEN_CROSSFADE_MS` — colour-switch crossfade length in ms (default 1000)
- `NOISEGEN_QUIT_MS` — silence given the fade to land before exit in ms (default 600)
- `NOISEGEN_RING_FRAMES` — requested output ring depth in frames; 0 asks the host for its default (default 4096)

## Docs

- `PRODUCT.md` — intent, constraints
- `DESIGN.md` — visual system
- `docs/VISION.md` — scope, architecture, cut list, open questions
- `docs/DSP.md` — generators, level-match, tests
- `docs/ADAPTIVE.md` — adaptive masking

## Licence

MIT — see `LICENSE`. Copyright (c) 2026 MajorKoos.
