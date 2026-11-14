# NoiseGen — End-to-End Vision

**Status:** Vision v2.1 · tray-only redesign (supersedes v1's window+mixer model)
**v2.1:** the Windows 11 tray-overflow situation is an **accepted condition** — no first-run window. See §3.5.
**Platform:** Windows first, macOS later
**One line:** A tray icon with a list of sounds. Pick one, it plays. Pick Off, it stops. Nothing else.

---

## 1. Product principles

| Principle | Operational meaning |
|---|---|
| **Simple** | One tray menu. One selection. No window, no volume slider, no mixer, no wizard, no accounts. Every setting that exists is a menu item, so there is nothing to learn. |
| **Lovable** | The fades *are* the interface. Nothing ever starts or stops on a hard edge. The app never steals focus, never shows a toast after first run, never adds itself to Alt-Tab. The menu opens instantly, every time. |
| **Complete** | V1 ships presets, persistence, sleep timer, autostart, hotkey, device-loss recovery, installer, icon states, and a hardware-free test suite. Then it stops growing. |

**The core bet:** sound is *generated*, not stored. Presets are procedural, so nothing loops, the download is a few MB, and we ship zero audio assets.

**The corollary this revision commits to:** the user's own OS already has a volume mixer, a device picker, and a mute key. Duplicating any of them is a defect. **NoiseGen chooses the sound. Windows controls the sound.**

---

## 2. Who it's for

| Person | Job | What they need |
|---|---|---|
| Deep-work worker | Kill open-office / neighbour chatter | Steady masking, on from login, invisible all day |
| Person who can't sleep | Something non-interesting to hold onto | Dark sound + a timer, operable in the dark |
| Tinnitus sufferer | Take the edge off the ring at night | Level-matched layers, conservative defaults, no medical claims |
| Anyone sharing a PC | Cover the kitchen noise during a call | One click on, one click off |

They all want **a light switch, not a synthesiser**. That is the entire design brief.

---

## 3. The end-user experience, exactly

### 3.1 The menu

Left-click **or** right-click the tray icon — same menu. Windows users instinctively left-click; right-click-only feels broken.

```
Off                          ✓
────────────────
Deep Focus
Light Focus
Rainy Window
Cabin
Sleep
────────────────
Sleep timer            ▸  Off ✓ / 15 min / 30 min / 45 min / 1 h / 90 min
Start with Windows         ✓
────────────────
Quit
```

Design rules and *why*:

1. **`Off` is a menu item in the list, always enabled, always first.** Choosing it is the same gesture as choosing a sound, so "how do I stop it" needs no thought. We recommend **`Off` over `None`**: it reads correctly against a checkmark, and it matches the icon state (no sound).
2. **Radio semantics via native checkmarks.** Exactly one item is checked. Windows draws this for free and it is the only status surface we have, so it must be truthful at all times.
3. **Daily sounds flat, rarities in submenus.** Hovering a submenu costs a millisecond of thought every single day. A native menu tops out around 12–15 items before it scrolls, which is the real ceiling on catalogue growth (§8).
4. **Menu built once at startup, never rebuilt.** Native menus open synchronously; building items on open is a perceptible stall. Selection changes call `set_checked` on two items only.
5. **Tooltip carries the state.** `set_tooltip("NoiseGen — Rainy Window")`, updated on every change. Hover is the fastest way to answer "what's playing" without opening a menu.
6. **No dialog boxes. Ever.** With one exception (§3.5, first run) the app has no windows, so a modal would be the loudest thing about it.

### 3.2 What happens when you click

| Action | Behaviour | Why |
|---|---|---|
| Pick a sound (nothing playing) | **Fade in 1.5 s** | A hard start at full level is a jolt |
| Switch sound | **Crossfade 1.0 s** — both layers alive simultaneously | Stop-then-start reads as a glitch and briefly exposes the room |
| Pick `Off` | **Fade out 1.0 s**, *then* stop the stream | Stopping the stream releases the device so other apps can take exclusive mode |
| Sleep timer expires | Fade out over the **final 30 s**; checkmark returns to `Off` | Never a hard cut at 3 a.m.; the menu must tell the truth afterwards |
| Quit | Fade out 0.6 s, drain ≤ 200 ms, exit | "We exit it stops", without the click |
| Logoff / shutdown | Fade if the OS gives us the chance; otherwise silent process death | Acceptable, and unavoidable |

Fades are not polish here — with no window, **the fade is the only acknowledgement that the click registered.** A tray app that cuts audio feels unresponsive in a way a windowed app never does.

### 3.3 What there is *no* UI for

Volume · mute · output device · per-sound level · mixing layers · seeking · playlists. All of it is Windows' job. If a user needs to change the output device, they click the speaker icon they already know.

Consequence worth stating: **layers still exist inside the engine**, and presets are multi-layer (Rainy Window = rain + faint low rumble; Cabin = rumble + hiss). The mixer survives as an implementation detail and dies as a screen.

### 3.4 State across time

| Event | Result |
|---|---|
| Reboot with autostart on | **Restores the last preset and resumes playing** (faded in) |
| Preset selected, then app restarted manually | Same |
| Selected output device unplugged | Rebuild on the new default device, **fade back in over 1.5 s**, no dialog, no toast |
| No device at all | Stay `Off` internally but keep the preset checked; retry every 5 s; the tooltip becomes `NoiseGen — no output device`. Silent, because a balloon about hardware is not our news to break |
| Laptop sleep/resume | Sound resumes on the same preset (verify on real hardware, §10) |
| Timer expires | Preset stays selected? **No — check returns to `Off`** and the selection is not restored at next login |

The reboot decision is the one genuinely contestable choice here. Rationale: autostart exists precisely so the masking is *already running* when you sit down, and a `✓` next to *Rainy Window* that isn't producing sound would be a lie. It is a Settings-level flag in §7 only if it turns out to surprise people.

### 3.5 First run — and the Windows 11 overflow, decided

Windows 11 hides new tray icons in the overflow flyout by default, and there is no supported API to force-pin one; the user must drag the icon out once. The conventional answer would be a first-run window that explains this.

**Decision: we do not do that.** NoiseGen has no window at any point in its life — not on install, not on first run, not on error. After install the app is simply in the overflow flyout, named, and fully operable from there: clicking it opens the same menu, and picking a preset starts sound within two clicks. Discovering the icon costs one extra click, which is cheaper than teaching anyone that this app exists as a window.

Two consequences we accept with the decision, rather than papering over:

- **The installer stays silent.** No "launching…" dialog, no completion page, no "star us" page. A checkbox on the completion page would be the first and last UI the product ever shows, and it would contradict §1.
- **Anything we would have put in that window must move.** Status goes to the tooltip (§3.1 #5) and the icon dot (§5); the *ms-settings:taskbar* deep link is dropped entirely, since pointing users at OS settings is a support cost we pay per-person forever instead of once.

The one thing that still belongs here: the app **starts playing nothing** on install. Sound begins when the user picks a preset. An app that makes noise before being asked forfeits trust immediately.

### 3.6 Keyboard

One global hotkey: **`Alt+Shift+N` toggles `Off` ↔ last-used preset.** A window-less app is unreachable by keyboard otherwise, and this covers the two real cases (mute for a knock on the door, restart in the morning) with zero configuration. Deliberately *not* a cycle-through-presets hotkey: unlabelled cycling is unlearnable.

---

## 4. Sound catalogue

Grouped by **synthesis recipe**, because that is what keeps the engine small — "Storm" must be a preset of the rain generator, not a new generator.

| Family | Recipe | Members |
|---|---|---|
| Colours | Filtered PRNG, no modulation | white, pink, brown, **grey**, blue, violet |
| Weather | Band-passed noise + slow 1/f AM + transient scatter | rain, rain-on-window, thunder, wind, waterfall |
| Water | Brown × irregular slow envelope | surf, stream |
| Fire | Low-passed bed + Poisson crackles | campfire, fireplace |
| Machine | Harmonic stack (~50–120 Hz + blade-pass) + turbulence + sub-Hz jitter | fan, AC, server room, airplane, train, car |
| Life | Gated narrow bands; FM chirps | crickets, dawn chorus, forest |
| Human | Speech-shaped noise, formants & syllabic rhythm **smeared** | café babble, office murmur |
| Tones | Oscillator ± AM gating, low under a carrier | isochronic, binaural (headphones) |

| Sound | Version |
|---|---|
| **Deep Focus** (brown + a little pink, high-passed so laptop speakers don't just buzz) | **V1** |
| **Light Focus** (pink, gentler top end) | **V1** |
| **Rainy Window** (rain + droplets + faint rumble) | **V1** |
| **Cabin** (airplane: rumble + hiss) | **V1** |
| **Sleep** (deep brown, slower modulation, timer-friendly) | **V1** |
| **White** / **Grey** — exposed as presets, not as a synthesiser | **V1** |
| Storm (rain + thunder), Fireplace, Ocean, Stream, Wind | V2 |
| Night (crickets + distant rain), Morning Birds, Forest | V2 |
| Office Murmur, Café Babble (speech-smeared, §11) | V2 |
| Fan+ (tunable hum), Server Room, Train, Car | V2 |
| Isochronic / binaural; tinnitus band masker | V2 |
| User-defined presets, per-layer tone controls | V2, gated on real demand — **may never ship** |

The V1 list is seven items, of which five are the ones anybody will use. That is a complete product.

---

## 5. Identity & iconography

- **Name:** `noisegen` is a repo name, not a brand (§14).
- **Icon states:** *idle* (outline glyph), *playing* (same glyph + accent dot), *no device* (warning dot). No animation, no blinking — a busy tray icon is noise.
- Windows has no automatic light/dark template icon, so ship a two-tone glyph legible on both the dark and light taskbar; macOS V2 uses a **template image** so the menu bar inverts correctly.
- Microcopy: cards are gone; menu labels are whole words (*Rainy Window*), never *pink noise*.

---

## 6. Architecture

### 6.1 The revision: no Tauri shell, no webview

The v1 design assumed a settings window and therefore a Tauri shell + WebView2. A tray-only, window-less product makes that payload pure cost. So:

| | V1 stack | Why |
|---|---|---|
| Tray | **`tray-icon`** (Tauri team) | Left-click-shows-menu defaults to `true`; `set_tooltip`; `set_icon`. Verified. |
| Menu | **`muda`** (Tauri team, re-exported by `tray-icon::menu`) | Native menus, `MenuItem::set_checked`, `Submenu`, `PredefinedMenuItem` |
| Event loop | **`tao`** (Tauri team) | `TrayIconEvent::set_event_handler` / `MenuEvent::set_event_handler` forwarded via `EventLoopProxy` so the loop wakes on tray events. Documented path for standalone use. |
| Audio | **`cpal`** | Device enumeration, WASAPI/CoreAudio, error callbacks |
| Hotkey | **`global-hotkey`** (also Tauri team: `tauri-apps/global-hotkey`) | `GlobalHotKeyManager::register(HotKey::new(mods, Code::N))`, events on its own receiver. Same origin as the tray code, so dropping Tauri costs nothing here. |
| Autostart | **`auto-launch`** | `AutoLaunchBuilder` → `enable`/`disable`/`is_enabled`; HKCU Run on Windows, LaunchAgent on macOS (V2, §8) for free |
| DSP | `noisegen-core`, pure Rust | No device types, fully testable offline |

**You still get the Tauri ecosystem** (same crates Tauri's own tray support is built from) without shipping a browser. Result: no WebView2 dependency, no JS toolchain, ~3 MB installer, ~10–20 MB RSS instead of ~100 MB, and cold start fast enough that autostart is free.

**Costs, stated honestly.** An earlier draft of this file claimed dropping Tauri meant "autostart, single-instance and the global hotkey become our code (~150 lines)". That was wrong in two ways. Two of those three are Tauri-ecosystem crates we can link directly — `global-hotkey` *is* Tauri's hotkey plugin backend, and `auto-launch` has carried macOS LaunchAgent quirks since 2019 — so the real cost is one more dependency each, not our own `RegisterHotKey` and registry-poking. Acceptance criteria #9 and #10 now rest on code somebody else has debugged in production, which is the whole point of this stack choice.

The one that genuinely stays ours is **single-instance**: a named mutex plus `GetLastError() == ERROR_ALREADY_EXISTS`, ~10 lines against the `windows` crate we already link transitively through cpal. The crates.io options are unmaintained and this is not a wheel worth inheriting a stranger's `unsafe` for.

So the honest remainder of "our code" is: the mutex, the tray-menu wiring, the device-recovery state machine, the presets, and the DSP. **If a rich settings UI is ever wanted we add a window back** — either `wry` directly or Tauri proper. That is a V2 decision with a known, cheap re-entry path, which is why giving it up now is safe.

### 6.2 Process & threads

```
tao event loop (main)          cpal callback thread            controller thread
· tray icon + menu            · pull GraphParams snapshot     · 5 s device poll on error
· MenuEvent → select preset   · per-block gain ramps          · rebuild state machine
· hotkey (WM_HOTKEY)          · generators → filters →        · fades & timer countdown
· fade/timer ticks            · AM → mixer → limiter → out    · persist config (debounced)
                              · no alloc, no locks, no I/O
```

- **Control flows one way** via atomics (f32 bit-cast into `AtomicU32`, `Ordering::Relaxed`) and `ArcSwap<GraphParams>` for anything structural. The callback never blocks.
- **Every gain is a per-block ramp toward its target.** Assigning a gain directly is precisely what clicks and zipper noise are. This rule is what "lovable" is made of.
- Fixed **256-frame blocks**, generated straight at device rate (no resampler). Biquad coefficients recomputed only on rate/tone change, in a double-buffered slot.
- Built generic over `T: SizedSample + FromSample<f32>`; prefer IEEE float on WASAPI.
- Chain: `Σ preset layers → per-layer trim → soft limiter (tanh, −1 dBFS) → fade envelope → device`. The limiter stays even with no volume UI, because a 3-layer preset can still sum above 0 dBFS.

### 6.3 Device lifecycle (source-verified, §15)

- cpal **≥ 0.18 returns streams paused on every backend** — `stream.play()` is mandatory. Miss it and the app is silent forever. This is the single likeliest "why is there no sound" bug in the project.
- Recoverable failures arrive on the error callback as `ErrorKind::DeviceChanged` / `RealtimeDenied`; on Windows these are driven by `IMMNotificationClient` (`OnDefaultDeviceChanged`, `OnDeviceStateChanged`, `OnDeviceAdded`, `OnDeviceRemoved`).
- `CallbackInfo::xrun()` exposes underruns; a sustained xrun storm is also a rebuild trigger.
- Recovery runs on the **controller thread**: `Playing → Lost → Rebuilding → FadingIn → Playing`. Never in the callback.
- Quit path: fade out → `stream.stop(Some(Duration::from_millis(200)))` → drain → exit.

### 6.4 Presets and persistence

Presets are data, not code: `{ name, layers: [{ generator, params, trim }] }` in a `presets.rs` table. Adding a sound in V2 is normally *a new row*, which is the whole point of the recipe-family taxonomy.

Config at `%APPDATA%\noisegen\config.json`, `serde`, atomic write (tmp + rename), `version` field, migrate on load, written debounced ~500 ms after a change. Contents: last preset id, `Off` vs playing, timer minutes, autostart flag, first-run-done flag, hotkey (V2). **No device id** — we follow the OS default, which deletes a whole class of broken-state bugs.

---

## 7. V1 — Windows

**Definition of V1: install it once, then operate it forever with one click.**

| # | Feature | Acceptance criterion |
|---|---|---|
| 1 | Tray menu: `Off` + 7 presets, radio checkmarks | Left-click *and* right-click open it in < 50 ms; exactly one checkmark, always truthful |
| 2 | 7 procedural presets | Deep Focus, Light Focus, Rainy Window, Cabin, Sleep, White, Grey — each built from the §4 recipes |
| 3 | Fades & crossfades | 1.5 s in, 1.0 s out, 1.0 s crossfade; **zero samples of discontinuity** |
| 4 | Loudness matching | Switching presets changes perceived level by **< 1.5 dB**; offline-calibrated trims committed as a table |
| 5 | Soft limiter | Always on, −1 dBFS ceiling; a 3-layer preset cannot clip |
| 6 | Sleep timer | Submenu radio Off/15/30/45/60/90; fade over final 30 s; checkmark returns to `Off` |
| 7 | Tooltip status | Reflects the active preset; `no output device` when applicable |
| 8 | Icon states | idle / playing / no-device; legible on dark and light taskbars |
| 9 | Autostart | Default **on**, launches hidden, restores and resumes last preset, checkable menu item |
| 10 | Global hotkey | `Alt+Shift+N` toggles Off ↔ last preset |
| 11 | Device-loss recovery | Unplug/replug 20× with no user action, no clicks, no stuck state |
| 12 | Single instance + invisible to Alt-Tab | Second launch exits quietly; message-only window |
| 13 | Zero-window guarantee | No window appears on install, first run, or any error path — verified on a bare VM |
| 14 | Persistence | Preset, timer, autostart, first-run restored across reboot |
| 15 | Installer | NSIS, silent-capable, no WebView2 prerequisite, signed if a cert exists |
| 16 | Test suite | Hardware-free spectral / level / click / determinism / CPU tests in CI (§9) |

**Budgets:** CPU < 1 % of one core · RSS < 25 MB · installer < 5 MB · cold start → audible < 700 ms · 0 underruns over a 2 h soak on a 2015 laptop · 0 allocations in the callback after `play()`.

**V1 has no Settings window.** Everything configurable is already a checkable menu item. `Settings…` appears the day a setting needs a *form* (hotkey rebinding, preset import) — and that day we add a window deliberately, not by default.

**Explicitly out of V1:** volume UI, device picker, mixer UI, custom presets, more sounds, babble, tones, schedules, macOS, stats, telemetry, i18n, cloud.

---

## 8. V2 — macOS + breadth

- **macOS:** same engine, cpal → CoreAudio. Tray becomes an `NSStatusItem` menu-bar item with a **template image**; no close-to-tray idiom; autostart via `LaunchAgent`; different hotkey-conflict behaviour; hardened runtime + notarization.
- **Catalogue growth** into the menu honestly: new sounds land as presets; past ~12 the menu groups by category (`Rain ▸`, `Water ▸`, `Machines ▸`). **This is the point where a window might genuinely pay for itself** — and it is a *decision to be made from evidence*, not a foregone conclusion. A flyout anchored to the menu-bar icon that dismisses on click-away is the macOS-native shape of it, if ever.
- **Ducking:** pause or attenuate on microphone capture / an active communications session / named apps running. Designed as a `DuckSource` trait; Windows and macOS implement it very differently.
- **Schedules:** time-of-day switches (focus by day → Sleep at night) — the natural automation layer over a one-preset model, and no UI beyond a submenu until it needs more.
- **Therapy-adjacent:** isochronic/binaural as explicitly experimental, a tinnitus band masker, no medical claims (§11).
- **Maybe, if demanded:** custom presets, per-layer tone controls, a real Settings window, hotkey rebinding, import/export.

---

## 9. Quality system

CI on Windows and macOS, no audio hardware required. **Normative thresholds live in [DSP.md §10](DSP.md)**; this table is the summary.

| Test | Assertion |
|---|---|
| Spectral flatness | white ≥ 0.9 over 100 Hz–8 kHz; pink within ±1.5 dB/oct per octave band; brown within ±2 dB of −6 dB/oct |
| Grey | flat within 2 dB per octave under an equal-loudness weighting curve |
| Boundedness | \|x\| ≤ 1.0 always; brown mean < 1e-3 over 60 s (no DC runaway) |
| **Click detector** | max per-sample delta below threshold across every fade, crossfade, preset switch, timer expiry, device rebuild, and quit |
| Ramp monotonicity | a gain target change never produces a discontinuity |
| Determinism | same seed ⇒ bit-identical buffer (golden file) |
| Preset loudness | integrated loudness within 1.5 LU of reference for **every** preset |
| Menu-state invariant | exactly one checked item, and it equals the engine's active preset, after every action including timer expiry |
| CPU bench | ns/sample with a hard CI ceiling |
| Soak | 30 min render, 0 NaN/inf, stable RMS |

Seeded RNG per layer — deterministic in tests, randomised in production — so spectra are reproducible and golden tests are meaningful.

---

## 10. Risk register

| Risk | Impact | Mitigation |
|---|---|---|
| **Windows 11 hides the new tray icon** | "App is broken" → uninstall | **Accepted condition (§3.5).** Icon is listed by name and fully operable inside the overflow flyout; tooltip identifies the app. Explicitly *not* mitigated with a window, balloon, or nag |
| Missing `stream.play()` on cpal ≥ 0.18 | Silent app | Integration test asserts audible output; review-checklist item |
| App quits when it shouldn't / won't quit when it should | Trust | No window lifecycle to misfire; quit only via `Quit`; single-instance via named mutex |
| Menu rebuild on open | Perceived lag | Build once; `set_checked` on change only |
| Level jump between presets | Unlovable, the #1 quality risk | Offline trims + loudness CI test |
| Naive modulators sound periodic ("it loops!") | Breaks the core bet | All AM from 1/f noise; no audio-rate LFO; sub-Hz jitter on machine sounds |
| Resume-from-sleep leaves stream dead | Silent morning | Real-hardware soak; xrun/`DeviceChanged`-driven rebuild covers most of it; verify on Intel + Realtek and on a USB DAC |
| Loud nightly use | Harm + churn | Conservative internal levels, timers default-on in the Sleep preset (§11) |
| Auto-resume at login surprises someone | Mild annoyance | Contestable default, flagged §3.4; demote to opt-in if it draws complaints |
| Speech layers make users *worse* readers | They blame the app | §11 rule; babble is V2 and smeared by construction |
| Scope creeps back toward a mixer | Never ships | The menu's item count is the roadmap. Any feature that can't be a checkable menu item is presumed rejected |

---

## 11. Safety & claims policy

1. **Internal levels stay conservative** even though we expose no volume control — the limiter is always on, and presets are calibrated to a modest reference loudness (§14).
2. **Intelligible speech is a hazard, not a feature.** The irrelevant-sound-effect literature is consistent: *understandable* conversation measurably degrades reading comprehension and verbal memory relative to steady noise. Any babble/murmur layer must be low-passed, distance-simulated, and formant/syllable-smeared so it never resolves into words. Non-negotiable.
3. **No medical claims.** We *mask*, *cover*, and many people find it *comfortable*. We do not treat tinnitus, cure insomnia, or help ADHD.
4. **Binaural/isochronic** ship labelled experimental and low-claim; frequency-following cognitive effects are weakly supported.
5. **Continuous overnight noise is not obviously free.** Animal-model work (Noreña & Anssaj, *Nature* 2012) links sustained moderate-level exposure to central gain changes associated with tinnitus. Product response: gentle defaults and timers, not warnings. Flag as an open area.

---

## 12. Non-goals

Volume/device controls (Windows owns them) · **any window at all, including a first-run or error window** · a mixer screen · accounts · telemetry by default · cloud sync · downloaded or streamed audio packs · media library · mobile · Linux (unofficial builds only) · per-app virtual audio device · plugins/SDK · any cognitive or medical claim.

---

## 13. Milestones

| | Deliverable | Exit test |
|---|---|---|
| **M0** | Workspace: `noisegen-core` / `noisegen-audio` / `noisegen-app` (`tao` + `tray-icon` + `muda`), CI `cargo test` on Windows + macOS | Tray icon appears with a static menu |
| **M1** | **Deep Focus audible; pick it, pick Off, switch presets — all with fades** | `play()` + crossfade + quit-drain proven on real hardware |
| **M2** | All 7 presets, calibrated trims, loudness test, persistence | Preset switching is inaudible in level (< 1.5 dB) |
| **M3** | Spectral/click/determinism/CPU suite green; grey generator | §9 passes in CI |
| **M4** | Device-loss recovery, sleep timer, tooltip + icon states, autostart, hotkey, single instance | 20 unplug/replug cycles survive untouched; reboot resumes |
| **M5** | Installer, icon art, docs | Clean install on a bare Windows 11 VM → sound within 2 clicks of the overflow flyout, and **no window ever appears** |
| **M6 (V2)** | macOS build + §8 | Notarized DMG, same engine, same tests |

---

## 14. Open questions

1. **Product name and identifier** — `noisegen` is a repo name. Must settle before M4 fixes the config path.
2. **`Off` vs `None`** as the label (recommend `Off`).
3. **Reference loudness target** for the calibration table (propose ≈ −33 LUFS) and whether the Sleep preset sits 3 dB below the focus presets.
4. **Autostart + auto-resume default** — on (my recommendation) or opt-in?
5. **Does V1 need the global hotkey at all**, or is it V2 polish? It is cheap, but it is also the only feature with no on-screen affordance.
6. **Seven presets, or five?** White and Grey are nearly free and serve the people who want a raw colour; they also lengthen the menu.
7. **Signing certificate** available? Blocks silent enterprise install.
8. **NoiseGen's own licence** — open source (MIT / Apache-2.0, matching most of the tree) or proprietary? Independent of the third-party obligations in NOTICE.md, which apply either way because `cpal` and `tao` are Apache-2.0-only.

**Settled:** the Windows 11 tray-overflow condition is accepted as-is — no first-run window, no deep link to taskbar settings (§3.5).

---

## 15. Sources

**Verified this session**
- `tray-icon` — `with_menu_on_left_click` / `set_show_menu_on_left_click` (**default `true`**, Windows + macOS, no-op on Linux), `set_tooltip`, `TrayIconBuilder::with_menu`, `menu::{Menu, MenuItem, PredefinedMenuItem}`, `MenuEvent::set_event_handler` + `EventLoopProxy` forwarding for **standalone winit/tao use**: https://github.com/tauri-apps/tray-icon (README, `_autodocs/api-reference/{TrayIcon,TrayIconBuilder,menu}.md`)
- Tauri v2 tray & `RunEvent::ExitRequested` / `prevent_exit()` (relevant only if a window returns): https://github.com/tauri-apps/tauri-docs/blob/v2/src/content/docs/learn/system-tray.mdx · `.../develop/Plugins/index.mdx`
- cpal stream API, `CallbackInfo::xrun()`, `ErrorKind::DeviceChanged`/`RealtimeDenied`, `Stream::stop(Some(Duration))`: https://github.com/rustaudio/cpal — `examples/beep.rs`, `src/traits.rs`
- cpal **0.18 breaking change** — streams returned paused on every backend, `play()` required: https://github.com/rustaudio/cpal/blob/master/UPGRADING.md
- WASAPI `IMMNotificationClient` signalling the stream on default-device / device-state / add / remove: https://github.com/rustaudio/cpal/blob/master/src/host/wasapi/stream.rs

**Secondary — re-read at source before V2**
- Irrelevant sound effect of speech: Beaman & Jones; Perham & Currie.
- Mehta, Zhu & Cheema (2012), *J. Consumer Psychology* — ambient noise and creative cognition.
- ISO 226 equal-loudness contours (basis for grey noise and loudness matching).
- Noreña & Anssaj (2012), *Nature* — central gain changes after moderate continuous noise exposure.
- Paul Kellet (1999) pink-noise filter recipe; Voss–McCartney algorithm.

---

## 16. Docs map & completeness

| Document | State | Covers |
|---|---|---|
| [VISION.md](VISION.md) | **complete** | This file: principles, experience, catalogue, architecture, V1/V2, quality, risks, milestones |
| [README.md](../README.md) | **complete** | What it is, what it is not, design constraints that must not be "fixed", intended crate layout, planned build commands, runtime paths |
| [DSP.md](DSP.md) | **complete for V1** | Conventions, filter primitives, colour generators with constants, the anti-loop modulation doctrine, rain & hum parameters, master chain and limiter, equal-power fades, the BS.1770-4 calibration procedure that *produces* the trim table, normative test thresholds |
| [NOTICE.md](../NOTICE.md) | **complete** | Dependency licences as recorded on 2026-11-13, why Apache-2.0 obligations bite regardless, and the `cargo-about` / `cargo-deny` procedure that supersedes the hand-written list |
| `docs/CONFIG.md` | **not planned** | The `config.json` schema and migration rules are small enough to live as a doc comment on the config struct. Adding a file for six fields is paperwork |
| `LICENSE` | **open decision** | §14 item 8. Needed before a public release, not before M0 |

**Assessment: the documentation set is complete for implementation.** A developer can start M0 and reach M3 without inventing a constant or guessing a tolerance: VISION supplies the experience, the V1 acceptance criteria and the boundaries; DSP supplies every formula, default, and numeric assertion; README prevents the four most likely well-meaning regressions.

What is deliberately *absent*, and should stay absent unless reality forces it: an ADR log (decisions and their reasons are inline in VISION, where they are read), a separate UX spec (§3 *is* the spec), an API doc (there is no API — control is one-way through atomics), and a test plan (§9 plus DSP §10). A four-file set is proportionate to a single-binary tray app; more files would be a signal that the design is being deferred rather than described.
