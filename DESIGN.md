---
name: NoiseGen
description: A tray icon with three sounds — the app draws almost nothing; Windows draws the rest.
colors:
  signal-blue: "#78B4F0"
  appliance-charcoal: "#1F2023"
  disc-off: "#8C8C8C"
  disc-white: "#EBEBEB"
  disc-pink: "#D18BA8"
  disc-brown: "#8A6A4F"
rounded:
  disc: "9999px"
  app-icon: "squircle, r = 22.3% of plate width"
components:
  tray-icon:
    # Tinted per state in src/main.rs `icon()`; this is the Off (neutral grey) value.
    backgroundColor: "{colors.disc-off}"
    size: "32px"
    rounded: "{rounded.disc}"
  app-icon:
    backgroundColor: "{colors.appliance-charcoal}"
    foregroundColor: "{colors.signal-blue}"
    size: "16–256px (one .ico)"
    rounded: "{rounded.app-icon}"
---

# Design System: NoiseGen

## Overview

**Creative North Star: Background Appliance.**

NoiseGen is designed the way a fridge or a humidifier is: it runs continuously, it never asks for
attention, and the only way you notice it is that the room is different. It has no face, no lights,
no startup screen. Its visual character is *absence, executed completely* — one small disc in the
notification area and a native context menu, and then it gets out of the way. Density here is
measured in things deliberately not drawn.

**Key Characteristics:**
- The interface is a fade you hear, not a transition you see.
- Everything with a pixel budget belongs to Windows: menu, tooltip, typeface, radius, density.
- One shape, one plate. The restraint is the design — and where the product must show itself outside
  the notification area (the app icon, in Start, on the taskbar, in Explorer), it shows the *same*
  shape on a neutral plate. A plate is chrome, not a second hue. The tray disc itself is tinted per
  state (Colors); Signal Sky lives on the app icon.

## Colors

The app owns a small, fixed palette. Everything else on screen — taskbar, menu surface, text, highlight
blue — is Windows' palette, resolved by the OS in the user's theme, and is not ours to name.

**Signal Sky** (`#78B4F0` · oklch(75.3% 0.107 249.4)): the app-icon disc only. A mid-light sky blue chosen
to read as *calm and daytime* rather than as a system alert. It is procedural (the disc inside the
squircle plate, drawn by `build.rs`), never an asset.

**State tints** — the tray disc, set in `icon()` (`src/main.rs`) and re-applied by `refresh_tray()` on every
change: neutral grey `#8C8C8C` (Off), near-white `#EBEBEB` (White), rose `#D18BA8` (Pink), earth `#8A6A4F` (Brown).
A flat filled circle drawn at 32×32 in `src/main.rs`, never an asset.

**Appliance Charcoal** (`#1F2023`): the app-icon plate only, never the tray disc. It is a neutral,
not a hue — chosen so it reads as *chrome* the way a monitor bezel does, so it never competes with
Signal Sky for "the one color." Its job is separation: a bare disc can't clear contrast against both
a white Start menu and a dark taskbar at once, so the plate gives the mark a definite edge on light
surfaces (16:1 on white) and then self-suppresses on dark ones (≈1:1, where the bright disc carries
it instead at 6.5–9.6:1). Also drawn as math in `build.rs`, never committed as a bitmap — see Shapes.


**State tints (implemented).** The disc carries the selected sound by hue: a pale cool tint for White, a
rose tint for Pink, an earth tint for Brown, a neutral grey for Off. They are constrained rather
than free — see the Contrast-Before-Hue Rule. They are not sampled from the colour names:
measured against Windows 11 taskbar chrome, literal values lose badly (a `#D8DCE0` "white" disc
reaches 1.24:1 on the light bar; an `#8A6A4F` brown reaches 3.34:1 on the dark bar).

### Rules

**Contrast-Before-Hue Rule.** A state tint must clear 4.5:1 against *both* the light and the dark
Windows 11 taskbar before its hue is allowed to stand in for a sound name. Legibility in the
overflow flyout is the acceptance test; sounding like "brown" is secondary.

*Measured reality (2026-11-14): no single flat fill can satisfy this.* The equal-ratio optimum
lands near luminance 0.21 — about 4.0:1 against pure white and pure black, and only ~3.4:1 against
the real taskbar chrome — and the shipped tints already sit under the rule (the `#EBEBEB` White
disc reads 1.03:1 on a light taskbar). The app icon escapes it by putting the disc on the charcoal
plate, which the tray has no room for. How the tray tints answer the rule is an **open decision**
(per-theme values, a relaxed bar, or something else) — do not claim any one palette satisfies the
rule as written.


**Windows Owns the Chrome Rule.** NoiseGen never restyles a native surface. Menu, tooltip, selection
highlight, scrollbars and typeface come from the OS in the user's theme; duplicating or overriding
them is a defect, per the product's own corollary — *NoiseGen picks the sound; Windows controls the
sound.*

## Typography

**The app ships no type.** Every glyph in the product — the seven menu labels (`Off`, `White`, `Pink`,
`Brown`, `Quit`, `Adaptive` (present only while an input device exists), and `Start with Windows`) and the status tooltip — is rendered by the OS in its own UI font at its own size,
weight and metrics. There is no font stack, no scale, no hierarchy to maintain.

The only typographic decisions NoiseGen makes are wording decisions: sentence-style labels, an
em-dash in the tooltip (`NoiseGen — Pink`), and no punctuation elsewhere.

### Rules

**No-Type Rule.** Never bundle a font and never set a size or weight. If a screen needs typography
that Windows doesn't already provide, that screen shouldn't exist.

## Layout

There is no layout. There is no window, at any point, for any reason — not on install, not on first
run, not on error. The spatial model is entirely Windows': a slot in the notification area, a flyout
for the menu, and a tooltip anchored to the icon. Position, size, stacking and motion of all three
are the OS's decision.

### Rules

**Zero-Surface Rule.** No window, panel, dialog, balloon or toast may be opened — including on
first run and including on error. State is communicated only through the icon, its tooltip and the
menu's checkmarks.

## Elevation & Depth

**None, by construction.** The app emits no shadow, no blur, no layering and no ambient glow. The
tray disc is flat and unlit; depth on screen is the OS's drop shadow under its own menu, which we
don't touch.

### Rules

**Flat-By-Default Rule.** Nothing NoiseGen draws may carry elevation. The disc is one flat fill at
all states; state changes are conveyed by hue and by sound, never by lift or glow. The app icon's
plate does not break this: it is a second flat fill underneath the disc, with no offset, no blur and
no shadow — a plate is a flat fill, and elevation is still zero everywhere.


## Shapes

Two silhouettes, one lineage. The disc: the perfect circle, generated mathematically — every pixel
inside a radius of `S/2 − 1` from centre gets the fill — drawn at runtime in `src/main.rs`. The app
icon: the same disc centred inside a squircle plate, drawn by the same kind of math at *build* time
in `build.rs`, which emits the `.ico` (16–256px) and compiles it into the binary as a resource — so
like the tray disc, the mark carries no committed bitmap; the pixels exist only in the built binary.
The plate is the disc's frame, never a rival mark. Everything else on screen is Windows' corner
language (its menu radius, its flyout radius) and is untouched.


## Components

**Tray Icon** (flat disc, fully rounded)
A 32×32 filled circle, procedural rather than an asset. It is the product's
entire visual presence: named and fully operable from inside the Windows 11 overflow flyout, and
never shown in Alt-Tab.
**State:** tinted per state — grey `#8C8C8C` when Off, `#EBEBEB` for White, `#D18BA8` for Pink,
`#8A6A4F` for Brown (see Colors). `refresh_tray()` re-sets the icon on every change, so the disc
always matches the checkmark.
**Constraint:** must stay legible at flyout scale — a flat high-contrast fill was chosen over a
detailed glyph for exactly this reason.

**App Icon** (the disc on a plate)
The mark Windows shows wherever the product is named rather than running: the Start menu, the
taskbar while running, Explorer, the uninstaller entry, the setup program itself. A squircle plate
of Appliance Charcoal with the Signal Sky disc centred — disc diameter = 50 % of the tile, plate at
82 %, corner radius 22.3 % of plate width. Drawn by `build.rs` into a 5-size `.ico` embedded as a PE
resource; the installer takes the same `.ico` from `target\` (gitignored). It is the only place the
disc appears on a plate, and the only place it is not drawn live.
**Constraint:** never shown inside the app — there is no app to show it in. It must survive a
16×16 tile on a background of unknown color, which is the plate's whole reason to exist.

**Tray Menu** (native, `muda`/`tray-icon`)
The app's only interactive surface, built once at startup and never rebuilt. `Off` first and always
enabled, a separator, the three sounds, `Adaptive` (present only while an input device exists), a separator, `Start with Windows`, `Quit`. Left click and right click open the same
menu.
**State:** exactly one checkmark among `Off` and the three sounds, and it is always the truth — `Adaptive` and `Start with Windows` keep independent checkmarks — selection calls `set_checked` on
two items rather than rebuilding the menu.
**Constraint:** no item may open a window or a submenu. The menu's item count is the roadmap.

**Status Tooltip** (native)
Carries the state in prose: `NoiseGen — Pink`, or `NoiseGen — Off`, or `NoiseGen — no output device`.
It is the only status surface that can say anything beyond "which is
checked". `no output device` is set by `on_device_lost()` after a mid-session device-loss event —
it is not the startup state, which reads `NoiseGen — Off`.

## Do's and Don'ts

**Do** keep the disc flat and high-contrast — it is drawn at 32px and read at a
glance inside a flyout.

**Do** treat Windows' chrome as the design system's foundation and stay silent about it.

**Do** keep the app icon the same mark as the tray disc — the disc, on a plate — and keep the plate
neutral. The moment the plate takes on a hue of its own, the product has two colours.

**Do** let fades do the expressing: 1.5 s in, 1.0 s out, 1.0 s crossfade, 0.6 s to quit. They are
the product's motion.

**Don't** invent a button, card, input, nav bar or colour ramp for this system — none exists, and
documenting one invites building it.

**Don't** name a hue after its sound until it clears 4.5:1 on both Windows taskbar themes
(Contrast-Before-Hue Rule).

**Don't** add a second visual status indicator without amending the spec, which currently names the
checkmark as the only status surface.

**Don't** open a window to explain anything. The absence is the point.
