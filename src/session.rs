use std::time::{Duration, Instant};

use zeroize::Zeroizing;

use crate::config::Config;
use crate::jmap::JmapSessionInfo;

pub struct Sessions {
    ttl: Duration,
    max: usize,
    max_accounts: usize,
    known: Vec<String>,
    entries: Vec<BrowserSession>,
}

pub struct BrowserSession {
    pub id: String,
    pub csrf: String,
    pub accounts: Vec<Account>,
    pub active: usize,
    last_seen: Instant,
}

pub struct Account {
    pub username: String,
    pub password: Zeroizing<String>,
    pub jmap: JmapSessionInfo,
}

pub struct Active {
    pub session_id: String,
    pub csrf: String,
    pub accounts: Vec<String>,
    pub known: Vec<String>,
    pub username: String,
    pub password: Zeroizing<String>,
    pub jmap: JmapSessionInfo,
}

impl Sessions {
    pub fn new(config: &Config) -> Self {
        Self {
            ttl: Duration::from_secs(config.session_ttl_minutes.saturating_mul(60)),
            max: config.max_sessions.max(1),
            max_accounts: 15,
            known: config.known_accounts.clone(),
            entries: Vec::new(),
        }
    }

    pub fn login_and_rotate(
        &mut self,
        previous_id: Option<&str>,
        username: String,
        password: Zeroizing<String>,
        jmap: JmapSessionInfo,
    ) -> String {
        self.prune();
        let mut accounts = previous_id
            .and_then(|id| self.entries.iter().position(|entry| entry.id == id))
            .map(|index| self.entries.remove(index).accounts)
            .unwrap_or_default();
        while self.entries.len() >= self.max {
            self.entries.remove(0);
        }
        let active = if let Some(index) = accounts
            .iter()
            .position(|account| account.username.eq_ignore_ascii_case(&username))
        {
            accounts[index].password = password;
            accounts[index].jmap = jmap;
            index
        } else {
            if accounts.len() >= self.max_accounts {
                accounts.remove(0);
            }
            accounts.push(Account {
                username,
                password,
                jmap,
            });
            accounts.len() - 1
        };
        let id = random_token();
        self.entries.push(BrowserSession {
            id: id.clone(),
            csrf: random_token(),
            accounts,
            active,
            last_seen: Instant::now(),
        });
        id
    }

    pub fn active(&mut self, browser_id: &str) -> Option<Active> {
        self.prune();
        let browser = self
            .entries
            .iter_mut()
            .find(|entry| entry.id == browser_id)?;
        browser.last_seen = Instant::now();
        let account = browser.accounts.get(browser.active)?;
        Some(Active {
            session_id: browser.id.clone(),
            csrf: browser.csrf.clone(),
            accounts: browser
                .accounts
                .iter()
                .map(|account| account.username.clone())
                .collect(),
            known: self.known.clone(),
            username: account.username.clone(),
            password: account.password.clone(),
            jmap: account.jmap.clone(),
        })
    }

    pub fn account_sessions(
        &mut self,
        browser_id: &str,
    ) -> Vec<(String, Zeroizing<String>, JmapSessionInfo)> {
        self.prune();
        let Some(browser) = self.entries.iter().find(|entry| entry.id == browser_id) else {
            return Vec::new();
        };
        browser
            .accounts
            .iter()
            .map(|account| {
                (
                    account.username.clone(),
                    account.password.clone(),
                    account.jmap.clone(),
                )
            })
            .collect()
    }

    pub fn switch(&mut self, browser_id: &str, username: &str) -> bool {
        self.prune();
        let Some(browser) = self
            .entries
            .iter_mut()
            .find(|entry| entry.id == browser_id)
        else {
            return false;
        };
        browser.last_seen = Instant::now();
        match browser
            .accounts
            .iter()
            .position(|account| account.username.eq_ignore_ascii_case(username))
        {
            Some(index) => {
                browser.active = index;
                true
            }
            None => false,
        }
    }

    pub fn remove_active(&mut self, browser_id: &str) -> Option<usize> {
        let index = self
            .entries
            .iter()
            .position(|entry| entry.id == browser_id)?;
        let browser = &mut self.entries[index];
        if browser.accounts.is_empty() {
            self.entries.remove(index);
            return None;
        }
        browser.accounts.remove(browser.active);
        if browser.accounts.is_empty() {
            self.entries.remove(index);
            return None;
        }
        browser.active = browser.active.min(browser.accounts.len() - 1);
        Some(browser.accounts.len())
    }

    pub fn destroy_browser(&mut self, browser_id: &str) {
        if let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.id == browser_id)
        {
            self.entries.remove(index);
        }
    }

    fn prune(&mut self) {
        let ttl = self.ttl;
        self.entries.retain(|entry| entry.last_seen.elapsed() < ttl);
    }
}

pub fn random_u64() -> u64 {
    let mut bytes = [0u8; 8];
    getrandom::getrandom(&mut bytes).expect("OS CSPRNG unavailable");
    u64::from_le_bytes(bytes)
}

pub fn random_token() -> String {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).expect("OS CSPRNG unavailable");
    hex::encode(bytes)
}

pub fn tokens_match(expected: &str, given: &str) -> bool {
    let expected = expected.as_bytes();
    let given = given.as_bytes();
    if expected.len() != given.len() {
        return false;
    }
    let mut diff = 0u8;
    for (left, right) in expected.iter().zip(given) {
        diff |= left ^ right;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config {
            bind: "127.0.0.1:0".parse().unwrap(),
            jmap_url: "http://127.0.0.1:8080".to_string(),
            brand: "Meskd Mail".to_string(),
            session_ttl_minutes: 60,
            max_sessions: 10,
            secure_cookies: false,
            honeypots: Vec::new(),
            ban_minutes: 60,
            known_accounts: Vec::new(),
        }
    }

    fn jmap() -> JmapSessionInfo {
        JmapSessionInfo {
            account_id: "acct-1".to_string(),
            api_url: "http://127.0.0.1:8080/jmap/".to_string(),
            upload_url: "http://127.0.0.1:8080/jmap/upload/{accountId}/".to_string(),
            download_url: "http://127.0.0.1:8080/jmap/download/{accountId}/{blobId}/{name}"
                .to_string(),
        }
    }

    fn password(value: &str) -> Zeroizing<String> {
        Zeroizing::new(value.to_string())
    }

    #[test]
    fn tokens_match_only_identical_values() {
        assert!(tokens_match("abc123", "abc123"));
        assert!(!tokens_match("abc123", "abc124"));
        assert!(!tokens_match("abc123", "abc12"));
    }

    #[test]
    fn session_ids_are_256_bit_and_rotate_on_login() {
        let mut sessions = Sessions::new(&config());
        let first_id = sessions.login_and_rotate(None, "a@example.com".into(), password("one"), jmap());
        assert_eq!(first_id.len(), 64);
        let first_csrf = sessions.active(&first_id).unwrap().csrf;

        let second_id = sessions.login_and_rotate(
            Some(&first_id),
            "b@example.com".into(),
            password("two"),
            jmap(),
        );
        assert_eq!(second_id.len(), 64);
        assert_ne!(first_id, second_id);
        assert!(sessions.active(&first_id).is_none());

        let active = sessions.active(&second_id).unwrap();
        assert_ne!(active.csrf, first_csrf);
        assert_eq!(active.username, "b@example.com");
        assert_eq!(active.accounts.len(), 2);

        assert!(sessions.switch(&second_id, "a@example.com"));
        assert_eq!(sessions.active(&second_id).unwrap().username, "a@example.com");

        sessions.destroy_browser(&second_id);
        assert!(sessions.active(&second_id).is_none());
    }
}
