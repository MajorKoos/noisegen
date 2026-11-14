//! Offline trim-table generator. The *procedure* is normative now (DSP §9), but
//! the tool is part of M2 — it cannot measure anything until the generators
//! exist, which is M1.
//!
//! `cargo run --bin calibrate -- --fs 48000 --seconds 60`
//!
//! What it will do, so the shape is settled before the DSP lands:
//!   1. render each generator for `--seconds` at nominal params with a fixed
//!      seed, at `--fs`;
//!   2. measure ITU-R BS.1770-4 integrated loudness (K-weighting, 400 ms blocks,
//!      75 % overlap, −70 LUFS absolute gate, −10 LU relative gate);
//!   3. emit `trim_db = TARGET_LUFS − measured_LUFS` per layer.
//!
//! §9.2 is explicit that each row must carry `measured_LUFS`, the parameter hash
//! and the tool version alongside the trim, and that any parameter change forces
//! regeneration — "the row that lies about its own inputs is how a loudness bug
//! survives review". A trim table without that provenance is not acceptable
//! output, which is why this is not stubbed with plausible numbers.

use noisegen_core::preset::V1_PRESETS;

fn main() {
    let mut fs = 48_000u32;
    let mut seconds = 60u32;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let (flag, target): (&str, &mut u32) = match arg.as_str() {
            "--fs" => ("--fs", &mut fs),
            "--seconds" => ("--seconds", &mut seconds),
            other => usage(&format!("unknown argument {other}")),
        };
        match parse(args.next()) {
            Some(value) => *target = value,
            None => usage(&format!("{flag} needs an integer")),
        }
    }

    println!(
        "calibrate: fs={fs} seconds={seconds} presets={}",
        V1_PRESETS.len()
    );

    for preset in V1_PRESETS {
        println!(
            "  {:<14} group={:?} target={:>5.1} LUFS  layers={}  trim_db=<needs rendering>",
            preset.name,
            preset.group,
            preset.group.target_lufs(),
            preset.layers.len(),
        );
    }

    eprintln!(
        "\nNot implemented: measuring requires the generators, which land in M1. \
         This tool is built out in M2 (VISION §13), and will not emit hand-tuned \
         trims as a placeholder (DSP §9.2)."
    );
    std::process::exit(1);
}

fn parse(value: Option<String>) -> Option<u32> {
    value?.parse().ok()
}

fn usage(why: &str) -> ! {
    eprintln!("calibrate: {why}");
    eprintln!("usage: calibrate [--fs <hz>] [--seconds <n>]");
    std::process::exit(2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flag_values() {
        assert_eq!(parse(Some("44100".into())), Some(44_100));
    }

    /// Bad input is a usage error, not a silent default — a 60 s measurement run
    /// started with a typo'd rate would produce a trim table for the wrong fs.
    #[test]
    fn rejects_garbage_and_missing_values() {
        assert_eq!(parse(Some("wide".into())), None);
        assert_eq!(parse(Some("-1".into())), None);
        assert_eq!(parse(None), None);
    }
}
