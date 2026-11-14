//! The one menu, built once at startup and never rebuilt (VISION §3.1 #4).
//!
//! Native menus open synchronously; constructing items on open is a perceptible
//! stall. Selection changes only move checkmarks.
//!
//! The items are generated from `noisegen_core::preset::V1_PRESETS`, so the
//! catalogue stays data and the menu cannot drift from it.

use std::cell::Cell;

use noisegen_core::preset::{Preset, V1_PRESETS};
// Via tray-icon's re-export rather than a direct muda dependency: one version to
// resolve, and no chance of the menu type the app builds differing from the one
// `with_menu` expects (VISION §6.1).
use tray_icon::menu::{CheckMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem, Submenu};

/// Off, then the presets, then the timer radio, autostart, Quit.
///
/// `muda` applies a `CheckMenuItem`'s own toggle *before* it emits the click
/// event, so the checkmarks are already mid-mutation when the app sees a click.
/// The selection therefore lives here, in [`MenuItems`], and `is_checked` is
/// never consulted as a source of truth.
pub const TIMER_LABELS: [&str; 6] = ["Off", "15 min", "30 min", "45 min", "1 h", "90 min"];

/// Every item the app can react to, kept by handle because `set_checked` is the
/// only thing it ever does to them.
pub struct MenuItems {
    pub off: CheckMenuItem,
    pub presets: Vec<CheckMenuItem>,
    pub timers: Vec<CheckMenuItem>,
    pub autostart: MenuItem,
    pub quit: MenuItem,
    /// `None` is Off. `Cell` because the event loop only has `&self` here.
    sound: Cell<Option<usize>>,
    /// Index into `timers`; starts on Off.
    timer: Cell<usize>,
}

/// The assembled menu plus the handles needed to update checkmarks.
pub struct TrayMenu {
    pub menu: Menu,
    pub items: MenuItems,
}

/// `NoiseGen — <Preset>`, or `NoiseGen — Off` (§3.1 #5, §7 #7).
///
/// Hover is the fastest way to answer "what's playing" without opening a menu,
/// so this must be truthful at all times. `no output device` is added by M4 when
/// the engine reports `Lost`.
pub fn tooltip_for(preset: Option<&Preset>) -> String {
    match preset {
        Some(p) => format!("NoiseGen — {}", p.name),
        None => "NoiseGen — Off".to_string(),
    }
}

/// Fails only if the native menu handle is gone, which means the app is already
/// dying. Losing an item silently is worse than that: the menu is the only
/// interface there is, and §3.5 rules out saying so in a dialog anyway.
fn append(menu: &Menu, item: &dyn tray_icon::menu::IsMenuItem) {
    menu.append(item).expect("append to the tray menu");
}

pub fn build() -> TrayMenu {
    let menu = Menu::new();

    let off = CheckMenuItem::with_id("off", "Off", true, true, None);
    append(&menu, &off);
    append(&menu, &PredefinedMenuItem::separator());

    let mut presets = Vec::with_capacity(V1_PRESETS.len());
    for preset in V1_PRESETS {
        let item = CheckMenuItem::with_id(preset.id, preset.name, true, false, None);
        append(&menu, &item);
        presets.push(item);
    }

    append(&menu, &PredefinedMenuItem::separator());

    let timer_submenu = Submenu::new("Sleep timer", true);
    let mut timers = Vec::with_capacity(TIMER_LABELS.len());
    for (i, label) in TIMER_LABELS.iter().enumerate() {
        let item = CheckMenuItem::with_id(format!("timer-{i}"), *label, true, i == 0, None);
        let _ = timer_submenu.append(&item);
        timers.push(item);
    }
    append(&menu, &timer_submenu);

    // A plain item, not a check: `muda` would toggle the tick on click and
    // nothing else would change, which is a checkmark that lies (§3.1 #2). It
    // becomes a `CheckMenuItem` in M4, when the HKCU Run key makes the tick
    // mean something (§7 #9).
    let autostart = MenuItem::with_id("autostart", "Start with Windows", true, None);
    append(&menu, &autostart);

    append(&menu, &PredefinedMenuItem::separator());

    let quit = MenuItem::with_id("quit", "Quit", true, None);
    append(&menu, &quit);

    TrayMenu {
        menu,
        items: MenuItems {
            off,
            presets,
            timers,
            autostart,
            quit,
            sound: Cell::new(None),
            timer: Cell::new(0),
        },
    }
}

impl MenuItems {
    /// Select a preset (`None` = Off) and return what is now active, for the
    /// tooltip.
    ///
    /// Exactly two `set_checked` calls, and no rebuild (§3.1 #4). Both are
    /// unconditional rather than "skip if unchanged" because `muda` has already
    /// unchecked the item the user clicked — including when they re-click the
    /// current selection, which must stay checked.
    pub fn select_sound(&self, index: Option<usize>) -> Option<&'static Preset> {
        match self.sound.replace(index) {
            Some(prev) => self.presets[prev].set_checked(false),
            None => self.off.set_checked(false),
        }

        match index {
            Some(i) => {
                self.presets[i].set_checked(true);
                V1_PRESETS.get(i)
            }
            None => {
                self.off.set_checked(true);
                None
            }
        }
    }

    /// Move the timer radio. Same two-call rule.
    pub fn select_timer(&self, index: usize) {
        self.timers[self.timer.replace(index)].set_checked(false);
        self.timers[index].set_checked(true);
    }

    /// Which sound item shows a tick — read-only, and only ever a test asking
    /// whether the radio has exactly one. The app itself uses `sound`, because
    /// `muda` mutates the ticks before the click event arrives.
    #[cfg(test)]
    fn checked_sound(&self) -> Option<usize> {
        if self.off.is_checked() {
            return Some(self.presets.len());
        }
        self.presets.iter().position(|m| m.is_checked())
    }
}

/// Which menu item was clicked.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// `None` is Off.
    Sound(Option<usize>),
    Timer(usize),
    Autostart,
    Quit,
}

/// Resolves an id against the items we built. Takes the id rather than the
/// `MenuEvent` so the mapping is testable without a native event.
pub fn classify(id: &MenuId, items: &MenuItems) -> Option<Action> {
    if id == items.quit.id() {
        return Some(Action::Quit);
    }
    if id == items.autostart.id() {
        return Some(Action::Autostart);
    }
    if id == items.off.id() {
        return Some(Action::Sound(None));
    }
    if let Some(i) = items.presets.iter().position(|m| m.id() == id) {
        return Some(Action::Sound(Some(i)));
    }
    if let Some(i) = items.timers.iter().position(|m| m.id() == id) {
        return Some(Action::Timer(i));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(items: &MenuItems) -> Vec<String> {
        let mut v = vec![items.off.text()];
        v.extend(items.presets.iter().map(|m| m.text()));
        v.extend(items.timers.iter().map(|m| m.text()));
        v.push(items.autostart.text());
        v.push(items.quit.text());
        v
    }

    #[test]
    fn tooltip_names_the_preset_or_off() {
        assert_eq!(tooltip_for(None), "NoiseGen — Off");
        assert_eq!(
            tooltip_for(Preset::by_id("rainy-window")),
            "NoiseGen — Rainy Window"
        );
    }

    #[test]
    fn timer_menu_matches_the_v1_items() {
        assert_eq!(
            TIMER_LABELS,
            ["Off", "15 min", "30 min", "45 min", "1 h", "90 min"]
        );
    }

    /// VISION §3.1, verbatim order, on the real menu the app hands the OS.
    #[test]
    fn menu_items_are_the_v1_set_in_order() {
        let TrayMenu { items, .. } = build();
        let mut expected = vec!["Off".to_string()];
        expected.extend(V1_PRESETS.iter().map(|p| p.name.to_string()));
        expected.extend(TIMER_LABELS.iter().map(|s| s.to_string()));
        expected.push("Start with Windows".to_string());
        expected.push("Quit".to_string());
        assert_eq!(labels(&items), expected);
    }

    /// §13 M0: one checkmark, on Off. Also the §7 #7 claim that status is
    /// truthful from the first frame.
    #[test]
    fn exactly_one_sound_checkmark_at_launch_and_it_is_off() {
        let TrayMenu { items, .. } = build();
        assert_eq!(items.checked_sound(), Some(items.presets.len()));
        assert_eq!(items.timer.get(), 0);
        assert!(items.timers[0].is_checked());
    }

    /// The radio must never show two sounds, including after a re-click on the
    /// item that was already selected — the case `muda`'s auto-toggle breaks.
    #[test]
    fn selecting_a_sound_leaves_exactly_one_checkmark() {
        let TrayMenu { items, .. } = build();
        for i in 0..items.presets.len() {
            items.select_sound(Some(i));
            assert_eq!(items.checked_sound(), Some(i), "after selecting {i}");
        }
        items.select_sound(Some(2));
        items.select_sound(Some(2));
        assert_eq!(items.checked_sound(), Some(2));

        items.select_sound(None);
        assert_eq!(items.checked_sound(), Some(items.presets.len()));
    }

    #[test]
    fn selecting_a_sound_returns_the_preset_for_the_tooltip() {
        let TrayMenu { items, .. } = build();
        assert_eq!(
            items.select_sound(Some(2)).map(|p| p.id),
            Some("rainy-window")
        );
        assert_eq!(items.select_sound(None).map(|p| p.id), None);
    }

    #[test]
    fn selecting_a_timer_leaves_exactly_one_tick() {
        let TrayMenu { items, .. } = build();
        for i in 0..items.timers.len() {
            items.select_timer(i);
            assert_eq!(items.timers.iter().filter(|m| m.is_checked()).count(), 1);
            assert!(items.timers[i].is_checked());
        }
    }

    #[test]
    fn every_item_maps_to_an_action_and_nothing_else_does() {
        let TrayMenu { items, .. } = build();
        assert_eq!(classify(items.quit.id(), &items), Some(Action::Quit));
        assert_eq!(
            classify(items.autostart.id(), &items),
            Some(Action::Autostart)
        );
        assert_eq!(classify(items.off.id(), &items), Some(Action::Sound(None)));
        assert_eq!(
            classify(items.presets[3].id(), &items),
            Some(Action::Sound(Some(3)))
        );
        assert_eq!(
            classify(items.timers[4].id(), &items),
            Some(Action::Timer(4))
        );
        assert_eq!(classify(&MenuId::new("timer-99"), &items), None);
    }
}
