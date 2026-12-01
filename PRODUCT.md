<!-- impeccable:product-schema: 1 -->

**Platform:** windows — a desktop tray app (not web, iOS or Android; Impeccable's native
ios/android design guidance does not apply).

## Stack

Rust, edition 2021, a single binary crate (`src/main.rs`, no library target). Five runtime crates,
and that ceiling is a product rule, not an accident: `tao` (event loop) + `tray-icon`
(native tray + menu) + `cpal` (WASAPI output) + `fundsp` (the noise generators) + `windows`
(the platform/registry crate). `ebur128` is a
dev-dependency only — it measures the level trims in tests and never ships. Release profile is
`opt-level = 3`, `lto = "thin"`, `strip`. No webview, no Tauri shell, no windowing toolkit.

## Users

One primary user: the author, on their own machine. This was a dogfooding tool; the repo is now public with a v0.1.0 release (installer + portable exe), so the tool is distributed — but it is still designed and tuned for one user.
The scenario is always the same — sitting at a desk wanting a steady, non-jarring background sound
for comfort (speech, traffic, or tinnitus), reaching for it the way you'd reach for a fan, and then
forgetting it exists.

Because there is exactly one user, "complete" is judged by what actually irritates that person over
a normal day, not by a feature checklist. A failure that can be demonstrated by living with the app
is worth fixing; a failure that only exists as a hypothetical is not. This is the same bar the
engineering uses.

## Purpose

A tray icon with three sounds. Pick one, it plays; pick Off, it stops; nothing else. The product's
value is generation, not storage — the noise is synthesised live, so there are no audio assets, the
binary is a few MB, and nothing loops audibly.

Positioning against subscription ambience apps is implicit and unfought: NoiseGen is free, local,
offline, and has no account. It is not marketed against anyone and makes no claim about focus,
health, or cognition.

## Why the sound exists

The person opening the menu wants **comfort** — a soft, constant cover for an environment that is
too quiet, too unpredictable, or tinnitus-amplifying. Not a sharp focus tone and not entertainment.
This drives the two things the product optimises:

- **It must be survivable all day**, so it sits at a low fixed level (−33 LUFS) and the three
  colours are matched so switching them is level-inaudible.
- **Nothing may ever startle**, so nothing begins or ends on a hard edge — every gain change is a
  fade, including Off.

The use is personal comfort. The **product itself makes no medical or cognitive claim** and never
will — that is a standing non-goal, and the distinction is load-bearing.

## Context

The product id/paths question is settled in-code: `installer.iss` pins `AppId`, `DefaultDirName` (`%LOCALAPPDATA%\Programs\NoiseGen`) and `DefaultGroupName` (`NoiseGen`); nothing beyond the two persisted values described in Constraints is written.

The repository's own documents are the source of truth and must be read before changing anything:
`docs/VISION.md` (scope, architecture, the cut list, the open questions) and `docs/DSP.md` (the
generators, the level-match rule, the tests). `DESIGN.md` records the visual system. The product's
entire interface is one native menu — `Off`, `White`, `Pink`, `Brown`, `Adaptive` (present only while an input device exists), `Start with Windows`, and `Quit` — plus an icon
tooltip that carries state (`NoiseGen — Pink`).

## Inclusion and Constraints

- **Windows first**, and only Windows is implemented. macOS is a "later, if ever".
- **No window at any point** — not on first run, not on error, and never from the running app. The installer's one-time wizard is the sole exception: it is Windows-drawn and is not part of the running app.
- **A per-user installer exists** (`installer.iss`, Inno Setup, `PrivilegesRequired=lowest`) —
  installs under `%LOCALAPPDATA%`, adds a Start-menu entry, and on uninstall removes the
  Start-with-Windows Run key the app's own menu toggle (`src/startup.rs`) may have written. The
  earlier "no installer, just run the binary" line is retired: packaging earns its place by giving
  the app a Start-menu entry and an uninstaller. The **running app still never opens a window**;
  the installer's one-time wizard is Windows-drawn and is the sole exception to the Zero-Surface
  Rule, which governs the app, not setup.
- **The five-crate ceiling.** A sixth crate, or any feature that can't be a menu item, is rejected
  by default and needs reality to force it back in.
- **The menu's item count *is* the roadmap.** That sentence governs all scope decisions.
- **Licence:** MIT (decided 2026-11-30). Two values are persisted: the last-colour selection
  (`HKCU\Software\NoiseGen\Colour`, `src/prefs.rs`) and the Start with Windows Run key
  (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\NoiseGen`, written by `src/startup.rs`).
  The installer deletes both on uninstall (the Run key only when it points at the installed exe).
- **Label copy is fixed:** sentence-case `Off / White / Pink / Brown / Quit / Adaptive / Start with Windows`, em-dash in the
  tooltip, no other punctuation, no `None` (settled toward `Off`).

## Voice & Identity Commitments

The name is `NoiseGen` (the repo id `noisegen`); there is no separate product identity yet. Voice,
in the few places it appears at all, is terse and flat: a three-word tooltip, no exclamation, no
warmth, no guidance. The app never talks to the user beyond stating its state. The only thing the
app draws is a procedural filled disc; the app icon is the same disc on a neutral charcoal plate,
drawn by the build and never stored as an asset (DESIGN.md). There is no logo or wordmark.

## Evidence on Hand

**Real and verified:**
- The level trims are *measured* against −33 LUFS with `ebur128`, and a true-peak guard keeps output
  in range; the level-match assertion is a passing test.
- The equal-power fade math is proven clickless in review and the app was run on real hardware with
  the owner's verdict that it works with no issues.
- The repo is public and v0.1.0 has been released: `noisegen.exe` (portable) and `NoiseGen-Setup.exe`
  (installer) are published as release assets. The assets are not code-signed.

**Targets, NOT results — do not cite these as achieved:** CPU < 1 %, RSS < 20 MB, cold-start →
audible < 700 ms, 0 underruns over a 2-hour soak, 0 allocations after `play()`. These are budgets in
VISION §5 that have not been measured.

**Absent — future work must not fabricate any of it:** no testimonials, no user studies or clinical
or cognitive evidence, no benchmarks or perf measurements, no press, no app-store listings, no
pricing, no screenshots (there is no window to screenshot), no wordmark or marketing collateral, no macOS build.

## Strategy

- **The job is to disappear.** Success is a full day of the user not thinking about NoiseGen. Every
  decision that adds surface area — a dialog, a window, a tooltip that nags, a menu item beyond the roadmap — is a
  regression against the actual goal, so "more" is almost always wrong and "nothing" is the default.
- **Correctness is measured by surviving contact with one real day.** A bug earns a fix when the
  author hits it; the same bar that stopped speculative error handling and speculative rebuild
  logic. This is why device-loss recovery is scoped to M3 rather than built on theory.
- **It is kept alive, not finished.** There is no v1.0 ceremony and no feature calendar; it runs on
  the author's machine indefinitely and accretes a nicety only when reality forces one. The repo is
  public with a v0.1.0 release (installer + portable exe); packaging and the licence are done and
  the release assets are the distribution.

## Release process

- Bump `AppVersion` in `installer.iss` and `version` in `Cargo.toml` together.
- Build: `cargo build --release`, then `ISCC.exe installer.iss`.
- The release assets are `noisegen.exe` (the portable binary) and `NoiseGen-Setup.exe` (the installer, written to `target\NoiseGen-Setup.exe`). They are not code-signed.

## Accessibility & Inclusion

No product-specific accessibility requirement has been established. Two facts worth preserving:
state is conveyed **visually** (tooltip + the menu's checkmarks) and not audibly, which is
acceptable for this use; and the icon must stay named and fully operable inside the Windows 11
notification-overflow flyout, since that is where Windows parks it and the product will not nag the
user to pin it. There is no motion to accommodate because there is no window — the product's motion
is audible (the fades), which no reduced-motion setting reaches.
