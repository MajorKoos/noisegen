//! Draws the NoiseGen app icon as a multi-size `.ico` and embeds it as a Windows resource.
//!
//! The mark is generated here, at build time, not stored: a charcoal squircle plate with
//! the Signal-Sky disc centred (DESIGN.md, "Background Appliance"). Nothing bitmap is
//! committed, so the product keeps "one shape, drawn by math, no bitmap asset" — the
//! pixels exist only in the built binary. `src/main.rs` still draws the tray disc itself;
//! this file only feeds the PE resource that Windows shows in Start, taskbar and Explorer.

use std::path::{Path, PathBuf};
use std::process::Command;

const PLATE: [u8; 3] = [0x1F, 0x20, 0x23]; // charcoal — neutral chrome, not a second brand hue
const DISC: [u8; 3] = [0x78, 0xB4, 0xF0]; // Signal Sky (DESIGN.md)

/// (plate width as a fraction of the tile, corner radius / plate half-width, disc radius / tile).
/// Corner at ~0.45 of plate half reads as a squircle, not a circle or a box.
const PAD: f32 = 0.82;
const CORNER: f32 = 0.223;
const DISC_RATIO: f32 = 0.50;

const SIZES: [u32; 5] = [16, 24, 32, 48, 256];
const SAMPLES: u32 = 8; // per-axis supersampling for the shape edges

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");

    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    let ico = Path::new(&out).join("noisegen.ico");
    std::fs::write(&ico, build_ico()).expect("write .ico");

    // The installer needs an .ico file (Inno Setup takes no .exe). Drop it beside the exe it
    // packages — `target/`, which is gitignored, so the mark stays generated and uncommitted.
    // OUT_DIR is <target>/<profile>/build/<pkg>-<hash>/out.
    if let Some(target) = Path::new(&out).ancestors().nth(4) {
        let _ = std::fs::write(target.join("noisegen.ico"), build_ico());
    }

    if !cfg!(target_os = "windows") {
        return; // icon is a Windows-only resource
    }
    let rc = Path::new(&out).join("noisegen.rc");
    std::fs::write(&rc, "1 ICON \"noisegen.ico\"\n").expect("write .rc");

    match find_rc() {
        Some(rc_exe) => match compile_res(&rc_exe, &out) {
            Ok(res) => println!("cargo:rustc-link-arg-bins={}", res.display()),
            Err(e) => println!(
                "cargo:warning=resource compile failed: {e}; building without the app icon"
            ),
        },
        None => println!(
            "cargo:warning=rc.exe not found (set RC_EXE or install the Windows SDK); \
             building without the app icon"
        ),
    }
}

/// `rc.exe` lives under the Windows SDK. Prefer the location MSVC sets, then RC_EXE for
/// CI / unusual layouts, then fall back to the standard install root.
fn find_rc() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("RC_EXE") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    if let (Ok(dir), Ok(ver)) = (
        std::env::var("WindowsSdkDir"),
        std::env::var("WindowsSDKVersion"),
    ) {
        let p = Path::new(&dir).join(&ver).join("x64").join("rc.exe");
        if p.exists() {
            return Some(p);
        }
    }
    let root = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut best: Option<(u32, u32, PathBuf)> = None;
    if let Ok(entries) = std::fs::read_dir(root) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let mut it = name.split('.');
            let (Some(maj), Some(min), Some(_)) = (it.next(), it.next(), it.next()) else {
                continue;
            };
            let (Ok(maj), Ok(min)) = (maj.parse::<u32>(), min.parse::<u32>()) else {
                continue;
            };
            let p = e.path().join("x64").join("rc.exe");
            if p.exists()
                && best
                    .as_ref()
                    .is_none_or(|(bmaj, bmin, _)| (maj, min) > (*bmaj, *bmin))
            {
                best = Some((maj, min, p));
            }
        }
    }
    best.map(|(_, _, p)| p)
}

fn compile_res(rc_exe: &Path, out_dir: &str) -> Result<PathBuf, String> {
    // `rc.exe` resolves the .ico relative to its own cwd, so run it from OUT_DIR.
    let status = Command::new(rc_exe)
        .current_dir(out_dir)
        .args(["/nologo", "/fo", "noisegen.res", "noisegen.rc"])
        .status()
        .map_err(|e| format!("spawn {}: {e}", rc_exe.display()))?;
    if !status.success() {
        return Err(format!("{} exited {status}", rc_exe.display()));
    }
    Ok(Path::new(out_dir).join("noisegen.res"))
}

// --- icon drawing -------------------------------------------------------------

/// ICONDIR + 5 ICONDIRENTRYs + 5 32-bpp BMP entries (BGRA, bottom-up, empty AND-mask).
fn build_ico() -> Vec<u8> {
    let images: Vec<Vec<u8>> = SIZES.iter().map(|&s| bmp_entry(s)).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(SIZES.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * SIZES.len() as u32;
    for (&s, img) in SIZES.iter().zip(&images) {
        let dim = if s >= 256 { 0 } else { s as u8 }; // 0 means 256 per the ICO format
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += img.len() as u32;
    }
    for img in &images {
        out.extend_from_slice(img);
    }
    out
}

/// 32-bpp BMP entry: BITMAPINFOHEADER (biHeight doubled for the AND mask), BGRA pixels
/// bottom-up, all-zero AND mask (per-channel alpha already handles transparency).
fn bmp_entry(s: u32) -> Vec<u8> {
    let mut px = vec![0u8; (s * s * 4) as usize];
    draw(s, &mut px);
    let row_bytes = (s.div_ceil(32) * 4) as usize;
    let mut out = Vec::with_capacity(40 + px.len() + row_bytes * s as usize);
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(s as i32).to_le_bytes());
    out.extend_from_slice(&((s * 2) as i32).to_le_bytes());
    out.extend_from_slice(&[1, 0, 32, 0]);
    out.extend_from_slice(&[0; 24]); // compression, size, x/y ppm, colours used + important
    for y in (0..s).rev() {
        for x in 0..s {
            let i = ((y * s + x) * 4) as usize;
            out.extend_from_slice(&[px[i + 2], px[i + 1], px[i], px[i + 3]]); // BGRA
        }
    }
    out.resize(out.len() + (row_bytes * s as usize), 0);
    out
}

fn draw(s: u32, px: &mut [u8]) {
    let f = s as f32;
    let c = f / 2.0;
    let half = f * PAD / 2.0;
    let rr = half * CORNER;
    let r = f * DISC_RATIO / 2.0;
    let step = 1.0 / SAMPLES as f32;
    for y in 0..s {
        for x in 0..s {
            let mut a_plate = 0.0f32;
            let mut a_disc = 0.0f32;
            for j in 0..SAMPLES {
                for i in 0..SAMPLES {
                    let sx = x as f32 + (i as f32 + 0.5) * step - c;
                    let sy = y as f32 + (j as f32 + 0.5) * step - c;
                    if inside_rounded_rect(sx.abs(), sy.abs(), half, rr) {
                        a_plate += step * step;
                    }
                    if sx * sx + sy * sy <= r * r {
                        a_disc += step * step;
                    }
                }
            }
            let i = ((y * s + x) * 4) as usize;
            let (c, a) = over(DISC, a_disc, PLATE, a_plate);
            px[i] = c[0];
            px[i + 1] = c[1];
            px[i + 2] = c[2];
            px[i + 3] = (a * 255.0).round() as u8;
        }
    }
}

fn inside_rounded_rect(ax: f32, ay: f32, half: f32, rr: f32) -> bool {
    if ax > half || ay > half {
        return false;
    }
    let qx = (ax - (half - rr)).max(0.0);
    let qy = (ay - (half - rr)).max(0.0);
    qx * qx + qy * qy <= rr * rr
}

fn over(fg: [u8; 3], af: f32, bg: [u8; 3], ab: f32) -> ([u8; 3], f32) {
    let a = af + (1.0 - af) * ab;
    if a <= 0.0 {
        return ([0, 0, 0], 0.0);
    }
    let chan = |f: u8, b: u8| ((af * f as f32 + (1.0 - af) * ab * b as f32) / a).round() as u8;
    (
        [chan(fg[0], bg[0]), chan(fg[1], bg[1]), chan(fg[2], bg[2])],
        a,
    )
}
