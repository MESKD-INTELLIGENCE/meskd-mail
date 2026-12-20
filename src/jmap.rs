use reqwest::Url;
use serde_json::{json, Value};
use zeroize::Zeroizing;

use crate::error::{JmapError, WebmailError};

const MAX_JSON_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone)]
pub struct JmapSessionInfo {
    pub account_id: String,
    pub api_url: String,
    pub upload_url: String,
    pub download_url: String,
}

pub struct JmapClient {
    http: reqwest::Client,
    auth: Zeroizing<String>,
    session: JmapSessionInfo,
}

pub struct CallResult {
    pub responses: Vec<Value>,
}

impl JmapClient {
    pub async fn connect(
        http: &reqwest::Client,
        base: &str,
        username: &str,
        password: &str,
    ) -> Result<Self, WebmailError> {
        let auth = basic_auth(username, password);
        let session = discover_session(http, base, &auth).await?;
        Ok(Self {
            http: http.clone(),
            auth,
            session,
        })
    }

    pub fn from_session(
        http: &reqwest::Client,
        username: &str,
        password: &str,
        session: JmapSessionInfo,
    ) -> Self {
        Self {
            http: http.clone(),
            auth: basic_auth(username, password),
            session,
        }
    }

    pub fn session_info(&self) -> &JmapSessionInfo {
        &self.session
    }

    pub fn account_id(&self) -> &str {
        &self.session.account_id
    }

    pub fn download_url(&self, blob_id: &str, name: &str, accept: Option<&str>) -> String {
        let encoded_account = pct(self.account_id());
        let encoded_blob = pct(blob_id);
        let encoded_name = pct(name);
        let encoded_type = pct(accept.unwrap_or("application/octet-stream"));
        self.session
            .download_url
            .replace("{accountId}", &encoded_account)
            .replace("{blobId}", &encoded_blob)
            .replace("{name}", &encoded_name)
            .replace("{type}", &encoded_type)
    }

    pub async fn upload(&self, content_type: &str, data: Vec<u8>) -> Result<String, WebmailError> {
        let url = self
            .session
            .upload_url
            .replace("{accountId}", &pct(self.account_id()));
        let response = self
            .http
            .post(url)
            .header(reqwest::header::AUTHORIZATION, self.auth.as_str())
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .header(reqwest::header::ACCEPT, "application/json")
            .body(data)
            .send()
            .await?;
        let status = response.status();
        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            return Err(WebmailError::Unauthorized);
        }
        let bytes = read_bounded(response).await?;
        let value: Value = serde_json::from_slice(&bytes).map_err(|error| {
            WebmailError::upstream(format!("upload returned non-JSON ({status}): {error}"))
        })?;
        if !status.is_success() {
            return Err(WebmailError::upstream(format!(
                "upload failed with {status}"
            )));
        }
        value
            .get("blobId")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| WebmailError::upstream("upload returned no blobId"))
    }

    pub async fn call(
        &self,
        using: &[&str],
        method_calls: Vec<Value>,
    ) -> Result<CallResult, WebmailError> {
        let mut capabilities = vec!["urn:ietf:params:jmap:core"];
        capabilities.extend_from_slice(using);
        let body = json!({ "using": capabilities, "methodCalls": method_calls });
        let response: Value = send(&self.http, &self.session.api_url, &self.auth, Some(body)).await?;
        if let Some(method_responses) = response.get("methodResponses").and_then(Value::as_array) {
            Ok(CallResult {
                responses: method_responses.clone(),
            })
        } else if response.get("type").is_some() {
            let error: JmapError = serde_json::from_value(response)
                .map_err(|_| WebmailError::upstream("malformed JMAP error"))?;
            Err(WebmailError::Jmap(error))
        } else {
            Err(WebmailError::upstream("malformed JMAP response"))
        }
    }

    pub async fn get(&self, method: &str, args: Value) -> Result<Value, WebmailError> {
        self.get_using(method, args, &[]).await
    }

    pub async fn get_using(
        &self,
        method: &str,
        args: Value,
        using: &[&str],
    ) -> Result<Value, WebmailError> {
        let mut args = args;
        args["accountId"] = Value::String(self.session.account_id.clone());
        let mut capabilities = vec!["urn:ietf:params:jmap:mail"];
        capabilities.extend_from_slice(using);
        let result = self
            .call(&capabilities, vec![json!([method, args, "r"])])
            .await?;
        let response = result
            .responses
            .first()
            .and_then(Value::as_array)
            .ok_or_else(|| WebmailError::upstream("empty JMAP response"))?;
        let name = response.first().and_then(Value::as_str).unwrap_or("");
        let args = response.get(1).cloned().unwrap_or(Value::Null);
        if name == "error" {
            let error: JmapError = serde_json::from_value(args)
                .map_err(|_| WebmailError::upstream("malformed JMAP method error"))?;
            return Err(WebmailError::Jmap(error));
        }
        if name != method {
            return Err(WebmailError::upstream(format!(
                "unexpected JMAP method {name} for {method}"
            )));
        }
        Ok(args)
    }
}

async fn discover_session(
    http: &reqwest::Client,
    base: &str,
    auth: &Zeroizing<String>,
) -> Result<JmapSessionInfo, WebmailError> {
    let base_trimmed = base.trim_end_matches('/');
    let session = match send(
        http,
        &format!("{base_trimmed}/.well-known/jmap"),
        auth,
        None,
    )
    .await
    {
        Ok(value) => value,
        Err(WebmailError::Unauthorized) => return Err(WebmailError::Unauthorized),
        Err(_) => send(http, &format!("{base_trimmed}/jmap/session"), auth, None).await?,
    };
    parse_session_info(base_trimmed, &session)
}

pub fn parse_session_info(base: &str, session: &Value) -> Result<JmapSessionInfo, WebmailError> {
    let accounts = session
        .get("accounts")
        .and_then(Value::as_object)
        .ok_or_else(|| WebmailError::upstream("JMAP session has no accounts"))?;
    let primary_mail = session
        .get("primaryAccounts")
        .and_then(|v| v.get("urn:ietf:params:jmap:mail"))
        .and_then(Value::as_str)
        .filter(|id| accounts.contains_key(*id))
        .map(str::to_string);
    let account_id = match primary_mail {
        Some(id) => id,
        None => accounts
            .iter()
            .find(|(_, account)| {
                account
                    .get("isPersonal")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            })
            .or_else(|| accounts.iter().next())
            .map(|(id, _)| id.clone())
            .ok_or_else(WebmailError::unauthorized)?,
    };
    let base_url =
        Url::parse(base).map_err(|_| WebmailError::upstream("invalid JMAP base URL"))?;
    let api_url = resolve_pinned(
        &base_url,
        session.get("apiUrl").and_then(Value::as_str),
        "/jmap/",
    );
    let upload_url = resolve_pinned(
        &base_url,
        session.get("uploadUrl").and_then(Value::as_str),
        "/jmap/upload/{accountId}/",
    );
    let download_url = resolve_pinned(
        &base_url,
        session.get("downloadUrl").and_then(Value::as_str),
        "/jmap/download/{accountId}/{blobId}/{name}",
    );
    Ok(JmapSessionInfo {
        account_id,
        api_url,
        upload_url,
        download_url,
    })
}

fn resolve_pinned(base: &Url, raw: Option<&str>, fallback_path: &str) -> String {
    let origin = format!(
        "{}://{}{}",
        base.scheme(),
        base.host_str().unwrap_or("127.0.0.1"),
        base.port().map(|p| format!(":{p}")).unwrap_or_default()
    );
    let Some(candidate) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return format!("{origin}{fallback_path}");
    };
    if candidate.starts_with('/') && !candidate.starts_with("//") {
        return format!("{origin}{candidate}");
    }
    if let Ok(parsed) = Url::parse(candidate) {
        let same_host = parsed.scheme() == base.scheme()
            && parsed.host_str() == base.host_str()
            && parsed.port_or_known_default() == base.port_or_known_default();
        if same_host {
            return candidate.to_string();
        }
        let path_and_query = match parsed.query() {
            Some(q) => format!("{}?{q}", parsed.path()),
            None => parsed.path().to_string(),
        };
        if path_and_query.starts_with('/') {
            return format!("{origin}{path_and_query}");
        }
    }
    format!("{origin}{fallback_path}")
}

fn pct(text: &str) -> String {
    percent_encoding::utf8_percent_encode(text, percent_encoding::NON_ALPHANUMERIC).to_string()
}

pub fn basic_auth(username: &str, password: &str) -> Zeroizing<String> {
    use base64::Engine;
    let raw = Zeroizing::new(format!("{username}:{password}"));
    Zeroizing::new(format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(raw.as_bytes())
    ))
}

async fn read_bounded(mut response: reqwest::Response) -> Result<Vec<u8>, WebmailError> {
    let mut out = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if out.len().saturating_add(chunk.len()) > MAX_JSON_BYTES {
            return Err(WebmailError::upstream("JMAP response exceeded size limit"));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

async fn send(
    http: &reqwest::Client,
    url: &str,
    auth: &Zeroizing<String>,
    body: Option<Value>,
) -> Result<Value, WebmailError> {
    let method = if body.is_some() {
        reqwest::Method::POST
    } else {
        reqwest::Method::GET
    };
    let mut request = http
        .request(method, url)
        .header(reqwest::header::AUTHORIZATION, auth.as_str())
        .header(reqwest::header::ACCEPT, "application/json");
    if let Some(body) = &body {
        request = request
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string());
    }
    let response = request.send().await?;
    let status = response.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(WebmailError::Unauthorized);
    }
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err(WebmailError::upstream("JMAP endpoint not found"));
    }
    let bytes = read_bounded(response).await?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|error| {
        WebmailError::upstream(format!("JMAP returned non-JSON ({status}): {error}"))
    })?;
    if !status.is_success() {
        if value.get("type").is_some() {
            if let Ok(error) = serde_json::from_value::<JmapError>(value) {
                return Err(WebmailError::Jmap(error));
            }
        }
        return Err(WebmailError::upstream(format!(
            "JMAP request failed with {status}"
        )));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_auth_encodes_user_and_password() {
        assert_eq!(
            basic_auth("contact", "secret").as_str(),
            "Basic Y29udGFjdDpzZWNyZXQ="
        );
    }

    #[test]
    fn session_urls_are_discovered_and_pinned_to_base_origin() {
        let session = json!({
            "accounts": {
                "a1": { "isPersonal": true }
            },
            "primaryAccounts": {
                "urn:ietf:params:jmap:mail": "a1"
            },
            "apiUrl": "https://evil.example/custom/jmap/",
            "uploadUrl": "/jmap/upload/{accountId}/",
            "downloadUrl": "http://127.0.0.1:8080/jmap/download/{accountId}/{blobId}/{name}?type={type}"
        });
        let info = parse_session_info("http://127.0.0.1:8080", &session).unwrap();
        assert_eq!(info.account_id, "a1");
        assert_eq!(info.api_url, "http://127.0.0.1:8080/custom/jmap/");
        assert_eq!(
            info.upload_url,
            "http://127.0.0.1:8080/jmap/upload/{accountId}/"
        );
        assert_eq!(
            info.download_url,
            "http://127.0.0.1:8080/jmap/download/{accountId}/{blobId}/{name}?type={type}"
        );
    }

    #[test]
    fn method_errors_map_to_safe_messages() {
        let error: JmapError = serde_json::from_value(json!({
            "type": "forbidden",
            "description": "internal raw detail"
        }))
        .unwrap();
        assert_eq!(
            error.summary(),
            "That action is not allowed by the mail server."
        );
    }
}
