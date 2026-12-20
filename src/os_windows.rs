//! Everything that talks to Win32. `os_macos.rs` has the same surface.

use crate::{State, display, settings, shows_numbers};
use auto_launch::{AutoLaunch, AutoLaunchBuilder, WindowsEnableMode};
use chrono::Utc;
use slint::ComponentHandle;
use slint::winit_030::winit;

pub const AUTOSTART_LABEL: &str = "Start with Windows";
pub const STRIP_LABEL: &str = "Strip on taskbar";
pub const REFRESH_GLYPH: &str = "\u{E72C}"; // refresh arrow
pub const GLYPH_FONT: &str = "Segoe Fluent Icons"; // built into Windows 11
pub const ICON_FONT: &str = r"C:\Windows\Fonts\segoeuib.ttf";
pub const ICON_SCALE: f32 = 1.0;

/// Notification sender id; Windows shows "Claude usage" as the sender name.
const APP_ID: &str = "linardcreative.ClaudeUsageTray";

/// False when another copy already runs.
pub fn single_instance() -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    // The mutex handle stays open until the process exits.
    unsafe {
        CreateMutexW(
            std::ptr::null(),
            0,
            windows_sys::w!("Local\\claude-usage-tray"),
        );
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}

/// Shows a modern Windows notification. Unlike tray balloons, Windows keeps it in the
/// notification center when Do Not Disturb is on instead of dropping it.
pub fn notify(title: &str, text: &str) {
    let toast = tauri_winrt_notification::Toast::new(APP_ID);
    let _ = toast.title(title).text1(text).show();
}

/// Registers the sender name; Windows drops notifications from an unpackaged app without it.
pub fn prepare_notifications() {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key = wide(&format!("Software\\Classes\\AppUserModelId\\{APP_ID}"));
    let (field, name) = (wide("DisplayName"), wide("Claude usage"));
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            field.as_ptr(),
            REG_SZ,
            name.as_ptr().cast(),
            (name.len() * 2) as u32,
        )
    };
}

/// Windows "Animation effects" setting; off means no sweep when the flyout opens.
pub fn animations_on() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut on = 1i32;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    on != 0
}

/// Work area (screen minus taskbar) of the monitor at `x, y`, as [left, top, right, bottom].
pub fn work_area(_w: &slint::Window, x: i32, y: i32) -> [i32; 4] {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetMonitorInfoW(
            MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST),
            &mut info,
        )
    };
    let r = info.rcWork;
    [r.left, r.top, r.right, r.bottom]
}

pub fn after_flyout_show(ww: &winit::window::Window) {
    use winit::platform::windows::WindowExtWindows;
    // After show: the shell adds a taskbar button on showing, this removes it again.
    ww.set_skip_taskbar(true);
}

pub fn before_settings_show(ww: &winit::window::Window) {
    use winit::platform::windows::{IconExtWindows, WindowExtWindows};
    use winit::window::Icon;
    // Icon 1 is the one build.rs embeds; the taskbar uses the big one, the title bar the small.
    ww.set_window_icon(Icon::from_resource(1, None).ok());
    ww.set_taskbar_icon(Icon::from_resource(1, None).ok());
}

/// Runs Claude Code's own sign-in in a new terminal window, which closes when it ends.
/// Returns a function that waits for that.
pub fn open_sign_in(claude: std::path::PathBuf) -> std::io::Result<impl FnOnce() + Send> {
    use std::os::windows::process::CommandExt;
    let mut child = std::process::Command::new(claude)
        .args(["auth", "login"])
        .current_dir(std::env::temp_dir())
        .creation_flags(0x10) // CREATE_NEW_CONSOLE
        .spawn()?;
    Ok(move || drop(child.wait()))
}

pub fn autostart(exe: &std::path::Path) -> AutoLaunch {
    AutoLaunchBuilder::new()
        .set_app_name("claude-usage-tray")
        .set_app_path(&format!("\"{}\"", exe.display())) // quoted: the Run key splits on spaces
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser) // no admin rights needed
        .build()
        .expect("auto-launch")
}

/// Shows, fills and places the strip in style C; hides it otherwise.
pub fn update_strip(s: &State) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::Shell::SHQueryUserNotificationState;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, FindWindowW, GWL_EXSTYLE, GWLP_HWNDPARENT, GetWindowLongPtrW, GetWindowRect,
        HWND_TOPMOST, IsIconic, IsWindowVisible, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
        SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, ShowWindow, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };
    let w = s.strip.window();
    let null = std::ptr::null();
    let (mut bar, mut tray, mut busy) = (RECT::default(), RECT::default(), 0);
    let taskbar = unsafe {
        SHQueryUserNotificationState(&mut busy);
        FindWindowW(windows_sys::w!("Shell_TrayWnd"), null)
    };
    // 2-4: a full-screen app, game or presentation is in front, where the taskbar hides too.
    let hidden = s.settings.style != settings::Style::Strip
        || (2..=4).contains(&busy)
        || taskbar.is_null()
        || unsafe { GetWindowRect(taskbar, &mut bar) } == 0;
    if hidden {
        let _ = w.hide();
        return;
    }
    let message = match (&s.last, s.error) {
        (Some((u, at)), e) if shows_numbers(e) => {
            s.strip
                .set_session_percent(display::icon_percent(u.session.percent).into());
            s.strip
                .set_weekly_percent(display::icon_percent(u.weekly.percent).into());
            let age = display::strip_age(*at, Utc::now()).replace(' ', "\n"); // "2m\nago"
            s.strip.set_age(age.into());
            let reset = display::strip_reset(u.session.resets_at, Utc::now(), &chrono::Local);
            s.strip.set_reset(reset.into());
            // Old numbers always show their age, even with the times turned off.
            s.strip
                .set_show_times(s.settings.strip_times || s.error.is_some());
            s.strip.set_motion(animations_on());
            ""
        }
        (_, e) => e.map_or("Loading…", display::short_error),
    };
    s.strip.set_message(message.into());
    s.strip.set_stale(s.error.is_some());
    if !w.is_visible() {
        let _ = s.strip.show();
    }
    let size = w.size();
    unsafe {
        let strip = FindWindowW(null, windows_sys::w!("Claude usage strip"));
        // A tool window never gets a taskbar or Alt-Tab button. winit's skip_taskbar doesn't
        // stick, and winit resets this style when it shows the window, so check every tick.
        let ex = GetWindowLongPtrW(strip, GWL_EXSTYLE);
        if !strip.is_null() && ex & WS_EX_TOOLWINDOW as isize == 0 {
            ShowWindow(strip, SW_HIDE); // the taskbar only rereads the style on show
            let ex = (ex | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize);
            SetWindowLongPtrW(strip, GWL_EXSTYLE, ex);
            ShowWindow(strip, SW_SHOWNOACTIVATE);
        }
        // Owned by the taskbar, so Win+D (show desktop) leaves it alone. Checked every tick
        // because restarting Explorer makes a new taskbar window.
        if !strip.is_null() && GetWindowLongPtrW(strip, GWLP_HWNDPARENT) != taskbar as isize {
            SetWindowLongPtrW(strip, GWLP_HWNDPARENT, taskbar as isize);
        }
        // Windows can hide or minimize it behind Slint's back (Slint still says visible).
        if !strip.is_null() && (IsWindowVisible(strip) == 0 || IsIconic(strip) != 0) {
            ShowWindow(strip, SW_SHOWNOACTIVATE);
        }
        let notify = FindWindowExW(
            taskbar,
            std::ptr::null_mut(),
            windows_sys::w!("TrayNotifyWnd"),
            null,
        );
        // shortcut: guesses the tray width if Windows renames this window, look it up another way then
        if notify.is_null() || GetWindowRect(notify, &mut tray) == 0 {
            tray.left = bar.right - 400;
        }
        let (x, y) = strip_position(
            [bar.left, bar.top, bar.right, bar.bottom],
            tray.left,
            (size.width as i32, size.height as i32),
        );
        // Every tick: clicking the taskbar lifts it above other always-on-top windows.
        SetWindowPos(strip, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Top-left for the strip: just left of the tray area, centered in the taskbar's height.
fn strip_position(taskbar: [i32; 4], tray_left: i32, size: (i32, i32)) -> (i32, i32) {
    let [left, top, _, bottom] = taskbar;
    let x = (tray_left - size.0).max(left);
    (x, top + (bottom - top - size.1) / 2)
}

#[cfg(test)]
mod tests {
    use super::strip_position;

    #[test]
    fn strip_sits_left_of_tray_centered_in_taskbar() {
        let bar = [0, 1032, 1920, 1080];
        assert_eq!(strip_position(bar, 1600, (240, 28)), (1360, 1042));
        assert_eq!(strip_position(bar, 100, (240, 28)), (0, 1042)); // never off the left edge
    }
}
