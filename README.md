# NoiseGen

White, pink and brown noise for the Windows system tray. For the times you’d
turn on a desk fan just for the sound. Keep the noise steady, or use your
microphone to adjust it to the room in [Adaptive mode](#adaptive-mode-and-your-microphone).

![Three discs on charcoal, from left to right: fine white powder, softly rippled pink sand and broad ridges of brown sand.](docs/noise-colours.jpg)

## Download for Windows

- [Download the installer](https://github.com/MajorKoos/noisegen/releases/latest/download/NoiseGen-Setup.exe) for a Start menu shortcut and an uninstaller.
- [Download the portable app](https://github.com/MajorKoos/noisegen/releases/latest/download/noisegen.exe) to run NoiseGen directly from the executable.

Both [v0.1.0 downloads](https://github.com/MajorKoos/noisegen/releases/tag/v0.1.0) are unsigned.

## Choose a sound

Launch NoiseGen and look for the small grey disc near the clock. On Windows 11
it may be under **Show hidden icons**. Left- or right-click the disc to open the
menu. The first launch is silent until you pick a colour.

NoiseGen generates all three sounds live on your PC. There’s no recording to
loop, and it works offline without an account.

| Sound | What you’ll hear |
| --- | --- |
| **White** | A bright, even hiss, like radio static. |
| **Pink** | A softer hiss with less treble, like steady rainfall. |
| **Brown** | A low rumble with most of the hiss smoothed away. |

Switch colours to hear them crossfade at a matched loudness. Use the Windows
volume mixer to set the level. Choose **Off** to fade to silence and leave the
tray icon handy, or **Quit** to close NoiseGen.

NoiseGen remembers your selection. Quit while Pink is playing and the next
launch fades in Pink. Choose Off first and the next launch stays quiet.
Enable **Start with Windows** to launch NoiseGen when you sign in.

## Adaptive mode and your microphone

Choose a colour, then check **Adaptive** in the tray menu. NoiseGen uses your
microphone as a sound-level meter. It measures the room across eight frequency
bands, from bass to treble, to establish a baseline. It keeps measuring while
Adaptive is active so it can adjust the sound as the room changes.

Say you’re playing Pink and a truck rumbles past. As the low frequencies in
the room get louder, NoiseGen brings up the bass in the pink noise to help
mask the rumble. When the truck passes, the extra bass gradually fades away.

**When is the mic on?** Adaptive starts unchecked each time you launch NoiseGen.
The mic opens only when Adaptive is checked and a colour is selected. Uncheck
Adaptive to keep the sound playing with the mic off. Choosing **Off** also
closes the mic. If Adaptive is still checked, picking a colour opens it again.
The menu item only appears if Windows has a default input device at launch.

**What happens to the audio?** NoiseGen calculates the levels on your PC and
discards the microphone samples as it goes. It never saves or transmits mic
audio. What you hear through your speakers is the noise NoiseGen generates.

<details>
<summary>What the tray icon tells you</summary>

The disc changes colour with your selection. Hover over it to read the same
state in words, such as `NoiseGen — Pink` or `NoiseGen — Off`.

If the output device disappears during playback, the tooltip reads
`NoiseGen — no output device`. Once an output is available, choose **Off**
and then a colour to reopen it. If the microphone drops out, Adaptive
unchecks and the selected colour keeps playing at its usual level.

</details>

## Build from source

From the repository root on Windows, use the Rust toolchain and Cargo to build
the portable executable at `target\release\noisegen.exe`.

```powershell
cargo build --release
```

The build uses the Windows SDK’s `rc.exe` to embed the app icon. Set `RC_EXE`
to its full path if discovery fails. The executable can build without the
embedded icon.

<details>
<summary>Build the installer with Inno Setup 6</summary>

After the release build, compile [installer.iss](installer.iss). If Inno Setup
is installed for your user, run this in PowerShell. For another installation,
use its path to `ISCC.exe`.

```powershell
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer.iss
```

The result is `target\NoiseGen-Setup.exe`. Setup installs for the current user
under `%LOCALAPPDATA%\Programs\NoiseGen`. Uninstalling clears the saved colour
and removes the startup entry if it points to the installed copy.

</details>

<details>
<summary>Run formatting, lint and tests</summary>

```powershell
powershell -NoProfile -File check.ps1
```

[check.ps1](check.ps1) runs rustfmt, Clippy with warnings treated as errors,
and the test suite, including the generated icon’s byte layout. To rederive
the DSP level trims, include the two normally ignored tests with
`cargo test -- --include-ignored --nocapture`.

</details>

<details>
<summary>Tune fades, buffering and Adaptive with environment variables</summary>

NoiseGen reads these settings at launch. An invalid or out-of-range value
uses the compiled default. The accepted ranges are in [settings.rs](src/settings.rs).

| Variable | Default | Controls |
| --- | ---: | --- |
| `NOISEGEN_FADE_IN_MS` | 1500 | Fade from silence, in milliseconds |
| `NOISEGEN_FADE_OUT_MS` | 1000 | Fade to silence when choosing Off, in milliseconds |
| `NOISEGEN_CROSSFADE_MS` | 1000 | Crossfade between colours, in milliseconds |
| `NOISEGEN_QUIT_MS` | 600 | Fade before exit, in milliseconds |
| `NOISEGEN_RING_FRAMES` | 4096 | Output buffer in frames. Use 0 for the device default. |
| `NOISEGEN_CALIBRATION_SECS` | 1.2 | Seconds to measure the room’s baseline |
| `NOISEGEN_ATTACK_SECS` | 0.84 | Response time constant as the room gets louder, in seconds |
| `NOISEGEN_RELEASE_SECS` | 16.4 | Return time constant as the room quiets down, in seconds |
| `NOISEGEN_GATE_DB` | 14.0 | Decibels above baseline before a frequency band responds |
| `NOISEGEN_MAX_BOOST_DB` | 6.0 | Maximum boost per frequency band, in decibels |

</details>

## Further reading

- [How the three sounds are generated and level-matched](docs/DSP.md)
- [How Adaptive uses the microphone](docs/ADAPTIVE.md)
- [Architecture and scope](docs/VISION.md)
- [Product intent](PRODUCT.md) and [tray icon design](DESIGN.md)

[MIT licence](LICENSE) © 2026 MajorKoos.
