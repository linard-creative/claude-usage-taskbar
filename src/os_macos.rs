//! Everything that talks to macOS. `os_windows.rs` has the same surface.

use crate::{State, display, settings, shows_numbers};
use auto_launch::{AutoLaunch, AutoLaunchBuilder, MacOSLaunchMode};
use chrono::Utc;
use slint::ComponentHandle;
use slint::winit_030::{WinitWindowAccessor, winit};
use std::cell::RefCell;
use std::fs::File;
use std::sync::OnceLock;

pub const AUTOSTART_LABEL: &str = "Start at login";
pub const STRIP_LABEL: &str = "Text in menu bar";
pub const REFRESH_GLYPH: &str = "↻";
pub const GLYPH_FONT: &str = ""; // the default font has the arrow
pub const ICON_FONT: &str = "/System/Library/Fonts/Supplemental/Arial Bold.ttf";
/// tray-icon draws the icon 22pt tall (full menu bar); system icons are ~16pt.
pub const ICON_SCALE: f32 = 0.72;

/// Must match `CFBundleIdentifier` in the app bundle (`scripts/build.sh`).
const BUNDLE_ID: &str = "com.linardcreative.ClaudeUsageTray";

/// False when another copy already runs.
pub fn single_instance() -> bool {
    static LOCK: OnceLock<File> = OnceLock::new(); // held until the process exits
    let dir = settings::config_dir();
    let _ = std::fs::create_dir_all(&dir);
    let Ok(file) = File::create(dir.join("app.lock")) else {
        return true; // can't check, so run rather than never start
    };
    if file.try_lock().is_err() {
        return false;
    }
    let _ = LOCK.set(file);
    true
}

/// Sends notifications as the app bundle, so they show its name and icon.
pub fn prepare_notifications() {
    let _ = mac_notification_sys::set_application(BUNDLE_ID);
}

pub fn notify(title: &str, text: &str) {
    let _ = mac_notification_sys::send_notification(title, None, text, None);
}

/// Off when "Reduce motion" is on; then no sweep when the flyout opens.
pub fn animations_on() -> bool {
    !objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// Bounds of the monitor at `x, y` (the first one if none holds it), as
/// [left, top, right, bottom] in physical pixels.
pub fn work_area(w: &slint::Window, x: i32, y: i32) -> [i32; 4] {
    w.with_winit_window(|ww| {
        let rects: Vec<[i32; 4]> = ww
            .available_monitors()
            .map(|m| {
                let (p, s) = (m.position(), m.size());
                [p.x, p.y, p.x + s.width as i32, p.y + s.height as i32]
            })
            .collect();
        let holds = |r: &&[i32; 4]| (r[0]..r[2]).contains(&x) && (r[1]..r[3]).contains(&y);
        rects.iter().find(holds).or(rects.first()).copied()
    })
    .flatten()
    .unwrap_or_default()
}

/// Nothing to do: the bundle's `LSUIElement` keeps the app out of the Dock.
pub fn after_flyout_show(_ww: &winit::window::Window) {}

pub fn before_settings_show(_ww: &winit::window::Window) {}

pub fn autostart(exe: &std::path::Path) -> AutoLaunch {
    AutoLaunchBuilder::new()
        .set_app_name("claude-usage-tray")
        .set_app_path(&exe.display().to_string()) // unquoted: the plist keeps it as one string
        .set_macos_launch_mode(MacOSLaunchMode::LaunchAgent)
        .build()
        .expect("auto-launch")
}

/// Style C on macOS is text next to the menu bar icon; the strip window never shows.
pub fn update_strip(s: &State) {
    thread_local!(static SHOWN: RefCell<String> = const { RefCell::new(String::new()) });
    if s.strip.window().is_visible() {
        let _ = s.strip.hide();
    }
    let text = match (&s.last, s.error) {
        _ if s.settings.style != settings::Style::Strip => String::new(),
        (Some((u, at)), e) if shows_numbers(e) => {
            display::menu_bar_text(u, e.map(|_| *at), Utc::now())
        }
        (None, None) => "Loading…".into(),
        _ => "Usage unavailable".into(), // the tooltip says why
    };
    SHOWN.with_borrow_mut(|shown| {
        if *shown == text {
            return;
        }
        crate::APP.with_borrow(|app| {
            if let Some((_, tray)) = app {
                tray.set_title((!text.is_empty()).then_some(&text));
                *shown = text.clone();
            }
        });
    });
}
