//! Placeholder tray glyph.
//!
//! M5 owns the real icon art (VISION §13). This exists only so M0 has something
//! visible: a two-tone ring, which is what §5 asks for as the *idle* state and
//! why it needs two tones — Windows has no automatic light/dark template icon,
//! so the glyph must read on both the dark and the light taskbar.

/// Windows tray icons are 32×32 at 100 % scale.
const SIZE: u32 = 32;

/// A ring with a darker outline: light grey body, near-black rim. Legible on
/// both taskbar themes without any platform help.
pub fn idle_icon() -> tray_icon::Icon {
    // tray-icon requires RGBA data sized exactly width*height*4; a mismatch is a
    // runtime error, not a type error.
    tray_icon::Icon::from_rgba(idle_rgba(), SIZE, SIZE)
        .expect("icon buffer is exactly SIZE*SIZE*4 bytes")
}

/// The pixels, before they are handed to `Icon`, whose buffer `tray-icon` keeps
/// private on Windows — so the checks that the glyph is two-tone and actually
/// opaque have to be made here, where they are still visible.
fn idle_rgba() -> Vec<u8> {
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let c = (SIZE / 2) as f32 - 0.5;
    let outer = c - 2.0;
    let inner = c - 6.0;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let d = (dx * dx + dy * dy).sqrt();

            let pixel = if d > outer || d < inner {
                [0, 0, 0, 0]
            } else if d > outer - 1.5 || d < inner + 1.5 {
                [17, 17, 17, 255] // outlines both edges of the band
            } else {
                [204, 204, 204, 255] // body
            };

            let i = ((y * SIZE + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&pixel);
        }
    }

    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `BadIcon` here is a size mismatch, which is the one way this glyph can
    /// fail at runtime rather than at compile time.
    #[test]
    fn buffer_is_the_size_the_platform_expects() {
        assert_eq!(idle_rgba().len(), (SIZE * SIZE * 4) as usize);
        assert!(tray_icon::Icon::from_rgba(idle_rgba(), SIZE, SIZE).is_ok());
    }

    /// Two distinct tones is what makes the glyph legible on both taskbar
    /// themes; a single-colour icon is the failure §5 warns about.
    #[test]
    fn glyph_is_two_tone() {
        let rgba = idle_rgba();
        let light = rgba.chunks(4).any(|p| p[0] > 180 && p[3] > 0);
        let dark = rgba.chunks(4).any(|p| p[0] < 60 && p[3] > 0);
        assert!(
            light && dark,
            "glyph needs both a light body and a dark rim"
        );
    }

    /// A fully transparent icon reads as "the app is broken" — the exact failure
    /// mode VISION §10 lists for the tray icon.
    #[test]
    fn glyph_is_visible() {
        let opaque = idle_rgba().chunks(4).filter(|p| p[3] > 0).count();
        assert!(opaque > 100, "only {opaque} opaque pixels");
    }
}
