use crate::usage::{Usage, UsageError};
use chrono::{DateTime, Datelike, TimeZone, Utc};
use std::fmt::Display;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    Normal,
    Warn,
    High,
}

pub fn level(u: &Usage) -> Level {
    // Rounded like the number on the icon, so "70" is never drawn on a grey disc.
    let p = icon_percent(u.session.percent.max(u.weekly.percent));
    if p >= 90 {
        Level::High
    } else if p >= 70 {
        Level::Warn
    } else {
        Level::Normal
    }
}

pub fn icon_percent(p: f64) -> u8 {
    p.round().clamp(0.0, 100.0) as u8
}

pub fn reset_text<Tz: TimeZone>(at: Option<DateTime<Utc>>, now: DateTime<Utc>, tz: &Tz) -> String
where
    Tz::Offset: Display,
{
    let Some(at) = at else {
        return "reset time unknown".into();
    };
    let secs = (at - now).num_seconds();
    if secs <= 0 {
        "resetting now".into()
    } else if secs >= 24 * 3600 {
        let (at, today) = (at.with_timezone(tz), now.with_timezone(tz).weekday());
        // Same weekday but a day or more away means next week, not today.
        let next = if at.weekday() == today { "next " } else { "" };
        format!("{next}{}", at.format("%a %H:%M"))
    } else {
        let mins = (secs + 59) / 60; // round up so it never says 0m
        match (mins / 60, mins % 60) {
            (0, m) => format!("in {m}m"),
            (h, m) => format!("in {h}h {m}m"),
        }
    }
}

/// "resets in 2h 13m", "resets Mon 09:00", "resetting now" or "reset time unknown".
pub fn reset_phrase<Tz: TimeZone>(at: Option<DateTime<Utc>>, now: DateTime<Utc>, tz: &Tz) -> String
where
    Tz::Offset: Display,
{
    let t = reset_text(at, now, tz);
    if t.starts_with("reset") {
        t
    } else {
        format!("resets {t}")
    }
}

pub fn tooltip<Tz: TimeZone>(u: &Usage, now: DateTime<Utc>, tz: &Tz) -> String
where
    Tz::Offset: Display,
{
    let line = |name: &str, l: &crate::usage::Limit| {
        let t = reset_phrase(l.resets_at, now, tz);
        format!("{name} {}% · {t}", icon_percent(l.percent))
    };
    let mut out = format!(
        "{}\n{}",
        line("Session", &u.session),
        line("Weekly", &u.weekly)
    );
    for m in &u.models {
        out += &format!("\n{} {}%", m.name, icon_percent(m.limit.percent));
        if !same_reset(m.limit.resets_at, u.weekly.resets_at) {
            out += &format!(" · {}", reset_phrase(m.limit.resets_at, now, tz));
        }
    }
    out
}

/// True when both resets are unknown, or both known and under a minute apart.
pub fn same_reset(a: Option<DateTime<Utc>>, b: Option<DateTime<Utc>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => (a - b).num_seconds().abs() < 60,
        _ => false,
    }
}

pub fn updated_text(at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    match (now - at).num_minutes() {
        0 => "Updated just now".into(),
        m => format!("Updated {m} min ago"),
    }
}

/// Short age for the taskbar strip, which always shows how old its numbers are.
pub fn strip_age(at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    match (now - at).num_minutes() {
        0 => "just now".into(),
        m => format!("{m}m ago"),
    }
}

/// Time left until the session resets, two lines for the strip: "resets\n2h 13m"; empty when unknown or passed.
#[cfg(any(windows, test))]
pub fn strip_reset<Tz: TimeZone>(at: Option<DateTime<Utc>>, now: DateTime<Utc>, tz: &Tz) -> String
where
    Tz::Offset: Display,
{
    if at.is_some_and(|at| at > now) {
        let t = reset_text(at, now, tz);
        format!("resets\n{}", t.trim_start_matches("in "))
    } else {
        String::new()
    }
}

/// macOS menu bar text: both numbers, plus the age once the data is stale.
#[cfg(any(target_os = "macos", test))]
pub fn menu_bar_text(u: &Usage, stale_since: Option<DateTime<Utc>>, now: DateTime<Utc>) -> String {
    let base = format!(
        "{}% · {}%",
        icon_percent(u.session.percent),
        icon_percent(u.weekly.percent)
    );
    match stale_since {
        Some(at) => format!("{base} · {}", strip_age(at, now)),
        None => base,
    }
}

/// 5x7 dot-matrix glyphs (DESIGN.md), one string per row, top to bottom.
fn glyph(c: char) -> [&'static str; 7] {
    match c {
        '0' => [
            "01110", "10001", "10011", "10101", "11001", "10001", "01110",
        ],
        '1' => [
            "00100", "01100", "00100", "00100", "00100", "00100", "01110",
        ],
        '2' => [
            "01110", "10001", "00001", "00010", "00100", "01000", "11111",
        ],
        '3' => [
            "11111", "00010", "00100", "00010", "00001", "10001", "01110",
        ],
        '4' => [
            "00010", "00110", "01010", "10010", "11111", "00010", "00010",
        ],
        '5' => [
            "11111", "10000", "11110", "00001", "00001", "10001", "01110",
        ],
        '6' => [
            "00110", "01000", "10000", "11110", "10001", "10001", "01110",
        ],
        '7' => [
            "11111", "00001", "00010", "00100", "01000", "01000", "01000",
        ],
        '8' => [
            "01110", "10001", "10001", "01110", "10001", "10001", "01110",
        ],
        '9' => [
            "01110", "10001", "10001", "01111", "00001", "00010", "01100",
        ],
        _ => [
            "11001", "11010", "00010", "00100", "01000", "01011", "10011",
        ], // '%'
    }
}

/// Lit cells of "<percent>%" as dot-matrix digits, row by row, 7 rows,
/// one blank column between glyphs (so the width is cells.len() / 7).
pub fn numeral_cells(percent: u8) -> Vec<bool> {
    let text: Vec<char> = format!("{percent}%").chars().collect();
    let mut cells = Vec::new();
    for row in 0..7 {
        for (i, &c) in text.iter().enumerate() {
            if i > 0 {
                cells.push(false);
            }
            cells.extend(glyph(c)[row].bytes().map(|b| b == b'1'));
        }
    }
    cells
}

/// Notifications (title, text) for going from `prev` to `new`, both fresh readings;
/// no `prev` means the app just started. Near: a limit crosses the warn level, or is
/// already above it at start. Reset: a limit that was at or above it passed its
/// reset time and came back down.
pub fn alerts<Tz: TimeZone>(
    prev: Option<&Usage>,
    new: &Usage,
    s: &crate::settings::Settings,
    now: DateTime<Utc>,
    tz: &Tz,
) -> Vec<(String, String)>
where
    Tz::Offset: Display,
{
    let at = s.warn_percent as u8;
    let pairs = [
        ("Session", prev.map(|p| &p.session), &new.session),
        ("Weekly", prev.map(|p| &p.weekly), &new.weekly),
    ];
    let mut out = Vec::new();
    for (name, p, n) in pairs {
        let is = icon_percent(n.percent);
        let was = p.map_or(0, |p| icon_percent(p.percent)); // at start: counts as 0%
        if s.notify_near && was < at && is >= at {
            let mut reset = reset_phrase(n.resets_at, now, tz);
            reset[..1].make_ascii_uppercase(); // every phrase starts with "reset"
            out.push((format!("Claude {name} limit at {is}%"), reset));
        }
        let passed = p.and_then(|p| p.resets_at).is_some_and(|r| r <= now);
        if s.notify_reset && passed && was >= at && is < was {
            out.push((
                format!("Claude {name} limit reset"),
                format!("Now at {is}%"),
            ));
        }
    }
    out
}

/// `has_data` and `minutes_since` only matter for `Network`.
pub fn error_text(e: UsageError, has_data: bool, minutes_since: i64) -> String {
    match e {
        UsageError::NoCredentials => "Sign in to Claude Code to see usage".into(),
        UsageError::LoginExpired => "Open Claude Code to refresh your login".into(),
        UsageError::Network if has_data => {
            format!("Couldn't update — last updated {minutes_since} min ago")
        }
        UsageError::Network => "Couldn't reach Anthropic. Retrying in 5 min".into(),
        UsageError::RateLimited => "Rate limited — retrying in 15 min".into(),
        UsageError::BadFormat => "Usage format changed — app needs an update".into(),
    }
}

/// Why there are no numbers, short enough for the strip and the macOS menu bar.
pub fn short_error(e: UsageError) -> &'static str {
    match e {
        UsageError::NoCredentials => "Sign in to Claude Code",
        UsageError::LoginExpired => "Open Claude Code",
        UsageError::Network => "Can't reach Anthropic",
        UsageError::RateLimited => "Rate limited",
        UsageError::BadFormat => "App needs an update",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{Limit, ModelLimit, Usage, UsageError};
    use chrono::{Duration, TimeZone, Utc};

    fn u(s: f64, w: f64) -> Usage {
        Usage {
            session: Limit {
                percent: s,
                resets_at: None,
            },
            weekly: Limit {
                percent: w,
                resets_at: None,
            },
            models: vec![],
        }
    }
    fn now() -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 17, 12, 0, 0).unwrap()
    }

    #[test]
    fn level_uses_higher_limit() {
        assert_eq!(level(&u(10.0, 69.4)), Level::Normal);
        assert_eq!(level(&u(10.0, 70.0)), Level::Warn);
        assert_eq!(level(&u(89.4, 0.0)), Level::Warn);
        assert_eq!(level(&u(5.0, 90.0)), Level::High);
        // Colour follows the rounded number shown on the icon.
        assert_eq!(level(&u(69.5, 0.0)), Level::Warn);
        assert_eq!(level(&u(89.5, 0.0)), Level::High);
    }
    #[test]
    fn percent_rounds_and_clamps() {
        assert_eq!(icon_percent(41.6), 42);
        assert_eq!(icon_percent(100.4), 100);
        assert_eq!(icon_percent(-3.0), 0);
    }
    #[test]
    fn reset_text_relative_under_24h() {
        let at = |d| Some(now() + d);
        assert_eq!(
            reset_text(at(Duration::minutes(133)), now(), &Utc),
            "in 2h 13m"
        );
        assert_eq!(reset_text(at(Duration::minutes(45)), now(), &Utc), "in 45m");
        assert_eq!(reset_text(at(Duration::seconds(10)), now(), &Utc), "in 1m");
    }
    #[test]
    fn reset_text_weekday_after_24h() {
        let at = Utc.with_ymd_and_hms(2026, 11, 23, 9, 0, 0).unwrap();
        assert_eq!(reset_text(Some(at), now(), &Utc), "Mon 09:00");
        let exactly = now() + Duration::hours(24);
        assert_eq!(reset_text(Some(exactly), now(), &Utc), "Wed 12:00");
        // now is a Tuesday: next Tuesday's reset must not read like today's.
        let next_week = Utc.with_ymd_and_hms(2026, 11, 24, 9, 0, 0).unwrap();
        assert_eq!(reset_text(Some(next_week), now(), &Utc), "next Tue 09:00");
    }
    #[test]
    fn past_reset_says_resetting_now() {
        assert_eq!(
            reset_text(Some(now() - Duration::minutes(1)), now(), &Utc),
            "resetting now"
        );
        assert_eq!(reset_text(None, now(), &Utc), "reset time unknown");
    }
    #[test]
    fn tooltip_two_lines() {
        let mut x = u(42.0, 18.0);
        x.session.resets_at = Some(now() + Duration::minutes(133));
        x.weekly.resets_at = Some(Utc.with_ymd_and_hms(2026, 11, 23, 9, 0, 0).unwrap());
        assert_eq!(
            tooltip(&x, now(), &Utc),
            "Session 42% · resets in 2h 13m\nWeekly 18% · resets Mon 09:00"
        );
    }
    #[test]
    fn same_reset_ignores_seconds() {
        let t = Utc.with_ymd_and_hms(2026, 11, 19, 9, 0, 0).unwrap();
        assert!(same_reset(Some(t), Some(t + Duration::milliseconds(466))));
        assert!(same_reset(None, None));
        assert!(!same_reset(Some(t), None));
        assert!(!same_reset(Some(t), Some(t + Duration::hours(1))));
    }
    #[test]
    fn tooltip_adds_short_model_lines() {
        let wk = Utc.with_ymd_and_hms(2026, 11, 23, 9, 0, 0).unwrap();
        let mut x = u(42.0, 18.0);
        x.session.resets_at = Some(now() + Duration::minutes(133));
        x.weekly.resets_at = Some(wk);
        let m = |name: &str, p, at| ModelLimit {
            name: name.into(),
            limit: Limit {
                percent: p,
                resets_at: at,
            },
        };
        x.models = vec![
            m("Fable", 34.0, Some(wk)),
            m("Opus", 27.4, Some(wk)),
            m("Sonnet", 88.0, Some(wk + Duration::hours(1))),
        ];
        let tip = tooltip(&x, now(), &Utc);
        assert_eq!(
            tip,
            "Session 42% · resets in 2h 13m\nWeekly 18% · resets Mon 09:00\nFable 34%\nOpus 27%\nSonnet 88% · resets Mon 10:00"
        );
        assert!(tip.encode_utf16().count() < 128); // Windows cuts tooltips at 128
    }
    #[test]
    fn strip_age_minutes() {
        assert_eq!(strip_age(now(), now()), "just now");
        assert_eq!(strip_age(now() - Duration::minutes(7), now()), "7m ago");
    }

    #[test]
    fn strip_reset_time_left() {
        let in_2h = now() + Duration::minutes(133);
        assert_eq!(strip_reset(Some(in_2h), now(), &Utc), "resets\n2h 13m");
        let in_22m = now() + Duration::minutes(22);
        assert_eq!(strip_reset(Some(in_22m), now(), &Utc), "resets\n22m");
        assert_eq!(strip_reset(Some(now()), now(), &Utc), "");
        assert_eq!(strip_reset(None, now(), &Utc), "");
    }
    #[test]
    fn menu_bar_text_fresh_and_stale() {
        let u = u(42.0, 18.0);
        assert_eq!(menu_bar_text(&u, None, now()), "42% · 18%");
        assert_eq!(
            menu_bar_text(&u, Some(now() - Duration::minutes(12)), now()),
            "42% · 18% · 12m ago"
        );
    }
    #[test]
    fn numeral_cells_draw_digits_and_percent() {
        let c = numeral_cells(94);
        assert_eq!(c.len(), 7 * 17); // 3 glyphs of 5 + 2 gaps
        let row = |r: usize| -> String {
            c[r * 17..(r + 1) * 17]
                .iter()
                .map(|&b| if b { '1' } else { '0' })
                .collect()
        };
        assert_eq!(row(0), "01110 00010 11001".replace(' ', "0"));
        assert_eq!(row(6), "01100 00010 10011".replace(' ', "0"));
        assert_eq!(numeral_cells(100).len(), 7 * 23);
    }
    #[test]
    fn alert_when_crossing_warn_level_once() {
        let s = crate::settings::Settings::default(); // warn at 80
        let mut high = u(85.0, 10.0);
        high.session.resets_at = Some(now() + Duration::minutes(45));
        assert_eq!(
            alerts(Some(&u(70.0, 10.0)), &high, &s, now(), &Utc),
            vec![(
                "Claude Session limit at 85%".to_string(),
                "Resets in 45m".to_string()
            )]
        );
        assert!(alerts(Some(&high), &u(90.0, 10.0), &s, now(), &Utc).is_empty()); // already above
        let off = crate::settings::Settings {
            notify_near: false,
            ..s
        };
        assert!(alerts(Some(&u(70.0, 10.0)), &high, &off, now(), &Utc).is_empty());
        // App just started while already above: warn once; below: nothing.
        assert_eq!(alerts(None, &high, &s, now(), &Utc).len(), 1);
        assert!(alerts(None, &u(70.0, 10.0), &s, now(), &Utc).is_empty());
    }
    #[test]
    fn alert_when_high_limit_resets() {
        let s = crate::settings::Settings::default();
        let mut before = u(10.0, 95.0);
        before.weekly.resets_at = Some(now() - Duration::minutes(1));
        let after = u(10.0, 0.0);
        assert_eq!(
            alerts(Some(&before), &after, &s, now(), &Utc),
            vec![(
                "Claude Weekly limit reset".to_string(),
                "Now at 0%".to_string()
            )]
        );
        // Reset time passed but the server still reports the old number: wait.
        assert!(alerts(Some(&before), &before, &s, now(), &Utc).is_empty());
        // Was below the warn level: a routine reset, no notification.
        before.weekly.percent = 40.0;
        assert!(alerts(Some(&before), &after, &s, now(), &Utc).is_empty());
    }
    #[test]
    fn updated_text_minutes() {
        let at = |s| now() - Duration::seconds(s);
        assert_eq!(updated_text(at(20), now()), "Updated just now");
        assert_eq!(updated_text(at(61), now()), "Updated 1 min ago");
        assert_eq!(updated_text(at(720), now()), "Updated 12 min ago");
    }
    #[test]
    fn error_text_matches_spec() {
        use UsageError::*;
        assert_eq!(
            error_text(NoCredentials, false, 0),
            "Sign in to Claude Code to see usage"
        );
        assert_eq!(
            error_text(LoginExpired, true, 3),
            "Open Claude Code to refresh your login"
        );
        assert_eq!(
            error_text(Network, true, 12),
            "Couldn't update — last updated 12 min ago"
        );
        assert_eq!(
            error_text(Network, false, 0),
            "Couldn't reach Anthropic. Retrying in 5 min"
        );
        assert_eq!(
            error_text(RateLimited, true, 3),
            "Rate limited — retrying in 15 min"
        );
        assert_eq!(
            error_text(BadFormat, true, 3),
            "Usage format changed — app needs an update"
        );
    }
}
