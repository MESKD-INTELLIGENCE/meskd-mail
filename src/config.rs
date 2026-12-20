use std::net::SocketAddr;

pub struct Config {
    pub bind: SocketAddr,
    pub jmap_url: String,
    pub brand: String,
    pub session_ttl_minutes: u64,
    pub max_sessions: usize,
    pub secure_cookies: bool,
    pub honeypots: Vec<String>,
    pub ban_minutes: u64,
    pub known_accounts: Vec<String>,
}

fn env_var(primary: &str, legacy: &str) -> Option<String> {
    std::env::var(primary)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var(legacy).ok().filter(|v| !v.trim().is_empty()))
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let bind = env_var("MESKD_MAIL_BIND", "MESKD_WEBMAIL_BIND")
            .unwrap_or_else(|| "127.0.0.1:8082".to_string())
            .parse()
            .map_err(|error| format!("MESKD_MAIL_BIND is not a socket address: {error}"))?;
        let jmap_url = env_var("MESKD_MAIL_JMAP_URL", "MESKD_WEBMAIL_JMAP_URL")
            .unwrap_or_else(|| "http://127.0.0.1:8080".to_string());
        let jmap_url = jmap_url.trim_end_matches('/').to_string();
        if !(jmap_url.starts_with("http://") || jmap_url.starts_with("https://")) {
            return Err("MESKD_MAIL_JMAP_URL must start with http:// or https://".to_string());
        }
        let brand = env_var("MESKD_MAIL_BRAND", "MESKD_WEBMAIL_BRAND")
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty() && value.len() <= 48)
            .unwrap_or_else(|| "Meskd Mail".to_string());
        let session_ttl_minutes =
            env_number("MESKD_MAIL_SESSION_MINUTES", "MESKD_WEBMAIL_SESSION_MINUTES", 120)?;
        let max_sessions =
            env_number("MESKD_MAIL_MAX_SESSIONS", "MESKD_WEBMAIL_MAX_SESSIONS", 100)? as usize;
        let secure_cookies = env_var("MESKD_MAIL_SECURE_COOKIES", "MESKD_WEBMAIL_SECURE_COOKIES")
            .map(|value| value != "0" && !value.eq_ignore_ascii_case("false"))
            .unwrap_or(true);
        let honeypots = env_var("MESKD_MAIL_HONEYPOTS", "MESKD_WEBMAIL_HONEYPOTS")
            .unwrap_or_default()
            .split(',')
            .map(|value| value.trim().to_ascii_lowercase())
            .filter(|value| !value.is_empty())
            .collect();
        let ban_minutes = env_number("MESKD_MAIL_BAN_MINUTES", "MESKD_WEBMAIL_BAN_MINUTES", 1440)?;
        let known_accounts = env_var("MESKD_MAIL_ACCOUNTS", "MESKD_WEBMAIL_ACCOUNTS")
            .unwrap_or_default()
            .split(',')
            .map(|value| value.trim().to_ascii_lowercase())
            .filter(|value| !value.is_empty())
            .collect();
        Ok(Self {
            bind,
            jmap_url,
            brand,
            session_ttl_minutes,
            max_sessions,
            secure_cookies,
            honeypots,
            ban_minutes,
            known_accounts,
        })
    }
}

fn env_number(primary: &str, legacy: &str, default: u64) -> Result<u64, String> {
    match env_var(primary, legacy) {
        Some(raw) => raw
            .trim()
            .parse()
            .map_err(|error| format!("{primary} must be a number: {error}")),
        None => Ok(default),
    }
}
