#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adaptive;
mod prefs;
mod settings;
mod startup;

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::BufferSize;
use fundsp::prelude::*;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::adaptive::{Gains, Shaper, SHAPED_TRIMS};
use crate::settings::SETTINGS;

/// Menu order: index 0 = White, 1 = Pink, 2 = Brown.
const COLOURS: [&str; 3] = ["white", "pink", "brown"];

/// Per-colour trims toward one perceived level: all three measured at −33 LUFS
/// (DSP.md §5, `level_match::derive_trims`). K-weighting discards brown's bass, so
/// the wall-sounding colour is the quietest on the meter and needs the biggest trim.
/// Measured values are the raw 10^((target − unity)/20), unrounded.
const TRIMS: [f32; 3] = [0.027_160, 0.115_166, 0.355_778];

/// The only thing the UI thread hands the audio thread: a target amplitude (0..1) and
/// how long to get there (ms) per slot. One-way, relaxed — the callback never blocks.
/// Both live in ONE word so the pair is never torn: a separate target and duration can be
/// read straddled, giving a new target with a stale 0 duration, which clamps to a 1 ms
/// ramp — an assigned gain by any other name (§4's forbidden click).
#[derive(Default)]
struct Controls {
    slots: [AtomicU64; 3],
}

impl Controls {
    fn set(&self, i: usize, target: f32, dur_ms: f32) {
        let packed = ((target.to_bits() as u64) << 32) | (dur_ms as u32 as u64);
        self.slots[i].store(packed, Ordering::Relaxed);
    }

    fn read(&self, i: usize) -> (f32, f32) {
        let packed = self.slots[i].load(Ordering::Relaxed);
        (
            f32::from_bits((packed >> 32) as u32),
            (packed as u32) as f32,
        )
    }
}

enum AppEvent {
    Menu(tray_icon::menu::MenuId),
    DeviceLost,
    AdaptiveLost,
}

type Noise = fundsp::noise::Noise;
type White = An<Noise>;
type Pink = An<Pipe<Noise, Pinkpass<f32>>>;
type Brown = An<Pipe<Noise, Binop<FrameMul<U1>, Lowpole<f32, U1>, Constant<U1>>>>;

/// The three generators. `fundsp` nodes are `Send` but not `Sync`, so they live in a
/// thread-local the callback owns — the stream callback always runs on one thread.
struct Generators {
    white: White,
    pink: Pink,
    brown: Brown,
    /// The same colours through the 8-band shaping chain, used only while Adaptive is
    /// on (or ramping to it). Kept alive beside the direct generators so the two can
    /// crossfade — a toggle swaps noise streams, and a swap is a click (§4).
    shaper: Shaper,
    /// Direct→shaped mix, ramped toward `Gains::mix_target` at the crossfade length.
    mix: f32,
    /// Envelope state, ramped per sample toward each slot's target.
    env: [f32; 3],
}

thread_local! {
    static GENS: RefCell<Option<Generators>> = const { RefCell::new(None) };
}

fn main() {
    // Only visible when there is a console to write to (debug builds, or the exe run
    // from a terminal), which is exactly when the knobs are being turned.
    eprintln!("NoiseGen: {}", SETTINGS.describe());
    let event_loop = tao::event_loop::EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Built once at startup and never rebuilt — selecting only moves checkmarks.
    let menu = Menu::new();
    let off = CheckMenuItem::with_id("off", "Off", true, true, None);
    let colours: Vec<CheckMenuItem> = COLOURS
        .iter()
        .map(|n| CheckMenuItem::with_id(*n, title_case(n), true, false, None))
        .collect();
    let startup_state = startup::enabled();
    let start_at_login = CheckMenuItem::with_id(
        "start_at_login",
        "Start with Windows",
        startup_state.is_some(),
        startup_state.unwrap_or(false),
        None,
    );
    let quit = MenuItem::with_id("quit", "Quit", true, None);

    // Graceful absence: no mic at startup means no item at all — the menu is the
    // product, and a dead item on it is a window we refuse to open (ADAPTIVE.md).
    let adaptive = cpal::default_host()
        .default_input_device()
        .map(|_| CheckMenuItem::with_id("adaptive", "Adaptive", true, false, None));

    menu.append(&off).unwrap();
    menu.append(&PredefinedMenuItem::separator()).unwrap();
    for c in &colours {
        menu.append(c).unwrap();
    }
    if let Some(a) = &adaptive {
        menu.append(a).unwrap();
    }
    menu.append(&PredefinedMenuItem::separator()).unwrap();
    menu.append(&start_at_login).unwrap();
    menu.append(&quit).unwrap();

    let controls = Arc::new(Controls::default());
    let gains = Arc::new(Gains::new());

    // Register before the tray exists so no early click is dropped. Menu events arrive
    // on tray-icon's own message thread; funnel them onto the event loop.
    MenuEvent::set_event_handler(Some({
        let proxy = proxy.clone();
        move |e: MenuEvent| {
            let _ = proxy.send_event(AppEvent::Menu(e.id));
        }
    }));

    let mut tray = match TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon(icon(None))
        .with_tooltip("NoiseGen — Off")
        .build()
    {
        Ok(t) => {
            // Left OR right click opens the same menu (VISION.md §2).
            t.set_show_menu_on_left_click(true);
            Some(t)
        }
        Err(e) => {
            eprintln!("tray icon failed: {e}");
            None
        }
    };

    let (stream, queue_ms) = match build_stream(&controls, &gains, &proxy) {
        Some((s, q)) => (Some(s), q),
        None => (None, 0), // no stream: nothing is in flight
    };
    let mut app = App {
        controls,
        gains,
        tray: tray.take(),
        stream,
        queue_ms,
        proxy,
        off: off.clone(),
        colours: colours.clone(),
        adaptive,
        adaptive_stream: None,
        adaptive_wanted: false,
        start_at_login,
        current: None,
        quit_at: None,
        stop_at: None,
    };

    // Restore the last colour before the loop starts. Adaptive is not persisted and
    // is not restored: the mic opens only when a colour is playing and the user asks.
    if let Some(i) = prefs::load() {
        app.current = Some(i);
        app.controls.set(i, 1.0, SETTINGS.fade_in_ms);
        app.sync_checks();
        app.refresh_tray();
    }

    event_loop.run(move |event, _target, flow| {
        *flow = app.wait();
        match event {
            tao::event::Event::UserEvent(AppEvent::Menu(id)) => app.on_menu(&id, flow),
            tao::event::Event::UserEvent(AppEvent::DeviceLost) => app.on_device_lost(),
            tao::event::Event::UserEvent(AppEvent::AdaptiveLost) => app.on_adaptive_lost(),
            _ => app.maybe_quit(flow),
        }
    });
}

struct App {
    controls: Arc<Controls>,
    gains: Arc<Gains>,
    tray: Option<TrayIcon>,
    stream: Option<cpal::Stream>,
    /// Queue depth in ms at the moment the stream was opened — see `build_stream`.
    /// Fades and the quit wait are extended by this much so the last audio written
    /// is actually played before the stream is dropped.
    queue_ms: u64,
    /// The mic stream, alive only while Adaptive is wanted *and* a colour is playing.
    /// Dropping it releases the device, exactly as the Off fade does for the output stream.
    adaptive_stream: Option<cpal::Stream>,
    /// The user's intent: is Adaptive checked? This is the honest source of truth for
    /// the checkmark; `adaptive_stream` only means the mic is actually open.
    adaptive_wanted: bool,
    /// Needed to rebuild the stream when a colour is picked after Off released the device.
    proxy: tao::event_loop::EventLoopProxy<AppEvent>,
    /// Menu handles. muda items are `Rc`-backed, so these drive the same native
    /// items the tray menu owns — the menu is never rebuilt, only re-checked.
    off: CheckMenuItem,
    colours: Vec<CheckMenuItem>,
    /// `None` when no input device existed at startup, in which case there is no item.
    adaptive: Option<CheckMenuItem>,
    start_at_login: CheckMenuItem,
    current: Option<usize>,
    quit_at: Option<Instant>,
    /// When an Off fade lands, drop the stream here (releases the device). §2, §5.
    stop_at: Option<Instant>,
}

/// The mic opens only while a colour is playing and the user asked for it — the one
/// rule behind "Off is off". Factored out so the transition is testable without a mic.
fn adaptive_should_open(wanted: bool, current: Option<usize>) -> bool {
    wanted && current.is_some()
}

impl App {
    fn wait(&self) -> tao::event_loop::ControlFlow {
        let next = match (self.quit_at, self.stop_at) {
            (Some(q), Some(s)) => Some(q.min(s)),
            (Some(q), None) => Some(q),
            (None, Some(s)) => Some(s),
            (None, None) => None,
        };
        match next {
            Some(t) => tao::event_loop::ControlFlow::WaitUntil(t),
            None => tao::event_loop::ControlFlow::Wait,
        }
    }

    fn on_menu(&mut self, id: &tray_icon::menu::MenuId, flow: &mut tao::event_loop::ControlFlow) {
        if id == "start_at_login" {
            if let Some(enabled) = startup::enabled() {
                startup::set(!enabled);
            }
            let state = startup::enabled();
            self.start_at_login.set_checked(state.unwrap_or(false));
            self.start_at_login.set_enabled(state.is_some());
            return;
        }
        if self.adaptive.as_ref().is_some_and(|a| id == a.id()) {
            self.toggle_adaptive();
            return;
        }
        if id == "quit" {
            for i in 0..3 {
                self.controls.set(i, 0.0, SETTINGS.quit_ms as f32);
            }
            // The ramp lands queue_ms after we write it; exiting on the ramp would drop
            // the tail still queued to the DAC.
            let at = Instant::now() + Duration::from_millis(SETTINGS.quit_ms + self.queue_ms);
            self.quit_at = Some(at);
            *flow = tao::event_loop::ControlFlow::WaitUntil(at);
            return;
        }

        let picked = COLOURS.iter().position(|c| id == *c);
        match (self.current, picked) {
            (Some(_), None) => self.fade_all_out(SETTINGS.fade_out_ms),
            (None, Some(n)) => {
                // Picking after an Off means the device was released (§2: fade out,
                // *then* stop). Re-open it before the fade-in target is armed.
                if self.stream.is_none() {
                    if let Some((s, q)) = build_stream(&self.controls, &self.gains, &self.proxy) {
                        self.stream = Some(s);
                        self.queue_ms = q;
                    }
                }
                self.stop_at = None;
                self.controls.set(n, 1.0, SETTINGS.fade_in_ms);
            }
            (Some(old), Some(new)) if old != new => {
                // Equal-power crossfade: both slots ramp over the same window, and the
                // callback applies sqrt, so total power stays flat through the switch.
                self.controls.set(old, 0.0, SETTINGS.crossfade_ms);
                self.controls.set(new, 1.0, SETTINGS.crossfade_ms);
            }
            _ => {}
        }
        if picked.is_some() {
            self.current = picked;
        }
        prefs::store(self.current);
        self.sync_adaptive();
        self.refresh_tray();
        // Re-arm after the match: an Off click just set `stop_at`, and the loop computed
        // `flow` before that, so without this the wake-up for the stop never comes.
        *flow = self.wait();
    }

    /// The one rule for the mic: it only opens while a colour is playing and the user
    /// asked for it. Off never has the mic open, whatever the checkmark says.
    fn sync_adaptive(&mut self) {
        let should = adaptive_should_open(self.adaptive_wanted, self.current);
        if should && self.adaptive_stream.is_none() {
            self.adaptive_stream =
                adaptive::build_input_stream(&self.gains, &self.proxy, SETTINGS.tuning);
            if self.adaptive_stream.is_some() {
                self.gains.set_on(true);
            } else {
                // The mic is unopenable (not plugged in, busy, …): say so with an
                // honest uncheck rather than leaving the checkmark lying.
                self.adaptive_wanted = false;
            }
        } else if !should && self.adaptive_stream.is_some() {
            self.adaptive_stream = None; // drop releases the mic
            self.gains.set_on(false);
        }
        self.sync_checks();
    }

    fn refresh_tray(&self) {
        let label = match self.current {
            Some(i) => format!("NoiseGen — {}", title_case(COLOURS[i])),
            None => "NoiseGen — Off".into(),
        };
        if let Some(t) = &self.tray {
            let _ = t.set_tooltip(Some(&label));
            let _ = t.set_icon(Some(icon(self.current)));
        }
    }

    /// Exactly one checkmark, always the truth — the menu's item count is the roadmap
    /// and the checkmark is the only status surface we have (VISION.md §2).
    fn sync_checks(&self) {
        self.off.set_checked(self.current.is_none());
        for (i, item) in self.colours.iter().enumerate() {
            item.set_checked(self.current == Some(i));
        }
        // Adaptive is a second, independent axis: it qualifies whichever sound plays,
        // so it carries its own checkmark rather than replacing the colour's. The
        // checkmark is the user's intent (adaptive_wanted), not the mic's state —
        // "checked" must never silently mean "mic is open".
        if let Some(a) = &self.adaptive {
            a.set_checked(self.adaptive_wanted);
        }
    }

    /// Flip the intent; `sync_adaptive` reconciles the mic with it. The audio path
    /// follows via `Gains`; the crossfade there is what makes this click-free, so
    /// nothing here fades anything itself.
    fn toggle_adaptive(&mut self) {
        self.adaptive_wanted = !self.adaptive_wanted;
        self.sync_adaptive();
    }

    fn fade_all_out(&mut self, ms: f32) {
        for i in 0..3 {
            self.controls.set(i, 0.0, ms);
        }
        self.current = None;
        // Release the device once the ramp lands — not on the click. §2, §5. The ramp
        // is heard queue_ms after it is written, so the wait covers that tail too:
        // dropping the Stream at the ramp would discard the queue mid-fade, and cpal's
        // Stop does not drain it.
        self.stop_at = Some(Instant::now() + Duration::from_millis(ms as u64 + self.queue_ms));
    }

    /// V1: release the device and say so, but keep the colour checked (VISION.md §4.3).
    /// Rebuilding on the new default device every 5 s is M3.
    fn on_device_lost(&mut self) {
        self.stream = None;
        if let Some(t) = &self.tray {
            let _ = t.set_tooltip(Some("NoiseGen — no output device"));
        }
    }

    /// The whole adaptive error story: the mic went away mid-flight, so adaptation
    /// stops and the sound keeps playing exactly as it did before the toggle. The item
    /// unchecks; the tooltip is already telling the truth about the sound (ADAPTIVE.md).
    fn on_adaptive_lost(&mut self) {
        self.adaptive_stream = None;
        self.adaptive_wanted = false;
        self.gains.set_on(false);
        self.sync_checks();
    }

    fn maybe_quit(&mut self, flow: &mut tao::event_loop::ControlFlow) {
        if let Some(at) = self.stop_at {
            if Instant::now() >= at {
                // The Off fade has landed: dropping the Stream stops the callback and
                // releases the device (§2). Without this, "Off" only goes quiet.
                self.stream = None;
                self.stop_at = None;
                *flow = self.wait();
            }
        }
        if let Some(at) = self.quit_at {
            if Instant::now() >= at {
                self.stream = None; // drop releases the device
                *flow = tao::event_loop::ControlFlow::Exit;
            }
        }
    }
}

/// Open the default output device at its native config. The callback allocates nothing,
/// takes no lock and does no I/O: it reads the atomics and sums three generators
/// through a per-slot equal-power envelope (§1, §4.2).
/// How much audio is in the queue when the ramp lands, in ms, alongside the stream.
///
/// The ramp is applied as we *write*, so a fade finishing at t is only heard at
/// t + this much: dropping the stream when the ramp lands discards the tail still in
/// flight. At the 4096-frame default on a 48 kHz device that is 85 ms of a 1000 ms
/// fade, whose envelope is still 0.085 — an amplitude of sqrt(0.085) = 0.29, nearly a
/// third of full level, cut straight to silence: the click §4 forbids. `0` means we
/// asked the host for its own default and have nothing to account for.
fn build_stream(
    controls: &Arc<Controls>,
    gains: &Arc<Gains>,
    proxy: &tao::event_loop::EventLoopProxy<AppEvent>,
) -> Option<(cpal::Stream, u64)> {
    let device = cpal::default_host().default_output_device()?;
    let config = device.default_output_config().ok()?;
    let mut stream_config = config.config();
    // How far behind the DAC we are allowed to queue, which is how long a late
    // wake-up can be absorbed before the DAC runs dry. `BufferSize::Default` asks for
    // the device period; measured on a Modi 3 (48 kHz, advertising 480 frames only),
    // that handed back at most 1056 frames in one callback — 22 ms of catch-up — and
    // asking for 4096 was accepted and handed back 4096, i.e. 85 ms. In shared mode a
    // larger request cannot shorten the callback period (cpal wasapi/device.rs:847),
    // so it costs latency a masking noise does not need and buys only slack.
    let ring_frames = SETTINGS.ring_frames;
    if ring_frames > 0 {
        stream_config.buffer_size = BufferSize::Fixed(ring_frames);
    }
    let sample_rate = config.sample_rate() as f64;
    let crossfade_ms = SETTINGS.crossfade_ms;
    let channels = if config.channels() == 0 {
        1
    } else {
        config.channels() as usize
    };

    let controls = controls.clone();
    let gains = gains.clone();
    let data_fn = move |data: &mut [f32], _info: &cpal::OutputCallbackInfo| {
        GENS.with(|slot| {
            let mut cell = slot.borrow_mut();
            let g = cell.get_or_insert_with(|| {
                let mut g = Generators {
                    white: white(),
                    pink: pink::<f32>(),
                    brown: brown::<f32>(),
                    shaper: Shaper::new(sample_rate),
                    mix: 0.0,
                    env: [0.0; 3],
                };
                // Brown's 10 Hz corner is rate-dependent, so tell the node its rate.
                g.pink.set_sample_rate(sample_rate);
                g.brown.set_sample_rate(sample_rate);
                g
            });

            // Per-frame target level and per-sample ramp step, read from the atomics.
            let mut level = [0.0f32; 3];
            let mut step = [0.0f32; 3];
            for i in 0..3 {
                let (target, ms) = controls.read(i);
                let seconds = (ms / 1000.0).max(0.001) as f64;
                step[i] = (1.0 / (seconds * sample_rate)) as f32;
                level[i] = target;
            }

            // The direct↔shaped mix, ramped at the crossfade length so toggling
            // Adaptive never swaps noise streams on a step (§4).
            let mix_target = gains.mix_target();
            let mix_seconds = (crossfade_ms / 1000.0).max(0.001) as f64;
            let mix_step = (1.0 / (mix_seconds * sample_rate)) as f32;
            // 8 AtomicU32 reads per *frame*, not per sample: cheap, and the gains move
            // on a ~0.3 s time constant, so a per-sample read would buy nothing.
            let band_gains = gains.read();

            for frame in data.chunks_mut(channels) {
                for i in 0..3 {
                    // Ramp every sample, so a re-anchored target never steps (§4).
                    g.env[i] = ramp(g.env[i], level[i], step[i]);
                }
                g.mix = ramp(g.mix, mix_target, mix_step);
                // Two uncorrelated paths, so the mix is equal-power (§4): at mix 0 this is
                // byte-for-byte today's output, at 1 the shaped chain alone, and flat
                // between — a toggle never swaps noise streams on a step.
                let w_direct = (1.0 - g.mix).sqrt();
                let w_shaped = g.mix.sqrt();
                let mut direct = 0.0f32;
                let mut shaped = 0.0f32;
                if w_direct > 0.0 {
                    if g.env[0] > 0.0 {
                        direct += TRIMS[0] * g.env[0].sqrt() * g.white.get_mono();
                    }
                    if g.env[1] > 0.0 {
                        direct += TRIMS[1] * g.env[1].sqrt() * g.pink.get_mono();
                    }
                    if g.env[2] > 0.0 {
                        direct += TRIMS[2] * g.env[2].sqrt() * g.brown.get_mono();
                    }
                }
                if w_shaped > 0.0 {
                    if g.env[0] > 0.0 {
                        shaped +=
                            SHAPED_TRIMS[0] * g.env[0].sqrt() * g.shaper.sample(0, &band_gains);
                    }
                    if g.env[1] > 0.0 {
                        shaped +=
                            SHAPED_TRIMS[1] * g.env[1].sqrt() * g.shaper.sample(1, &band_gains);
                    }
                    if g.env[2] > 0.0 {
                        shaped +=
                            SHAPED_TRIMS[2] * g.env[2].sqrt() * g.shaper.sample(2, &band_gains);
                    }
                }
                frame.fill(direct * w_direct + shaped * w_shaped); // mono → every channel
            }
        });
    };

    let err_fn = {
        let proxy = proxy.clone();
        move |e: cpal::Error| {
            // Only these mean the stream is genuinely dead. cpal 0.18 handles the rest
            // live: DeviceChanged = the route moved and cpal already followed it, the
            // stream stays active; Xrun is one glitch; RealtimeDenied still plays. A
            // rebuild fixes none of those — tearing down for them turns a hiccup into
            // permanent silence, which is the very "why no sound" bug the docs warn of.
            let dead = matches!(
                e.kind(),
                cpal::ErrorKind::DeviceNotAvailable
                    | cpal::ErrorKind::HostUnavailable
                    | cpal::ErrorKind::StreamInvalidated
            );
            if dead {
                let _ = proxy.send_event(AppEvent::DeviceLost);
            }
        }
    };

    let stream = device
        .build_output_stream::<f32, _, _>(stream_config, data_fn, err_fn, None)
        .ok()?;
    stream.play().ok()?; // cpal ≥0.18 hands back a paused stream — skip this and it is silent forever.
    let queue_ms = (ring_frames as f64 * 1000.0 / sample_rate).ceil() as u64;
    Some((stream, queue_ms))
}

fn ramp(current: f32, target: f32, step: f32) -> f32 {
    if current < target {
        (current + step).min(target)
    } else {
        (current - step).max(target)
    }
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// A flat filled disc — legible inside the Windows 11 overflow flyout.
fn icon(selected: Option<usize>) -> Icon {
    let colour = match selected {
        None => [140, 140, 140, 255],
        Some(0) => [235, 235, 235, 255],
        Some(1) => [209, 139, 168, 255],
        Some(2) => [138, 106, 79, 255],
        Some(_) => unreachable!(),
    };
    const S: u32 = 32;
    let mut rgba = vec![0u8; (S * S * 4) as usize];
    let c = (S as f32 - 1.0) / 2.0;
    let r = S as f32 / 2.0 - 1.0;
    for y in 0..S {
        for x in 0..S {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            if dx * dx + dy * dy <= r * r {
                let i = ((y * S + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&colour);
            }
        }
    }
    Icon::from_rgba(rgba, S, S).expect("32x32 rgba is a valid icon")
}

#[cfg(test)]
mod adaptive_gate {
    use super::*;

    #[test]
    fn mic_opens_only_with_intent_and_a_colour() {
        // Wanted but Off: the mic stays closed, whatever the checkmark says.
        assert!(!adaptive_should_open(true, None));
        // Wanted and playing: open.
        assert!(adaptive_should_open(true, Some(0)));
        assert!(adaptive_should_open(true, Some(2)));
        // Not wanted: never, playing or not.
        assert!(!adaptive_should_open(false, Some(1)));
        assert!(!adaptive_should_open(false, None));
    }
}

/// DSP.md §5/§6 — the three colours must land on one perceived level. Render each raw
/// generator 30 s at 48 kHz through the meter, exactly the §5 measurement recipe.
#[cfg(test)]
mod level_match {
    use super::TRIMS;
    use ebur128::{EbuR128, Mode};
    use fundsp::prelude::*;

    const RATE: u32 = 48_000;
    const SECONDS: usize = 30;
    const TARGET: f64 = -33.0;
    /// Ceiling, not target. −33 LUFS says how loud the colours *feel*; this says the
    /// trims never hand the device a signal already at full scale, so a lossy encoder
    /// or volume boost downstream still has room.
    const MAX_DBTP: f64 = -1.0;

    /// Loudness, loudest sample and true peak of `node` at `gain`, over the §5 render.
    /// The noise seed is fixed (node default, hash 0), so this is reproducible.
    fn measure(mut node: impl AudioUnit, gain: f32) -> (f64, f32, f64) {
        node.set_sample_rate(RATE as f64);
        let mut meter = EbuR128::new(1, RATE, Mode::M | Mode::TRUE_PEAK).unwrap();
        let mut peak = 0.0f32;
        let mut block = vec![0.0f32; 4_800]; // 100 ms; 300 blocks make 30 s.
        for _ in 0..(SECONDS * RATE as usize) / block.len() {
            for s in block.iter_mut() {
                *s = gain * node.get_mono();
                peak = peak.max(s.abs());
            }
            meter.add_frames_f32(&block).unwrap();
        }
        (
            meter.loudness_momentary().unwrap(),
            peak,
            meter.true_peak(0).unwrap(),
        )
    }

    fn dbtp(linear: f64) -> f64 {
        20.0 * linear.log10()
    }

    #[test]
    fn colours_land_at_one_level() {
        let measured = [
            measure(white(), TRIMS[0]),
            measure(pink::<f32>(), TRIMS[1]),
            measure(brown::<f32>(), TRIMS[2]),
        ];
        let levels = [measured[0].0, measured[1].0, measured[2].0];
        let high = levels.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b));
        let low = levels.iter().fold(f64::INFINITY, |a, &b| a.min(b));
        for (i, (lufs, peak, true_peak)) in measured.into_iter().enumerate() {
            assert!(lufs.is_finite(), "colour {i} metered {lufs}");
            // §6 bounded: never a sample outside ±1.0, even before the fade.
            assert!(peak <= 1.0, "colour {i} peaks at {peak}");
            assert!(
                dbtp(true_peak) <= MAX_DBTP,
                "colour {i} true peak is {:.2} dBTP, ceiling {MAX_DBTP}",
                dbtp(true_peak)
            );
            assert!(
                (lufs - TARGET).abs() < 0.5,
                "colour {i} measures {lufs:.2} LUFS, target {TARGET}"
            );
        }
        assert!(
            high - low < 1.5,
            "spread {:.2} LU over {levels:?}",
            high - low
        );
    }

    #[test]
    #[ignore = "one-off §5 derivation: run with --include-ignored --nocapture"]
    fn derive_trims() {
        let white = measure(white(), 1.0);
        let pink = measure(pink::<f32>(), 1.0);
        let brown = measure(brown::<f32>(), 1.0);
        for (name, unity, trim) in [
            ("white", white, TRIMS[0]),
            ("pink", pink, TRIMS[1]),
            ("brown", brown, TRIMS[2]),
        ] {
            // Unity gain also carries the worst-case true peak: the trims are all
            // below 1.0, so anything louder than that at unity stays out of range.
            println!(
                "{name}: unity {:+.3} LUFS tp {:.2} dBTP -> trim {trim:.6} ({:+.3} LU)",
                unity.0,
                dbtp(unity.2),
                unity.0 - TARGET
            );
        }
    }
}
