use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Animation {
    Fade,
    Switch,
    Off,
}

/// What shows the usage: A tooltip only, B flyout on click, C strip over the taskbar.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    Tooltip,
    Flyout,
    Strip,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub animation: Animation,
    pub hold_seconds: u32,
    pub style: Style,
    pub notify_near: bool,
    pub warn_percent: u32,
    pub notify_reset: bool,
    /// Taskbar strip only: show the age and the time until reset (the age always shows when stale).
    pub strip_times: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            animation: Animation::Fade,
            hold_seconds: 3,
            style: Style::Flyout,
            notify_near: true,
            warn_percent: 80,
            notify_reset: true,
            strip_times: true,
        }
    }
}

/// Bad TOML (or an unknown value) gives defaults; `hold_seconds` is clamped to 1-30,
/// `warn_percent` to 50-99.
pub fn parse_settings(text: &str) -> Settings {
    let mut s: Settings = toml::from_str(text).unwrap_or_default();
    s.hold_seconds = s.hold_seconds.clamp(1, 30);
    s.warn_percent = s.warn_percent.clamp(50, 99);
    s
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_default()
        .join("claude-usage-tray")
}

pub fn load() -> Settings {
    std::fs::read_to_string(config_dir().join("settings.toml"))
        .map(|t| parse_settings(&t))
        .unwrap_or_default()
}

pub fn save(s: &Settings) -> std::io::Result<()> {
    std::fs::create_dir_all(config_dir())?;
    let text = toml::to_string(s).map_err(std::io::Error::other)?;
    std::fs::write(config_dir().join("settings.toml"), text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults() {
        assert_eq!(
            parse_settings(""),
            Settings {
                animation: Animation::Fade,
                hold_seconds: 3,
                style: Style::Flyout,
                notify_near: true,
                warn_percent: 80,
                notify_reset: true,
                strip_times: true,
            }
        );
    }
    #[test]
    fn reads_values() {
        assert_eq!(
            parse_settings("animation = \"off\"\nhold_seconds = 10\nstyle = \"strip\""),
            Settings {
                animation: Animation::Off,
                hold_seconds: 10,
                style: Style::Strip,
                ..Default::default()
            }
        );
    }
    #[test]
    fn clamps_hold() {
        assert_eq!(parse_settings("hold_seconds = 0").hold_seconds, 1);
        assert_eq!(parse_settings("hold_seconds = 99").hold_seconds, 30);
        assert_eq!(parse_settings("warn_percent = 10").warn_percent, 50);
        assert_eq!(parse_settings("warn_percent = 100").warn_percent, 99);
    }
    #[test]
    fn bad_input_gives_defaults() {
        assert_eq!(parse_settings("animation = \"spin\""), Settings::default());
        assert_eq!(parse_settings("{{garbage"), Settings::default());
    }
    #[test]
    fn round_trips() {
        let s = Settings {
            animation: Animation::Switch,
            hold_seconds: 7,
            style: Style::Tooltip,
            notify_near: false,
            warn_percent: 65,
            notify_reset: false,
            strip_times: false,
        };
        assert_eq!(parse_settings(&toml::to_string(&s).unwrap()), s);
    }
}
