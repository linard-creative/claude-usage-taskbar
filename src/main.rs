#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod display;
mod icon;
#[cfg_attr(windows, path = "os_windows.rs")]
#[cfg_attr(target_os = "macos", path = "os_macos.rs")]
mod os;
mod settings;
mod usage;

slint::include_modules!();

use auto_launch::AutoLaunch;
use chrono::{DateTime, Local, Utc};
use os::{animations_on, notify, update_strip};
use slint::winit_030::{EventResult, WinitWindowAccessor, winit};
use slint::{ComponentHandle, ModelRc, PhysicalPosition, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use usage::{Usage, UsageError};

struct State {
    last: Option<(Usage, DateTime<Utc>)>,
    error: Option<UsageError>,
    settings: settings::Settings,
    flyout: Flyout,
    strip: Strip,
    settings_window: SettingsWindow,
    logo: Vec<u8>,
    autostart: (AutoLaunch, CheckMenuItem),
    refresh: MenuItem,
}

/// Why the poll thread should update now instead of waiting.
#[derive(PartialEq)]
enum Wake {
    Refresh,
    SignInDone, // skips the Refresh cooldown
}

/// A manual Refresh is allowed again 15 min after the last one, so it can't be spammed.
const REFRESH_COOLDOWN: Duration = Duration::from_secs(15 * 60);

/// Whole minutes (rounded up) until a manual Refresh is allowed again; 0 means now.
fn refresh_wait_mins(last: Option<SystemTime>, now: SystemTime) -> u64 {
    // A clock set back counts as the cooldown having passed.
    let since = last.map_or(REFRESH_COOLDOWN, |t| {
        now.duration_since(t).unwrap_or(REFRESH_COOLDOWN)
    });
    REFRESH_COOLDOWN
        .saturating_sub(since)
        .as_secs()
        .div_ceil(60)
}

/// Time for the next automatic update? Being further away than `every` means the clock was set back.
fn poll_due(due: SystemTime, every: Duration, now: SystemTime) -> bool {
    now >= due || due > now + every
}

/// Disables the Refresh menu item and flyout button and shows the minutes left.
fn set_refresh_wait(s: &State, mins: u64) {
    s.refresh.set_enabled(mins == 0);
    if mins == 0 {
        s.refresh.set_text("Refresh");
        s.flyout.set_refresh_wait("".into());
    } else {
        s.refresh.set_text(format!("Refresh (in {mins} min)"));
        s.flyout
            .set_refresh_wait(format!("Refresh in {mins} min").into());
    }
}

thread_local! {
    // Lives on the event-loop (main) thread, where closures posted from other threads reach it.
    static APP: RefCell<Option<(Rc<RefCell<State>>, TrayIcon)>> = const { RefCell::new(None) };
    static ANIM: Timer = Timer::default();
    static STRIP: Timer = Timer::default();
    static FLYOUT_CLOSED_AT: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Runs `f` on the event-loop thread with the app state and tray icon.
fn on_main(f: impl FnOnce(&Rc<RefCell<State>>, &TrayIcon) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        APP.with_borrow(|app| {
            if let Some((state, tray)) = app {
                f(state, tray)
            }
        })
    });
}

fn apply_result(state: &Rc<RefCell<State>>, tray: &TrayIcon, result: Result<Usage, UsageError>) {
    let now = Utc::now();
    let mut s = state.borrow_mut();
    let mut alerts = Vec::new();
    let tip = match result {
        Ok(u) => {
            // Only on a fresh reading, so failed or stale data never notifies.
            let prev = s.last.as_ref().map(|(p, _)| p);
            alerts = display::alerts(prev, &u, &s.settings, now, &Local);
            let tip = display::tooltip(&u, now, &Local);
            s.last = Some((u, now));
            s.error = None;
            tip
        }
        Err(e) => {
            s.error = Some(e);
            let mins = s
                .last
                .as_ref()
                .map_or(0, |(_, at)| (now - *at).num_minutes());
            display::error_text(e, s.last.is_some(), mins)
        }
    };
    if s.flyout.window().is_visible() {
        fill_flyout(&s);
    }
    update_strip(&s);
    drop(s);
    let _ = tray.set_tooltip(Some(tip));
    for (title, text) in alerts {
        notify(&title, &text);
    }
    restart_animation(state, tray);
}

/// Numbers (stale when there is an error) show only for no error, Network, or RateLimited.
fn shows_numbers(error: Option<UsageError>) -> bool {
    matches!(
        error,
        None | Some(UsageError::Network | UsageError::RateLimited)
    )
}

fn restart_animation(state: &Rc<RefCell<State>>, tray: &TrayIcon) {
    let s = state.borrow();
    let frames = match (&s.last, s.error) {
        (None, None) => vec![(s.logo.clone(), Duration::ZERO)], // before the first poll
        (Some((u, _)), e) if shows_numbers(e) => {
            let pct = display::icon_percent(u.session.percent);
            let number = icon::number_frame(pct, display::level(u), s.error.is_some());
            icon::cycle(&number, &s.logo, &s.settings)
        }
        _ => vec![(icon::error_frame(), Duration::ZERO)],
    };
    let frames: Vec<(Icon, Duration)> = frames
        .into_iter()
        .map(|(rgba, d)| {
            let icon = Icon::from_rgba(rgba, icon::SIZE, icon::SIZE).expect("SIZE x SIZE RGBA");
            (icon, d)
        })
        .collect();
    show_frame(tray, Rc::new(frames), 0);
}

/// Shows frame `i`, then schedules the next one after its duration.
fn show_frame(tray: &TrayIcon, frames: Rc<Vec<(Icon, Duration)>>, i: usize) {
    let (icon, wait) = &frames[i];
    let _ = tray.set_icon(Some(icon.clone()));
    if frames.len() == 1 {
        return ANIM.with(Timer::stop);
    }
    let (wait, next) = (*wait, (i + 1) % frames.len());
    ANIM.with(|t| {
        t.start(TimerMode::SingleShot, wait, move || {
            // Looked up rather than captured so dropping APP really removes the icon.
            APP.with_borrow(|app| {
                if let Some((_, tray)) = app {
                    show_frame(tray, frames.clone(), next)
                }
            })
        })
    });
}

/// Copies `State` into the flyout. Numbers show only where the icon shows them too.
fn fill_flyout(s: &State) {
    let (f, now) = (&s.flyout, Utc::now());
    let reset = |l: &usage::Limit| {
        let mut t = display::reset_phrase(l.resets_at, now, &Local);
        t[..1].make_ascii_uppercase(); // every phrase starts with "reset"
        t.into()
    };
    let mins = s
        .last
        .as_ref()
        .map_or(0, |(_, at)| (now - *at).num_minutes());
    let message = match (s.error, &s.last) {
        (Some(e), _) => display::error_text(e, s.last.is_some(), mins),
        (None, None) => "Loading…".into(),
        (None, Some(_)) => String::new(),
    };
    f.set_message(message.into());
    f.set_signed_out(s.error == Some(UsageError::NoCredentials));
    match (&s.last, s.error) {
        (Some((u, at)), e) if shows_numbers(e) => {
            let (sp, wp) = (
                display::icon_percent(u.session.percent),
                display::icon_percent(u.weekly.percent),
            );
            f.set_session_percent(sp.into());
            f.set_session_digits(VecModel::from_slice(&display::numeral_cells(sp)));
            f.set_session_reset(reset(&u.session));
            f.set_weekly_percent(wp.into());
            f.set_weekly_digits(VecModel::from_slice(&display::numeral_cells(wp)));
            f.set_weekly_reset(reset(&u.weekly));
            let rows: Vec<ModelRow> = u
                .models
                .iter()
                .map(|m| ModelRow {
                    label: format!("Weekly, {}", m.name).into(),
                    percent: display::icon_percent(m.limit.percent).into(),
                    reset: if display::same_reset(m.limit.resets_at, u.weekly.resets_at) {
                        "".into()
                    } else {
                        reset(&m.limit)
                    },
                })
                .collect();
            f.set_models(ModelRc::new(VecModel::from(rows)));
            f.set_updated(display::updated_text(*at, now).into());
            f.set_stale(s.error.is_some());
        }
        _ => f.set_updated("".into()), // an empty "updated" hides the numbers
    }
}

fn toggle_flyout(s: &State, icon: tray_icon::Rect) {
    let w = s.flyout.window();
    // Pressing on the tray takes focus first, which has already closed an open flyout.
    let just_closed = FLYOUT_CLOSED_AT
        .get()
        .is_some_and(|t| t.elapsed() < Duration::from_millis(300));
    if w.is_visible() || just_closed {
        s.flyout.set_shown(false);
        let _ = w.hide();
        return;
    }
    fill_flyout(s);
    s.flyout.set_sweep(animations_on());
    let _ = s.flyout.show(); // sizes the window, so size() below is right
    let size = w.size();
    let center_x = (icon.position.x + f64::from(icon.size.width) / 2.0) as i32;
    let top = icon.position.y as i32;
    let bottom = top + icon.size.height as i32;
    let (x, y) = flyout_position(
        [
            icon.position.x as i32,
            top,
            icon.position.x as i32 + icon.size.width as i32,
            bottom,
        ],
        (size.width as i32, size.height as i32),
        (8.0 * w.scale_factor()).round() as i32,
        os::work_area(w, center_x, top),
    );
    w.set_position(PhysicalPosition::new(x, y));
    w.with_winit_window(|ww| {
        os::after_flyout_show(ww);
        ww.focus_window(); // focus is what lets focus loss close it
    });
    s.flyout.set_shown(true); // after show, so the bars light up where you can see them
}

fn show_settings(s: &State) {
    let w = &s.settings_window;
    let _ = w.show();
    w.window().with_winit_window(|ww| {
        os::before_settings_show(ww);
        ww.set_minimized(false);
        ww.focus_window();
    });
}

/// Reads the settings window into `State`, saves, and applies the new animation at once.
fn settings_changed(state: &Rc<RefCell<State>>, tray: &TrayIcon) {
    let mut s = state.borrow_mut();
    let w = &s.settings_window;
    let new = settings::Settings {
        animation: match w.get_animation_index() {
            1 => settings::Animation::Switch,
            2 => settings::Animation::Off,
            _ => settings::Animation::Fade,
        },
        hold_seconds: w.get_hold_seconds().clamp(1, 30) as u32,
        style: match w.get_style_index() {
            0 => settings::Style::Tooltip,
            2 => settings::Style::Strip,
            _ => settings::Style::Flyout,
        },
        notify_near: w.get_notify_near(),
        warn_percent: w.get_warn_percent().clamp(50, 99) as u32,
        notify_reset: w.get_notify_reset(),
        strip_times: w.get_strip_times(),
    };
    // A failed save keeps the new settings for this run and says so under the controls.
    let error = match settings::save(&new) {
        Ok(()) => String::new(),
        Err(e) => format!("Couldn't save settings: {e}"),
    };
    w.set_error(error.into());
    s.settings = new;
    if new.style == settings::Style::Tooltip {
        let _ = s.flyout.window().hide();
    }
    update_strip(&s);
    drop(s);
    restart_animation(state, tray);
}

/// Turns start-at-login on or off, then shows what the system really says
/// in both the tray menu and the settings switch.
fn set_autostart(s: &State, on: bool) {
    let (auto, item) = &s.autostart;
    let _ = if on { auto.enable() } else { auto.disable() };
    let real = auto.is_enabled().unwrap_or(false);
    item.set_checked(real);
    s.settings_window.set_start_with_windows(real);
}

/// Top-left for a flyout whose right edge sits at the icon's center, `gap` above the icon
/// (below it when the icon is in the top half of `work`), kept inside `work`.
/// `icon` and `work` are [left, top, right, bottom].
fn flyout_position(icon: [i32; 4], size: (i32, i32), gap: i32, work: [i32; 4]) -> (i32, i32) {
    let [left, top, right, bottom] = work;
    let center_x = (icon[0] + icon[2]) / 2;
    let x = (center_x - size.0).min(right - size.0).max(left);
    let y = if icon[1] >= (top + bottom) / 2 {
        icon[1] - gap - size.1
    } else {
        icon[3] + gap
    };
    (x, y.min(bottom - size.1).max(top))
}

fn main() {
    // Release has no console, so panics would vanish; keep a trace next to the settings.
    let default_hook = std::panic::take_hook(); // still prints to the console in debug runs
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let dir = settings::config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("crash.log"))
        {
            let _ = writeln!(f, "{} {info}", Utc::now().to_rfc3339());
        }
        default_hook(info);
    }));
    if !os::single_instance() {
        return;
    }

    os::prepare_notifications();

    // Set up the backend now so the poll thread can post to the event loop straight away.
    slint::BackendSelector::new()
        .select()
        .expect("Slint backend");

    let exe = std::env::current_exe().expect("own exe path");
    let auto = os::autostart(&exe);

    let refresh = MenuItem::new("Refresh", true, None);
    let open_settings = MenuItem::new("Settings…", true, None);
    let autostart = CheckMenuItem::new(
        os::AUTOSTART_LABEL,
        true,
        auto.is_enabled().unwrap_or(false),
        None,
    );
    let quit = MenuItem::new("Quit", true, None);
    let autostart_id = autostart.id().clone(); // the items themselves move into State
    let refresh_id = refresh.id().clone();
    let menu = Menu::with_items(&[&refresh, &open_settings, &autostart, &quit]).expect("tray menu");
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false) // left click opens the flyout (styles B and C)
        .build()
        .expect("tray icon");

    let (refresh_tx, refresh_rx) = mpsc::channel::<Wake>();
    let flyout = Flyout::new().expect("flyout window");
    let tx = refresh_tx.clone();
    flyout.on_refresh(move || {
        let _ = tx.send(Wake::Refresh);
    });
    let (fw, tx) = (flyout.as_weak(), refresh_tx.clone());
    flyout.on_sign_in(move || {
        let f = fw.unwrap();
        match os::open_sign_in(usage::claude_exe()) {
            Ok(wait) => {
                f.set_shown(false);
                let _ = f.hide(); // also stops a double click from opening two terminals
                let tx = tx.clone();
                std::thread::spawn(move || {
                    wait();
                    let _ = tx.send(Wake::SignInDone);
                });
            }
            Err(_) => f.set_message("Couldn't start Claude Code. Is it installed?".into()),
        }
    });
    flyout.set_refresh_glyph(os::REFRESH_GLYPH.into());
    flyout.set_glyph_font(os::GLYPH_FONT.into());
    let fw = flyout.as_weak();
    flyout.window().on_winit_window_event(move |w, e| {
        use winit::event::WindowEvent;
        use winit::keyboard::{Key, NamedKey};
        let lost_focus = matches!(e, WindowEvent::Focused(false));
        let esc = matches!(e, WindowEvent::KeyboardInput { event, .. }
            if event.state.is_pressed() && event.logical_key == Key::Named(NamedKey::Escape));
        if lost_focus {
            FLYOUT_CLOSED_AT.set(Some(Instant::now()));
        }
        if lost_focus || esc {
            if let Some(f) = fw.upgrade() {
                f.set_shown(false); // so the bars light up again on the next open
            }
            let _ = w.hide();
        }
        EventResult::Propagate
    });

    let settings = settings::load();
    let settings_window = SettingsWindow::new().expect("settings window");
    settings_window.set_autostart_label(os::AUTOSTART_LABEL.into());
    settings_window.set_strip_label(os::STRIP_LABEL.into());
    settings_window.set_animation_index(settings.animation as i32); // same order as the ComboBox
    settings_window.set_hold_seconds(settings.hold_seconds as i32);
    settings_window.set_style_index(settings.style as i32); // same order as the ComboBox
    settings_window.set_notify_near(settings.notify_near);
    settings_window.set_warn_percent(settings.warn_percent as i32);
    settings_window.set_notify_reset(settings.notify_reset);
    settings_window.set_strip_times(settings.strip_times);
    settings_window.on_changed(|| on_main(settings_changed));
    settings_window.set_start_with_windows(auto.is_enabled().unwrap_or(false));
    let sw = settings_window.as_weak();
    settings_window.on_start_with_windows_toggled(move || {
        let on = sw.unwrap().get_start_with_windows(); // the switch has already flipped
        on_main(move |state, _| set_autostart(&state.borrow(), on));
    });

    let strip = Strip::new().expect("strip window");
    let sw = strip.as_weak();
    strip.on_clicked(move || {
        let w = sw.unwrap();
        let (pos, size) = (w.window().position(), w.window().size());
        // The strip stands in for the tray icon, so the flyout opens above it the same way.
        let rect = tray_icon::Rect {
            position: tray_icon::dpi::PhysicalPosition::new(pos.x.into(), pos.y.into()),
            size: tray_icon::dpi::PhysicalSize::new(size.width, size.height),
        };
        on_main(move |state, _| toggle_flyout(&state.borrow(), rect));
    });

    let state = Rc::new(RefCell::new(State {
        last: None,
        error: None,
        settings,
        flyout,
        strip,
        settings_window,
        logo: icon::logo_frame(Some(&settings::config_dir().join("logo.png"))),
        autostart: (auto, autostart),
        refresh,
    }));
    restart_animation(&state, &tray);
    update_strip(&state.borrow());
    APP.set(Some((state, tray)));
    // Keeps the strip on top of the taskbar, in place, and its "ago" text current.
    STRIP.with(|t| {
        t.start(TimerMode::Repeated, Duration::from_millis(500), || {
            APP.with_borrow(|app| {
                if let Some((state, _)) = app {
                    update_strip(&state.borrow())
                }
            })
        })
    });

    std::thread::spawn(move || {
        let mut last_manual = None; // when the last manual Refresh ran
        let mut shown_wait = 0; // the minutes left the UI shows now
        loop {
            let result = usage::fetch_usage();
            let mins = if result == Err(UsageError::RateLimited) {
                15
            } else {
                5
            };
            on_main(move |state, tray| apply_result(state, tray, result));
            // Short steps against the wall clock: one long wait stalls while the PC sleeps.
            let every = Duration::from_secs(mins * 60);
            let due = SystemTime::now() + every;
            loop {
                let msg = refresh_rx.recv_timeout(Duration::from_secs(30));
                let now = SystemTime::now();
                let wait = refresh_wait_mins(last_manual, now);
                if wait != shown_wait {
                    shown_wait = wait;
                    on_main(move |state, _| set_refresh_wait(&state.borrow(), wait));
                }
                match msg {
                    Ok(Wake::Refresh) if wait > 0 => {} // still cooling down
                    Ok(wake) => {
                        if wake == Wake::Refresh {
                            last_manual = Some(now);
                            shown_wait = refresh_wait_mins(last_manual, now);
                            on_main(move |state, _| set_refresh_wait(&state.borrow(), shown_wait));
                        }
                        usage::manual_refresh();
                        break;
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) if poll_due(due, every, now) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                }
            }
            while refresh_rx.try_recv().is_ok() {} // several clicks, one poll
        }
    });

    let quit_id = quit.id().clone();
    let settings_id = open_settings.id().clone();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        // Refresh and Quit are thread-safe; windows and menu items live on the event loop.
        if e.id == refresh_id {
            let _ = refresh_tx.send(Wake::Refresh);
        } else if e.id == quit_id {
            let _ = slint::quit_event_loop();
        } else if e.id == settings_id {
            on_main(|state, _| show_settings(&state.borrow()));
        } else if e.id == autostart_id {
            on_main(|state, _| {
                let s = state.borrow();
                let on = !s.autostart.0.is_enabled().unwrap_or(false);
                set_autostart(&s, on);
            });
        }
    }));

    TrayIconEvent::set_event_handler(Some(|e| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            rect,
            ..
        } = e
        {
            on_main(move |state, _| {
                let s = state.borrow();
                if s.settings.style != settings::Style::Tooltip {
                    toggle_flyout(&s, rect)
                }
            });
        }
    }));

    slint::run_event_loop_until_quit().expect("event loop");
    APP.take(); // drops the tray icon so it leaves the tray at once
}

#[cfg(test)]
mod tests {
    use super::{flyout_position, poll_due, refresh_wait_mins, shows_numbers};
    use crate::usage::UsageError::*;
    use std::time::{Duration, SystemTime};
    const WORK: [i32; 4] = [0, 0, 1920, 1032]; // 1080p, 48 px taskbar at the bottom

    #[test]
    fn refresh_waits_15_min_after_a_manual_one() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let after = |s| refresh_wait_mins(Some(t), t + Duration::from_secs(s));
        assert_eq!(refresh_wait_mins(None, t), 0);
        assert_eq!(after(0), 15);
        assert_eq!(after(61), 14); // 13 min 59 s left rounds up
        assert_eq!(after(14 * 60 + 59), 1);
        assert_eq!(after(15 * 60), 0);
        assert_eq!(refresh_wait_mins(Some(t), t - Duration::from_secs(60)), 0); // clock set back
    }

    #[test]
    fn polls_when_due_or_clock_set_back() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let every = Duration::from_secs(300);
        assert!(!poll_due(t + every, every, t));
        assert!(poll_due(t + every, every, t + every));
        assert!(poll_due(t + every, every, t - Duration::from_secs(7200))); // clock set back
    }

    #[test]
    fn numbers_shown_only_for_no_error_network_rate_limit() {
        assert!(shows_numbers(None));
        assert!(shows_numbers(Some(Network)));
        assert!(shows_numbers(Some(RateLimited)));
        assert!(!shows_numbers(Some(NoCredentials)));
        assert!(!shows_numbers(Some(LoginExpired)));
        assert!(!shows_numbers(Some(BadFormat)));
    }
    #[test]
    fn flyout_sits_above_icon_center() {
        assert_eq!(
            flyout_position([1684, 1040, 1716, 1072], (280, 300), 8, WORK),
            (1420, 732)
        );
    }
    #[test]
    fn flyout_clamped_into_work_area() {
        // Icon at the far right with the taskbar on top: pushed left and below the taskbar.
        let top_bar = [0, 48, 1920, 1080];
        assert_eq!(
            flyout_position([1900, 10, 1920, 40], (280, 300), 8, top_bar),
            (1630, 48)
        );
        // Taskbar on the left: pushed right of it.
        let left_bar = [48, 0, 1920, 1080];
        assert_eq!(
            flyout_position([8, 900, 40, 932], (280, 300), 8, left_bar),
            (48, 592)
        );
    }
    #[test]
    fn flyout_opens_below_menu_bar_icon() {
        let mac = [0, 0, 2880, 1800]; // monitor bounds, menu bar at the top
        assert_eq!(
            flyout_position([2500, 0, 2540, 48], (280, 300), 8, mac),
            (2240, 56)
        );
    }
}
