use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Limit {
    #[serde(rename = "utilization")]
    pub percent: f64,
    pub resets_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Usage {
    #[serde(rename = "five_hour")]
    pub session: Limit,
    #[serde(rename = "seven_day")]
    pub weekly: Limit,
    #[serde(rename = "limits", default, deserialize_with = "model_limits")]
    pub models: Vec<ModelLimit>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelLimit {
    pub name: String,
    pub limit: Limit,
}

/// Per-model weekly limits; anything unexpected is skipped, never an error.
fn model_limits<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<ModelLimit>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    let items = v.as_array().map(Vec::as_slice).unwrap_or_default();
    Ok(items
        .iter()
        .filter(|l| l["kind"] == "weekly_scoped")
        .filter_map(|l| {
            Some(ModelLimit {
                name: l["scope"]["model"]["display_name"].as_str()?.to_string(),
                limit: Limit {
                    percent: l["percent"].as_f64()?,
                    resets_at: l["resets_at"].as_str().and_then(|s| s.parse().ok()),
                },
            })
        })
        .collect())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UsageError {
    NoCredentials,
    LoginExpired,
    RateLimited,
    Network,
    BadFormat,
}

pub fn parse_usage(json: &str) -> Result<Usage, UsageError> {
    serde_json::from_str(json).map_err(|_| UsageError::BadFormat)
}

#[derive(Deserialize)]
struct Credentials {
    #[serde(rename = "claudeAiOauth")]
    oauth: Oauth,
}

#[derive(Deserialize)]
struct Oauth {
    #[serde(rename = "accessToken")]
    token: String,
    #[serde(rename = "expiresAt")]
    expires_at: i64,
}

pub fn parse_token(text: &str, now_ms: i64) -> Result<String, UsageError> {
    let c: Credentials = serde_json::from_str(text).map_err(|_| UsageError::NoCredentials)?;
    // A login that ended for good is left blank; Claude Code can't renew that, only a new sign-in can.
    if c.oauth.token.is_empty() {
        return Err(UsageError::NoCredentials);
    }
    if c.oauth.expires_at <= now_ms {
        return Err(UsageError::LoginExpired);
    }
    Ok(c.oauth.token)
}

pub fn read_token(path: &Path, now_ms: i64) -> Result<String, UsageError> {
    let text = std::fs::read_to_string(path).map_err(|_| UsageError::NoCredentials)?;
    parse_token(&text, now_ms)
}

/// First usable token; an expired login is a better answer than "no login".
pub fn best_token(
    tries: impl IntoIterator<Item = Result<String, UsageError>>,
) -> Result<String, UsageError> {
    let mut err = UsageError::NoCredentials;
    for t in tries {
        match t {
            Ok(token) => return Ok(token),
            Err(UsageError::LoginExpired) => err = UsageError::LoginExpired,
            Err(_) => {}
        }
    }
    Err(err)
}

/// Set when the user denied the Keychain prompt; cleared when they ask to try again.
static KEYCHAIN_DENIED: AtomicBool = AtomicBool::new(false);

/// When the app last asked Claude Code to renew the login (ms since 1970).
static LAST_RENEW_MS: AtomicI64 = AtomicI64::new(0);

/// A manual Refresh may ask for the Keychain again and renew the login again.
pub fn manual_refresh() {
    KEYCHAIN_DENIED.store(false, Ordering::Relaxed);
    LAST_RENEW_MS.store(0, Ordering::Relaxed);
}

/// `security` exit code 44 is "item not found"; any other failure means access was refused.
#[cfg(any(target_os = "macos", test))]
fn keychain_blocked(exit_code: Option<i32>) -> bool {
    !matches!(exit_code, Some(0 | 44))
}

/// Claude Code's login from the Keychain. After a denied prompt it stays quiet until a
/// manual Refresh, so the app doesn't ask every 5 minutes. Output is never logged.
#[cfg(target_os = "macos")]
fn keychain_text() -> Option<String> {
    if KEYCHAIN_DENIED.load(Ordering::Relaxed) {
        return None;
    }
    let out = std::process::Command::new("/usr/bin/security")
        .args([
            "find-generic-password",
            "-s",
            "Claude Code-credentials",
            "-w",
        ])
        .output()
        .ok()?;
    if out.status.success() {
        return String::from_utf8(out.stdout)
            .ok()
            .map(|t| t.trim().to_string());
    }
    if keychain_blocked(out.status.code()) {
        KEYCHAIN_DENIED.store(true, Ordering::Relaxed);
    }
    None
}

#[cfg(target_os = "macos")]
pub fn token(now_ms: i64) -> Result<String, UsageError> {
    best_token([
        keychain_text().map_or(Err(UsageError::NoCredentials), |t| parse_token(&t, now_ms)),
        read_token(&credentials_path(), now_ms),
    ])
}

#[cfg(not(target_os = "macos"))]
pub fn token(now_ms: i64) -> Result<String, UsageError> {
    best_token([read_token(&credentials_path(), now_ms)])
}

pub fn credentials_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".claude")
        .join(".credentials.json")
}

/// Claude Code commands that renew its login, cheapest first: a check that sends no
/// message, then a one-word prompt to the smallest model.
const RENEW: [&[&str]; 2] = [
    &["auth", "status"],
    &[
        "-p",
        "hi",
        "--model",
        "haiku",
        "--tools",
        "",
        "--strict-mcp-config",
        "--no-session-persistence",
    ],
];

const HOUR_MS: i64 = 3_600_000;

fn renew_due(last_ms: i64, now_ms: i64) -> bool {
    now_ms - last_ms >= HOUR_MS
}

/// The app never touches the login itself; it lets Claude Code renew it when expired.
pub fn fetch_usage() -> Result<Usage, UsageError> {
    let result = fetch_once();
    let now = Utc::now().timestamp_millis();
    if result != Err(UsageError::LoginExpired)
        || !renew_due(LAST_RENEW_MS.load(Ordering::Relaxed), now)
    {
        return result;
    }
    LAST_RENEW_MS.store(now, Ordering::Relaxed);
    for args in RENEW {
        run_claude(args);
        let r = fetch_once();
        if r != Err(UsageError::LoginExpired) {
            return r;
        }
    }
    Err(UsageError::LoginExpired)
}

/// shortcut: only finds the native install (~/.local/bin) or `claude` on PATH;
/// add other install paths if renewing never works on a machine.
pub fn claude_exe() -> PathBuf {
    let name = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    let p = dirs::home_dir()
        .unwrap_or_default()
        .join(".local")
        .join("bin")
        .join(name);
    if p.exists() { p } else { "claude".into() }
}

/// Runs Claude Code hidden, outside any project, for at most 60 s. Output is never read.
fn run_claude(args: &[&str]) {
    let mut cmd = Command::new(claude_exe());
    cmd.args(args)
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let Ok(mut child) = cmd.spawn() else { return };
    for _ in 0..120 {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn fetch_once() -> Result<Usage, UsageError> {
    let token = token(Utc::now().timestamp_millis())?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    let mut resp = agent
        .get("https://api.anthropic.com/api/oauth/usage")
        .header("Authorization", format!("Bearer {token}"))
        .header("anthropic-beta", "oauth-2025-04-20")
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(401) => UsageError::LoginExpired,
            ureq::Error::StatusCode(429) => UsageError::RateLimited,
            // Unofficial endpoint: moved (404/410) or request no longer accepted (400).
            ureq::Error::StatusCode(400 | 404 | 410) => UsageError::BadFormat,
            _ => UsageError::Network,
        })?;
    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|_| UsageError::Network)?;
    parse_usage(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cred_file(name: &str, content: Option<&str>) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("cut-test-{name}.json"));
        match content {
            Some(c) => std::fs::write(&p, c).unwrap(),
            None => drop(std::fs::remove_file(&p)),
        }
        p
    }

    const CRED: &str = r#"{"claudeAiOauth":{"accessToken":"t","expiresAt":1000}}"#;

    #[test]
    fn parses_real_fixture() {
        let u = parse_usage(include_str!("../tests/fixtures/usage.json")).unwrap();
        assert!((0.0..=100.0).contains(&u.session.percent));
        assert!((0.0..=100.0).contains(&u.weekly.percent));
    }

    #[test]
    fn parses_values_and_ignores_extra_fields() {
        let u = parse_usage(
            r#"{"five_hour":{"utilization":42.0,"resets_at":"2026-11-17T16:00:00+00:00"},
            "seven_day":{"utilization":18.5,"resets_at":null},"seven_day_opus":null,"x":1}"#,
        )
        .unwrap();
        assert_eq!(u.session.percent, 42.0);
        assert_eq!(
            u.session.resets_at.unwrap().to_rfc3339(),
            "2026-11-17T16:00:00+00:00"
        );
        assert_eq!(u.weekly.percent, 18.5);
        assert_eq!(u.weekly.resets_at, None);
    }

    #[test]
    fn reads_model_limits_from_fixture() {
        let u = parse_usage(include_str!("../tests/fixtures/usage.json")).unwrap();
        assert_eq!(u.models.len(), 1);
        assert_eq!(u.models[0].name, "Fable");
        assert_eq!(u.models[0].limit.percent, 0.0);
        assert_eq!(
            u.models[0].limit.resets_at.unwrap().to_rfc3339(),
            "2026-11-19T09:00:00+00:00"
        );
    }

    #[test]
    fn odd_limits_give_no_models() {
        let base = r#""five_hour":{"utilization":1.0,"resets_at":null},"seven_day":{"utilization":2.0,"resets_at":null}"#;
        for limits in [
            "",
            r#","limits":null"#,
            r#","limits":{"a":1}"#,
            r#","limits":[{"kind":"weekly_scoped","percent":5,"scope":null}]"#,
            r#","limits":[{"kind":"weekly_scoped","percent":5,"scope":{"model":{"display_name":null}}}]"#,
            r#","limits":[{"kind":"session","percent":5,"scope":{"model":{"display_name":"X"}}}]"#,
        ] {
            let u = parse_usage(&format!("{{{base}{limits}}}")).unwrap();
            assert_eq!(u.weekly.percent, 2.0);
            assert!(u.models.is_empty(), "{limits}");
        }
    }

    #[test]
    fn missing_limit_is_bad_format() {
        assert_eq!(
            parse_usage(r#"{"five_hour":{"utilization":1}}"#),
            Err(UsageError::BadFormat)
        );
        assert_eq!(parse_usage("not json"), Err(UsageError::BadFormat));
    }

    #[test]
    fn renews_at_most_once_an_hour() {
        assert!(renew_due(0, HOUR_MS)); // never tried (or manual Refresh)
        assert!(!renew_due(1000, 1000 + HOUR_MS - 1));
        assert!(renew_due(1000, 1000 + HOUR_MS));
    }

    #[test]
    fn expired_token_is_login_expired() {
        let p = cred_file("expired", Some(CRED));
        assert_eq!(read_token(&p, 2000), Err(UsageError::LoginExpired));
    }

    #[test]
    fn fresh_token_is_ok() {
        let p = cred_file("fresh", Some(CRED));
        assert_eq!(read_token(&p, 500), Ok("t".to_string()));
    }

    #[test]
    fn parse_token_reads_text() {
        assert_eq!(parse_token(CRED, 500), Ok("t".into()));
        assert_eq!(parse_token(CRED, 2000), Err(UsageError::LoginExpired));
        assert_eq!(parse_token("garbage", 0), Err(UsageError::NoCredentials));
    }
    #[test]
    fn best_token_prefers_first_ok_then_expired() {
        use UsageError::*;
        assert_eq!(best_token([Ok("k".into()), Ok("f".into())]), Ok("k".into()));
        assert_eq!(
            best_token([Err(NoCredentials), Ok("f".into())]),
            Ok("f".into())
        );
        assert_eq!(
            best_token([Err(LoginExpired), Err(NoCredentials)]),
            Err(LoginExpired)
        );
        assert_eq!(
            best_token([Err(NoCredentials), Err(NoCredentials)]),
            Err(NoCredentials)
        );
    }
    #[test]
    fn keychain_blocked_except_not_found() {
        assert!(!keychain_blocked(Some(0)));
        assert!(!keychain_blocked(Some(44)));
        assert!(keychain_blocked(Some(128)));
        assert!(keychain_blocked(Some(51)));
        assert!(keychain_blocked(None)); // killed by a signal
    }

    #[test]
    fn odd_credentials_are_no_credentials() {
        for (n, c) in [
            ("missing", None),
            ("empty", Some("{}")),
            ("garbage", Some("garbage")),
            // What Claude Code leaves behind when the login has ended for good.
            (
                "ended",
                Some(r#"{"claudeAiOauth":{"accessToken":"","expiresAt":0}}"#),
            ),
        ] {
            let p = cred_file(n, c);
            assert_eq!(read_token(&p, 0), Err(UsageError::NoCredentials), "{n}");
        }
    }
}
