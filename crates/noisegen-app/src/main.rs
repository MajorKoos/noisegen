//! NoiseGen tray app.
//!
//! Zero-window guarantee (VISION §3.5, §12): no window on install, on first run,
//! or on any error path. Nothing here constructs a `tao::window::Window`, and in
//! release the binary is a Windows *subsystem* app so no console is allocated
//! either — a console appearing behind the tray icon would break §3.5 as
//! thoroughly as a dialog would.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icon;
mod menu;

use tao::{
    event::Event,
    event_loop::{ControlFlow, EventLoopBuilder},
};
use tray_icon::{TrayIcon, TrayIconBuilder};

/// `tray-icon` delivers menu events on its own thread; forwarding them through a
/// proxy is the documented standalone-tao path, and it is what makes the loop
/// wake up instead of sitting in `Wait` until the next OS message.
enum UserEvent {
    Menu(tray_icon::menu::MenuEvent),
}

fn main() {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();

    // Built once, at startup, before the tray icon exists.
    let menu::TrayMenu { menu, items } = menu::build();

    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip(menu::tooltip_for(None))
        .with_icon(icon::idle_icon())
        .build()
        .expect("tray icon");

    // §3.1 needs left-click *and* right-click to open the same menu. Showing the
    // menu on left click is `tray-icon`'s default — `with_menu_on_left_click`
    // documents default `true` — so the default is correct and is deliberately
    // left untouched rather than re-specified.

    let proxy = event_loop.create_proxy();
    tray_icon::menu::MenuEvent::set_event_handler(Some(move |event| {
        proxy.send_event(UserEvent::Menu(event)).ok();
    }));

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        let Event::UserEvent(UserEvent::Menu(event)) = event else {
            return;
        };

        match menu::classify(event.id(), &items) {
            Some(menu::Action::Quit) => {
                // M1 replaces this with fade out → drain ≤ 200 ms → exit (§3.2).
                *control_flow = ControlFlow::Exit;
            }
            Some(menu::Action::Sound(index)) => {
                // M0 plays nothing; checkmark and tooltip still have to be
                // truthful about what the user selected (§3.1 #2, #5).
                let active = items.select_sound(index);
                set_tooltip(&tray, &menu::tooltip_for(active));
            }
            Some(menu::Action::Timer(index)) => {
                // The countdown and the final-30 s fade are M4 (§7 #6).
                items.select_timer(index);
            }
            Some(menu::Action::Autostart) => {
                // The HKCU Run key and its checkmark are M4 (§7 #9).
            }
            None => (),
        }
    })
}

fn set_tooltip(tray: &TrayIcon, text: &str) {
    tray.set_tooltip(Some(text)).ok();
}
