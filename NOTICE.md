# Third-Party Notices

NoiseGen links statically against Rust crates. This file records the licences we knew about at design time and the procedure that keeps the list honest. **It is not the shipping notice** — the shipping notice must be generated from the lockfile (see bottom).

## The crates the design rests on

Field values below are the `license` field reported by `cargo info` on 2026-11-14 (for the original four: from each repository's `Cargo.toml`, 2026-11-13):

| Crate | Role in NoiseGen | `license` field |
|---|---|---|
| [`cpal`](https://github.com/rustaudio/cpal) | audio streams, device enumeration, WASAPI/CoreAudio | `Apache-2.0` |
| [`tray-icon`](https://github.com/tauri-apps/tray-icon) | tray / notification-area icon, tooltip, click events | `MIT OR Apache-2.0` |
| [`muda`](https://github.com/tauri-apps/muda) | native menus, checkable items, submenus (re-exported as `tray_icon::menu`) | `Apache-2.0 OR MIT` |
| [`tao`](https://github.com/tauri-apps/tao) | event loop that the tray and menu events are forwarded into | `Apache-2.0` |
| [`biquad`](https://docs.rs/biquad) | every RBJ filter: coefficients + DF2T state (DSP §3.1) | `MIT OR Apache-2.0` |
| [`rand_chacha`](https://docs.rs/rand_chacha) | the pinned deterministic PRNG (DSP §2) | `MIT OR Apache-2.0` |
| [`rand_distr`](https://docs.rs/rand_distr) | Normal / LogNormal / Exp1 for droplet + crackle timing (DSP §2, §5) | `MIT OR Apache-2.0` |
| [`global-hotkey`](https://github.com/tauri-apps/global-hotkey) | the `Alt+Shift+N` hotkey (VISION §3.6, §7 #10) | `Apache-2.0 OR MIT` |
| [`auto-launch`](https://docs.rs/auto-launch) | autostart via HKCU Run / LaunchAgent (VISION §7 #9) | `MIT` |
| [`ebur128`](https://docs.rs/ebur128) | BS.1770 loudness in the `calibrate` tool (DSP §9.1) — offline only, not in the shipped binary | `MIT` |
| [`rustfft`](https://docs.rs/rustfft) | Welch PSD in the §10 tests — dev-dependency, not in the shipped binary | `MIT OR Apache-2.0` |

Practical reading: dual-licensed crates may be used under Apache-2.0; `cpal` and `tao` are **Apache-2.0 only**, which means the Apache-2.0 §4 obligations (retain the licence and NOTICE, state changes) apply to the shipped binary regardless of which licence NoiseGen itself picks. That is the reason this file exists rather than a one-line credit.

Note also that `tray-icon`, `muda` and `tao` are crates from the Tauri project — NoiseGen uses them **directly and standalone**, without the Tauri shell and without a webview (VISION §6.1). Their platform documentation describes this as a supported integration path via `EventLoopProxy`.

## Transitive dependencies (expected, not exhaustive)

`cpal` pulls in platform bindings — `windows`/`windows-core` on Windows, `coreaudio-sys` / `coreaudio-rs` and `libc` on macOS, plus `alsa`-family crates on Linux; `circular-buffer`, `dasp_sample`, `log`, `thiserror`. `rand`/`rand_chacha` (MIT OR Apache-2.0) and `serde` (MIT OR Apache-2.0) are planned for the DSP and config layers. Each is MIT/Apache dual-licensed except where noted, but **do not trust this paragraph** — generate the real list.

## Procedure (do this at M0, and before every release)

```sh
cargo install cargo-about
cargo about generate about.hbs > NOTICE.html   # full text of every licence in the tree
cargo about license                              # quick per-crate SPDX list
```

Add `cargo-deny` to CI so an incompatible licence (GPL/AGPL family, or a licence incompatible with whatever NoiseGen chooses) fails the build instead of being discovered by a lawyer:

```toml
# deny.toml
[licenses]
allow = ["MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-3-Clause", "ISC", "Zlib", "Unicode-3.0"]
```

Ship the generated `NOTICE.html` (or a `LICENSES.md` beside `LICENSE`) inside the installer directory and in the repository.

## Attribution notes to preserve verbatim in the shipped notice

- Any **Apache-2.0** component: include the full licence text and preserve its `NOTICE` file if it ships one.
- Where NoiseGen modifies a dependency's source, state that the file has been modified.
- NoiseGen's own licence has **not been chosen yet** (VISION §14); this file must be revisited the moment it is, because the app licence and these obligations interact.

## Data & sound assets

There are none. Every sound is generated at runtime from the formulas in [docs/DSP.md](docs/DSP.md), so NoiseGen ships no audio, sample-pack, or font licensing obligations, and no third-party recording rights are involved. The published algorithms referenced there (Kellet's pink-noise filter, the RBJ cookbook, BS.1770-4, IEC 61672-1) are mathematical methods, not assets, and are cited in DSP §12.

## Source of these figures

- https://github.com/rustaudio/cpal · https://github.com/tauri-apps/tray-icon · https://github.com/tauri-apps/muda · https://github.com/tauri-apps/tao — `Cargo.toml` `license` field
- https://api.github.com/repos/<repo> — GitHub's detected licence, reported as `Apache-2.0` for all four (dual-licensed crates are reported as their primary)
- Re-verify with the commands above before any release; crate licences change.
