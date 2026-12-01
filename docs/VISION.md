# NoiseGen — Vision

**Status:** v3 · radical simplification. Supersedes v2.1.
**Platform:** Windows first.
**One line:** A tray icon with three sounds. Pick one, it plays. Pick Off, it stops. Nothing else.

---

## 1. Principles

| Principle | Means |
|---|---|
| **Simple** | One tray menu, one selection, no window, no slider, no mixer, no settings screen. Every control is a menu item. |
| **Lovable** | The fades are the interface. Nothing starts or stops on a hard edge. No focus steal, no toasts, never in Alt-Tab. Menu opens instantly. |
| **Complete** | Three colours, crossfade, fades, quit. Then it stops. |

**The bet:** sound is *generated*, not stored — so no audio assets, the binary is a few MB, and nothing loops.

**The corollary:** Windows already has a volume mixer, a device picker and a mute key. Duplicating any of them is a defect. **NoiseGen picks the sound; Windows controls the sound.**

---

## 2. What the user sees

Left-click **or** right-click the tray icon → same menu.

```
Off                 ✓
──────────
White
Pink
Brown
Adaptive           (only while an input device exists)
──────────
Start with Windows
Quit
```

- **`Off` is the first item, always enabled.** Stopping is the same gesture as starting.
- **Native checkmarks.** Exactly one checked among `Off` and the three sounds, and it is always the truth — the only status surface we have. `Adaptive` and `Start with Windows` carry their own independent checkmarks.
- **Menu built once at startup**, never rebuilt; selecting calls `set_checked` on the Off item, the three colours and Adaptive (4–5 items).
- **Tooltip carries the state:** `NoiseGen — Pink`, updated on change; `NoiseGen — no output device` when the device is gone.
- **No dialogs, ever** (§4).

| Click | What happens |
|---|---|
| Pick a colour (nothing playing) | fade **in** 1.5 s |
| Switch colour | **crossfade** 1.0 s (both generators alive) |
| Pick `Off` | fade **out** 1.0 s, *then* stop the stream (releases the device) |
| Quit | fade out 0.6 s (`NOISEGEN_QUIT_MS`), then wait out the queued tail (`queue_ms`, ~85 ms at the default 4096-frame ring on 48 kHz), exit |

**No UI exists for:** volume, mute, output device, per-sound level, layers. All Windows' job.

### Zero-window guarantee
The app has **no window at any point** — not on first run, not on error. Windows 11 parks new tray icons in the overflow flyout and there's no API to force-pin one; that's accepted. The icon is named and fully operable from inside the flyout. We do **not** open a first-run window to explain it. The one-time installer wizard (Inno Setup, Windows-drawn) is the sole exception; it is setup, not the app. On first install it plays nothing until the user picks a colour; on later launches it resumes the last colour (Adaptive still starts off).

---

## 3. The three sounds

All three are a single `fundsp` generator behind a gain and a fade. **No layers, no modulation, no composites.**

| Sound | Source |
|---|---|
| **White** | `fundsp::white()` |
| **Pink** | `fundsp::pink()` (Kellet cascade) |
| **Brown** | `fundsp::brown()` (leaky lowpole) |

Every sound is one line from the crate — there is no custom DSP at all. Details and the level-match rule are in **DSP.md**; they are not repeated here.

---

## 4. Architecture

### 4.1 Stack — five crates, nothing else

| Layer | Crate | Role |
|---|---|---|
| Tray + menu | **`tray-icon`** (+ `muda`, re-exported) | native menu, `set_checked`, `set_tooltip`, `set_icon` |
| Event loop | **`tao`** | wakes on `TrayIconEvent` / `MenuEvent` via `EventLoopProxy` |
| Audio | **`cpal`** | WASAPI output, device errors |
| DSP | **`fundsp`** | the generators |
| Registry / platform | **`windows`** | the `HKCU` registry (colour, Run key) |

No Tauri shell, no webview, no settings window. No `global-hotkey`, no `auto-launch` — those were cut (§6). The only non-crate code is the menu wiring, the callback, the fade and the persistence/startup glue. The `windows` crate is a direct dependency (`Cargo.toml`), used for the registry only. No single-instance mutex is implemented — a second launch is a second app.

### 4.2 Threads

```
tao event loop (main)        cpal callback thread
· tray + menu               · read current colour + target gain (atomics)
· MenuEvent → set target    · generators → gain → equal-power fade → out
· Quit                      · no alloc · no locks · no I/O
```
Control flows one way (a target + duration packed in a single `AtomicU64`, `Ordering::Relaxed`). The callback never blocks and never picks the device.

### 4.3 Device lifecycle — the one real trap
- **cpal ≥ 0.18 returns streams paused on every backend. `stream.play()` is mandatory.** Miss it and the app is silent forever — the likeliest "why no sound" bug here. (`UPGRADING.md` §7.)
- The error callback fires for far more than dead streams. Route **only** `ErrorKind::DeviceNotAvailable` / `HostUnavailable` / `StreamInvalidated` to recovery — those mean the stream is dead. Everything else must be left alone: `DeviceChanged` means cpal *already* rerouted the live stream ("no rebuild is required"), and rebuilding it there is exactly what turns a route change into permanent silence. `Xrun` is one glitch, `RealtimeDenied` still plays, `DeviceBusy` means retry later — none is a teardown. 0.18's `OutputCallbackInfo` exposes only `timestamp()`; there is **no `xrun()`** — a glitch surfaces as `ErrorKind::Xrun` on this same callback. On device loss the app drops the stream and sets the tooltip to `NoiseGen — no output device`; it does not rebuild, retry or fade back in — that is M3, not done. A colour is re-picked by the user to open the device again.
- No device at all: stay silent, keep the colour checked, tooltip says `no output device`. There is no 5 s retry loop — re-picking a colour rebuilds the stream. A balloon about someone's hardware isn't our news to break.
- Quit / Off: ramp to 0, then **drop the `Stream`** — that, not a `stop()` call, releases the device (cpal 0.18 has no timed stop; `StreamTrait` is only `play`/`pause`). The queued tail is waited out before the stream is dropped (`queue_ms`, ~85 ms at the default ring), so the fade is heard before the device is released.

---

## 5. V1 — done

| # | Feature | Done when |
|---|---|---|
| 1 | Tray menu: `Off` + White/Pink/Brown + `Adaptive` + `Start with Windows` + `Quit` | left *and* right click open it < 50 ms; one truthful checkmark per group |
| 2 | Three procedural colours | each from the §3 source, audible |
| 3 | Fades / crossfade | 1.5 s in, 1.0 s out, 1.0 s crossfade, **zero discontinuity** |
| 4 | Level match | switching colours changes perceived level **< 1.5 dB** (trims per [DSP.md §5](DSP.md)) |
| 5 | Tooltip status | reflects the colour; `no output device` when applicable |
| 6 | Device-loss recovery | **not delivered** — stream is dropped on device loss, tooltip set, no rebuild/retry/fade-back-in |
| 7 | Single instance + invisible to Alt-Tab | **not delivered** (single instance); no taskbar entry |
| 8 | Zero-window guarantee | no window on first run / error — the installer wizard is the one exception; not verified on a bare VM |
| 9 | Hardware-free tests | determinism, boundedness, level-match, click — `cargo test` green |

**Budgets (targets, not measured):** CPU < 1 % of a core · RSS < 20 MB · cold start → audible < 700 ms · 0 underruns over a 2 h soak · 0 allocations in the callback after `play()`.

---

## 6. Cut from v2 — and why it stays cut

Every item here needs a crate outside the tray/audio/DSP five, or a feature the menu can't be without a window. If reality forces one back, it's a deliberate decision, not a default.

| Dropped | Why |
|---|---|
| Deep Focus / Rainy Window / Cabin / Sleep, multi-layer presets | layers need a mixer; the composites (rain droplets, fan harmonics) need a custom DSP language. Gone. |
| **Grey noise** | the one colour `fundsp` doesn't ship — a `biquad` crate + an inverse-A fit for a fourth sound you can barely tell from white. Fails the buy-don't-build test; cut. |
| Sleep timer | a submenu + countdown for one nicety; Windows sleep works. |
| Autostart (`auto-launch`) | **shipped** via the registry Run key (`src/startup.rs`, menu item `Start with Windows`), not the `auto-launch` crate. |
| Global hotkey (`global-hotkey`) | 6th crate; no on-screen affordance. |
| Installer (NSIS), code signing, packaging | the **installer shipped** (Inno Setup, `installer.iss`); code signing is still absent — the setup exe is unsigned. |
| Loudness `calibrate` binary / generated trim table | three static colours → three hand-set constants ([DSP.md §5](DSP.md)). |
| Spectral + CPU CI (rustfft/Welch, ns/sample gate) | re-proves `fundsp`'s DSP, not our code. |
| macOS, V2 catalogue (storm/fireplace/babble), ducking, schedules | later, if ever. |

---

## 7. Non-goals

Volume/device/mute UI · **any window at all, including first-run or error** · a mixer · accounts · telemetry · cloud · audio packs · mobile · Linux · per-app virtual device · plugins · any medical or cognitive claim.

---

## 8. Risk register (survivors only)

| Risk | Mitigation |
|---|---|
| Windows 11 hides the icon in the overflow | **accepted** (§2): named, operable from the flyout; no window/balloon/nag |
| Missing `stream.play()` → silent app | integration check + review item (§4.3) |
| Menu rebuild on open → lag | build once, `set_checked` only |
| Level jump between colours | hand-set trims + the level-match test |
| An assigned (ramped-less) gain → click | the §5 click test; ramp every gain ([DSP.md §4](DSP.md)) |
| Scope creeps back toward a mixer | **the menu's item count *is* the roadmap.** A feature that can't be a menu item is rejected by default. |

---

## 9. Milestones

| | Deliver | Exit |
|---|---|---|
| **M1** | tray + menu + three `fundsp` colours through cpal, with fades | pick a colour → sound; pick Off → silence; `play()` proven on hardware |
| **M2** | equal-power crossfade, level-match trims, tooltip | colour switching is level-inaudible and clickless |
| **M3** | device-loss recovery, single instance, tests green | **not delivered** — only the stream-drop + tooltip fallback is; no rebuild, no retry, no single-instance check |

---

## 10. Open questions

1. `Off` vs `None` label — **settled**: `Off`.
2. Product name/id — `noisegen` is the repo id; the installer pins `AppId`, `DefaultDirName` (`%LOCALAPPDATA%\Programs\NoiseGen`) and `DefaultGroupName` (`NoiseGen`) in `installer.iss`, and the app is versioned `0.1.0` (`Cargo.toml`). The persisted key is the last-colour selection at `HKCU\Software\NoiseGen\Colour` (per-user, `src/prefs.rs`); `src/startup.rs` additionally writes the `HKCU\…\Run\NoiseGen` Run key for Start with Windows.
3. Licence — **settled**: MIT (2026-11-30); `cpal`/`tao` are Apache-2.0-only so their NOTICE applies either way.
