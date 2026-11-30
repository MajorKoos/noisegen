# NoiseGen

A Windows tray app that plays a steady background sound — white, pink, or brown noise — for comfort.

## What it is and why

NoiseGen is a small tray app for a steady, non-jarring background sound — speech, traffic, or tinnitus — the way you'd reach for a fan. The noise is synthesised live; there are no audio assets, the binary is a few MB, and there is no account and no network access. It makes no medical or cognitive claim; it is a comfort tool.

## The menu

The menu is the only interface: `Off`, `White`, `Pink`, `Brown`, `Quit`, plus `Adaptive` (present only while an input device exists) and `Start with Windows`. One checkmark among `Off` and the three colours; `Adaptive` and `Start with Windows` carry independent checkmarks.

The tooltip carries the state: `NoiseGen — Pink`, or `NoiseGen — no output device` when there is no output device.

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

Launch the app. On first install it plays nothing until you pick a colour; on later launches it resumes the last colour; Adaptive always starts off. Left- or right-click the tray icon to open the menu.

Windows 11 may park the icon in the notification-overflow flyout. That is accepted — the icon is named and operable from inside the flyout.

## Development

```
powershell -NoProfile -File check.ps1
```

This runs rustfmt, clippy with `-D warnings`, and `cargo test`. It must be green. `cargo test` runs the suite — in-module `#[cfg(test)]` tests. Two one-off DSP trim-derivation tests are `#[ignore]`d; run them manually with `--include-ignored --nocapture` when re-deriving the trims.

## Docs

- `PRODUCT.md` — intent, constraints
- `DESIGN.md` — visual system
- `docs/VISION.md` — scope, architecture, cut list, open questions
- `docs/DSP.md` — generators, level-match, tests
- `docs/ADAPTIVE.md` — adaptive masking

## Licence

MIT — see `LICENSE`. Copyright (c) 2026 MajorKoos.
