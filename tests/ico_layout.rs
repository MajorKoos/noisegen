//! The generated `.ico` must be laid out the way it claims.
//!
//! Named bug this guards: `build.rs` declared `biSize = 40` but wrote only 36 header
//! bytes, so every reader that honours `biSize` started the pixel data 4 bytes early and
//! sheared each row — the mark Windows shows in Start, taskbar and Explorer was corrupt
//! while the build stayed green. A stride, offset or `biSize` slip is invisible to every
//! other test here, so the bytes themselves are checked.

const SIZES: [u32; 5] = [16, 24, 32, 48, 256];

fn le16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

#[test]
fn every_entry_holds_exactly_what_it_declares() {
    let path = std::path::Path::new(env!("OUT_DIR")).join("noisegen.ico");
    let b = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    assert_eq!(&b[..4], &[0, 0, 1, 0], "not an ICO");
    assert_eq!(le16(&b, 4) as usize, SIZES.len(), "one entry per size");

    let mut offset = 6 + 16 * SIZES.len() as u32; // ICONDIR + ICONDIRENTRYs
    for (n, &s) in SIZES.iter().enumerate() {
        let e = 6 + 16 * n;
        let dim = if s >= 256 { 0 } else { s as u8 }; // 0 means 256 per the ICO format
        assert_eq!([b[e], b[e + 1]], [dim, dim], "entry {n} ({s}px) dimensions");
        assert_eq!(le16(&b, e + 4), 1, "entry {n} planes");
        assert_eq!(le16(&b, e + 6), 32, "entry {n} bpp");

        let len = le32(&b, e + 8);
        let pos = le32(&b, e + 12);
        assert_eq!(
            pos, offset,
            "entry {n} must follow the last one with no gap"
        );
        assert!(
            (pos as usize) + (len as usize) <= b.len(),
            "entry {n} runs past the end of the file"
        );

        let h = pos as usize;
        assert_eq!(le32(&b, h), 40, "biSize must be the header's real length");
        assert_eq!(le32(&b, h + 4), s, "biWidth");
        assert_eq!(
            le32(&b, h + 8),
            2 * s,
            "biHeight counts the colour rows and the AND mask"
        );
        assert_eq!(le16(&b, h + 12), 1, "biPlanes");
        assert_eq!(le16(&b, h + 14), 32, "biBitCount");

        // 40-byte header + 32-bpp pixels + the 1-bpp AND mask, rows padded to 4 bytes.
        let want = 40 + s * s * 4 + s * s.div_ceil(32) * 4;
        assert_eq!(len, want, "entry {n} ({s}px) header + pixels + mask");
        offset += len;
    }
    assert_eq!(offset as usize, b.len(), "nothing may trail the last entry");
}
