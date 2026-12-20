use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JmapError {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

impl JmapError {
    pub fn summary(&self) -> String {
        match self.kind.as_str() {
            "accountReadOnly" => "This mailbox account is read-only.".to_string(),
            "cannotCalculateChanges" => "Could not compute mailbox changes.".to_string(),
            "forbidden" => "That action is not allowed by the mail server.".to_string(),
            "invalidArguments" => "The mail server rejected the request arguments.".to_string(),
            "mailboxHasChild" => "Delete child folders before removing this folder.".to_string(),
            "mailboxHasEmail" => "Move or delete messages in this folder first.".to_string(),
            "notFound" => "That item no longer exists on the mail server.".to_string(),
            "overQuota" => "Mailbox quota exceeded.".to_string(),
            "rateLimit" => "Too many requests to the mail server. Try again shortly.".to_string(),
            "tooLarge" => "The message or attachment is larger than the server allows.".to_string(),
            "serverFail" | "serverUnavailable" => {
                "The mail server returned a temporary error. Try again.".to_string()
            }
            _ => "The mail server could not complete that request.".to_string(),
        }
    }
}

#[derive(Debug)]
pub enum WebmailError {
    Jmap(JmapError),
    Upstream(String),
    Unauthorized,
}

impl WebmailError {
    pub fn unauthorized() -> Self {
        Self::Unauthorized
    }

    pub fn upstream(message: impl Into<String>) -> Self {
        Self::Upstream(message.into())
    }

    pub fn user_message(&self) -> String {
        match self {
            Self::Jmap(error) => error.summary(),
            Self::Upstream(_) => "The mail server is not reachable. Try again shortly.".to_string(),
            Self::Unauthorized => "That username or password was not accepted.".to_string(),
        }
    }
}

impl fmt::Display for WebmailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Jmap(error) => write!(f, "jmap error ({}): {}", error.kind, error.summary()),
            Self::Upstream(message) => write!(f, "upstream error: {message}"),
            Self::Unauthorized => f.write_str("credentials rejected"),
        }
    }
}

impl std::error::Error for WebmailError {}

impl From<reqwest::Error> for WebmailError {
    fn from(error: reqwest::Error) -> Self {
        Self::Upstream(error.to_string())
    }
}
