---
name: NoiseGen
description: A tray icon with three sounds — the app draws almost nothing; Windows draws the rest.
colors:
  signal-blue: "#78B4F0"
rounded:
  disc: "9999px"
components:
  tray-icon:
    backgroundColor: "{colors.signal-blue}"
    size: "32px"
    rounded: "{rounded.disc}"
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
- One color, one shape, one icon size. The restraint is the design.

## Colors

The app owns exactly one color. Everything else on screen — taskbar, menu surface, text, highlight
blue — is Windows' palette, resolved by the OS in the user's theme, and is not ours to name.

**Signal Sky** (`#78B4F0` · oklch(75.3% 0.107 249.4)): the tray disc. A mid-light sky blue chosen
to read as *calm and daytime* rather than as a system alert. It is procedural (a flat filled circle
drawn at 32×32 in `src/main.rs`), never an asset.

**Direction — state tints (decided, not yet implemented).** The disc should carry the selected
sound by hue: a pale cool tint for White, a rose tint for Pink, an earth tint for Brown, a neutral
grey for Off. Exact values are **[to be resolved at implementation]** and are constrained rather
than free — see the Contrast-Before-Hue Rule. They must not be sampled from the colour names:
measured against Windows 11 taskbar chrome, literal values lose badly (a `#D8DCE0` "white" disc
reaches 1.24:1 on the light bar; an `#8A6A4F` brown reaches 3.34:1 on the dark bar).

### Rules

**Contrast-Before-Hue Rule.** A state tint must clear 4.5:1 against *both* the light and the dark
Windows 11 taskbar before its hue is allowed to stand in for a sound name. Legibility in the
overflow flyout is the acceptance test; sounding like "brown" is secondary.

**Windows Owns the Chrome Rule.** NoiseGen never restyles a native surface. Menu, tooltip, selection
highlight, scrollbars and typeface come from the OS in the user's theme; duplicating or overriding
them is a defect, per the product's own corollary — *NoiseGen picks the sound; Windows controls the
sound.*

## Typography

**The app ships no type.** Every glyph in the product — the four menu labels (`Off`, `White`, `Pink`,
`Brown`, `Quit`) and the status tooltip — is rendered by the OS in its own UI font at its own size,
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
menu's single checkmark.

## Elevation & Depth

**None, by construction.** The app emits no shadow, no blur, no layering and no ambient glow. The
tray disc is flat and unlit; depth on screen is the OS's drop shadow under its own menu, which we
don't touch.

### Rules

**Flat-By-Default Rule.** Nothing NoiseGen draws may carry elevation. The disc is one flat fill at
all states; state changes are conveyed by hue and by sound, never by lift or glow.

## Shapes

One silhouette: the perfect circle. It is generated mathematically — every pixel inside a radius of
`S/2 − 1` from centre gets the fill — so it is resolution-independent and carries no bitmap asset.
Everything else on screen is Windows' corner language (its menu radius, its flyout radius) and is
untouched.

## Components

**Tray Icon** (flat disc, fully rounded)
A 32×32 filled circle in `{colors.signal-blue}`, procedural rather than an asset. It is the product's
entire visual presence: named and fully operable from inside the Windows 11 overflow flyout, and
never shown in Alt-Tab.
**State:** direction is to tint by selected sound, with a neutral grey for Off (see Colors). Today
the disc is fixed regardless of state.
**Constraint:** must stay legible at flyout scale — a flat high-contrast fill was chosen over a
detailed glyph for exactly this reason.

**Tray Menu** (native, `muda`/`tray-icon`)
The app's only interactive surface, built once at startup and never rebuilt. `Off` first and always
enabled, a separator, the three sounds, a separator, `Quit`. Left click and right click open the same
menu.
**State:** exactly one radio checkmark, and it is always the truth — selection calls `set_checked` on
two items rather than rebuilding the menu.
**Constraint:** no item may open a window or a submenu. The menu's item count is the roadmap.

**Status Tooltip** (native)
Carries the state in prose: `NoiseGen — Pink`, or `NoiseGen — Off`, or `NoiseGen — no output device`
when the device is gone. It is the only status surface that can say anything beyond "which is
checked".

## Do's and Don'ts

**Do** keep the disc flat, single-colour and high-contrast — it is drawn at 32px and read at a
glance inside a flyout.

**Do** treat Windows' chrome as the design system's foundation and stay silent about it.

**Do** let fades do the expressing: 1.5 s in, 1.0 s out, 1.0 s crossfade, 0.6 s to quit. They are
the product's motion.

**Don't** invent a button, card, input, nav bar or colour ramp for this system — none exists, and
documenting one invites building it.

**Don't** name a hue after its sound until it clears 4.5:1 on both Windows taskbar themes
(Contrast-Before-Hue Rule).

**Don't** add a second visual status indicator without amending the spec, which currently names the
checkmark as the only status surface.

**Don't** open a window to explain anything. The absence is the point.
