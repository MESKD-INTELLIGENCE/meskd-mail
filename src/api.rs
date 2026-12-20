use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::WebmailError;
use crate::html::escape_html;
use crate::jmap::JmapClient;
use crate::routes::{
    authenticate_api, body_value, build_search_filter, clean_content_type, enable_links,
    find_mailbox, html_to_text, identities, jmap_client, long_date, mailboxes, parse_recipients,
    percent_encode, safe_attachment_name, short_date, text, text_body_html, App, MailboxInfo,
    MAX_ATTACHMENTS, MAX_ATTACHMENT_BYTES, MAX_BODY_BYTES, MAX_UPLOAD_BYTES, PAGE_SIZE,
};
use crate::sanitize::{
    block_images, block_links, resolve_cid, sanitize_mail_html, strip_inline_styles,
};
use crate::session::{random_u64, tokens_match, Active};
use crate::templates::{default_template_for_address, TEMPLATES};

type Shared = Arc<App>;

fn json_err(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

fn check_api_csrf(headers: &HeaderMap, auth: &Active) -> Result<(), Box<Response>> {
    let given = headers
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if given.is_empty() || !tokens_match(&auth.csrf, given) {
        return Err(Box::new(json_err(
            StatusCode::FORBIDDEN,
            "Session token expired. Reload the page.",
        )));
    }
    Ok(())
}

#[derive(Serialize)]
struct AccountSummary {
    address: String,
    signed_in: bool,
    active: bool,
    unread: u64,
}

#[derive(Serialize)]
struct MailboxDto {
    id: String,
    name: String,
    role: Option<String>,
    unread: u64,
    total: u64,
}

#[derive(Serialize)]
struct IdentityDto {
    id: String,
    email: String,
    name: String,
    signature: String,
}

#[derive(Serialize)]
struct ContactDto {
    name: String,
    email: String,
}

fn map_mailboxes(boxes: &[MailboxInfo]) -> Vec<MailboxDto> {
    boxes
        .iter()
        .map(|b| MailboxDto {
            id: b.id.clone(),
            name: b.name.clone(),
            role: b.role.clone(),
            unread: b.unread,
            total: b.total,
        })
        .collect()
}

async fn collect_recent_contacts(client: &JmapClient) -> Vec<ContactDto> {
    let Ok(q) = client
        .get(
            "Email/query",
            json!({
                "sort": [{"property": "receivedAt", "isAscending": false}],
                "limit": 40
            }),
        )
        .await
    else {
        return Vec::new();
    };
    let ids: Vec<String> = q
        .get("ids")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    if ids.is_empty() {
        return Vec::new();
    }
    let Ok(res) = client
        .get(
            "Email/get",
            json!({
                "ids": ids,
                "properties": ["from", "to", "cc"]
            }),
        )
        .await
    else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut contacts = Vec::new();
    if let Some(list) = res.get("list").and_then(Value::as_array) {
        for item in list {
            for field in ["from", "to", "cc"] {
                if let Some(addrs) = item.get(field).and_then(Value::as_array) {
                    for addr in addrs {
                        let email = text(addr, "email").trim().to_string();
                        if email.is_empty() || !email.contains('@') {
                            continue;
                        }
                        let lower = email.to_ascii_lowercase();
                        if seen.insert(lower) {
                            let name = text(addr, "name").trim().to_string();
                            contacts.push(ContactDto { name, email });
                            if contacts.len() >= 100 {
                                return contacts;
                            }
                        }
                    }
                }
            }
        }
    }
    contacts
}

pub async fn api_bootstrap(State(app): State<Shared>, headers: HeaderMap) -> Response {
    let auth = match authenticate_api(&app, &headers) {
        Ok(auth) => auth,
        Err(response) => return *response,
    };
    let client = jmap_client(&app, &auth);
    let boxes = match mailboxes(&client).await {
        Ok(b) => b,
        Err(WebmailError::Unauthorized) => return json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
        Err(error) => return json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    let idents = identities(&client).await.unwrap_or_default();
    let contacts = collect_recent_contacts(&client).await;

    let signed_in_sessions = {
        let mut sessions = app
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        sessions.account_sessions(&auth.session_id)
    };

    let active_inbox_unread = boxes
        .iter()
        .find(|b| b.role.as_deref() == Some("inbox"))
        .map(|b| b.unread)
        .unwrap_or(0);

    let mut unread_by_account: HashMap<String, u64> = HashMap::new();
    unread_by_account.insert(auth.username.to_ascii_lowercase(), active_inbox_unread);

    for (uname, pass, jmap_info) in &signed_in_sessions {
        if uname.eq_ignore_ascii_case(&auth.username) {
            continue;
        }
        let other_client = JmapClient::from_session(&app.http, uname, pass, jmap_info.clone());
        if let Ok(other_boxes) = mailboxes(&other_client).await {
            let u = other_boxes
                .iter()
                .find(|b| b.role.as_deref() == Some("inbox"))
                .map(|b| b.unread)
                .unwrap_or(0);
            unread_by_account.insert(uname.to_ascii_lowercase(), u);
        }
    }

    let mut ordered_names: Vec<String> = Vec::new();
    for a in &auth.accounts {
        if !ordered_names.iter().any(|x| x.eq_ignore_ascii_case(a)) {
            ordered_names.push(a.clone());
        }
    }
    for k in &auth.known {
        if !ordered_names.iter().any(|x| x.eq_ignore_ascii_case(k)) {
            ordered_names.push(k.clone());
        }
    }

    let accounts: Vec<AccountSummary> = ordered_names
        .into_iter()
        .map(|address| {
            let lower = address.to_ascii_lowercase();
            let signed_in = auth
                .accounts
                .iter()
                .any(|x| x.eq_ignore_ascii_case(&address));
            let active = address.eq_ignore_ascii_case(&auth.username);
            let unread = unread_by_account.get(&lower).copied().unwrap_or(0);
            AccountSummary {
                address,
                signed_in,
                active,
                unread,
            }
        })
        .collect();

    let identity_dtos: Vec<IdentityDto> = idents
        .into_iter()
        .map(|i| IdentityDto {
            id: i.id,
            email: i.email,
            name: i
                .from
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            signature: i.signature,
        })
        .collect();

    let inbox_id = boxes
        .iter()
        .find(|b| b.role.as_deref() == Some("inbox"))
        .or_else(|| boxes.first())
        .map(|b| b.id.clone())
        .unwrap_or_default();

    Json(json!({
        "brand": app.config.brand,
        "csrf": auth.csrf,
        "username": auth.username,
        "inboxId": inbox_id,
        "accounts": accounts,
        "mailboxes": map_mailboxes(&boxes),
        "identities": identity_dtos,
        "contacts": contacts,
        "templates": TEMPLATES,
        "defaultTemplate": default_template_for_address(&auth.username)
    }))
    .into_response()
}

#[derive(Deserialize, Default)]
pub struct MessagesQuery {
    mailbox: Option<String>,
    q: Option<String>,
    tag: Option<String>,
    #[serde(default)]
    page: u64,
}

#[derive(Serialize)]
struct MessageRowDto {
    id: String,
    thread_id: String,
    thread_count: usize,
    from: String,
    from_email: String,
    to: String,
    subject: String,
    preview: String,
    received_at: String,
    date_short: String,
    unread: bool,
    starred: bool,
    draft: bool,
    has_attachment: bool,
    ticket: Option<&'static str>,
    mailbox_ids: Vec<String>,
}

fn first_party(email: &Value, field: &str) -> (String, String) {
    email
        .get(field)
        .and_then(Value::as_array)
        .and_then(|list| list.first())
        .map(|addr| {
            let em = text(addr, "email");
            let name = text(addr, "name");
            let display = if name.is_empty() { em.clone() } else { name };
            (display, em)
        })
        .unwrap_or_else(|| (String::new(), String::new()))
}

fn ticket_state(kw: Option<&serde_json::Map<String, Value>>) -> Option<&'static str> {
    let kw = kw?;
    if kw.contains_key("$ticket_open") {
        Some("open")
    } else if kw.contains_key("$ticket_waiting") {
        Some("waiting")
    } else if kw.contains_key("$ticket_closed") {
        Some("closed")
    } else {
        None
    }
}

pub async fn api_messages(
    State(app): State<Shared>,
    headers: HeaderMap,
    Query(query): Query<MessagesQuery>,
) -> Response {
    let auth = match authenticate_api(&app, &headers) {
        Ok(auth) => auth,
        Err(response) => return *response,
    };
    let client = jmap_client(&app, &auth);
    let boxes = match mailboxes(&client).await {
        Ok(b) => b,
        Err(WebmailError::Unauthorized) => return json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
        Err(error) => return json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
    };

    let mailbox_id = query
        .mailbox
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let search = query.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let tag = query.tag.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let mut filter = build_search_filter(mailbox_id, search, tag);
    if tag == Some("attachments") {
        if let Some(obj) = filter.as_object_mut() {
            obj.insert("hasAttachment".to_string(), json!(true));
        }
    }

    let position = query.page.saturating_mul(PAGE_SIZE);
    let q_req = json!({
        "filter": filter,
        "sort": [{"property": "receivedAt", "isAscending": false}],
        "position": position,
        "limit": PAGE_SIZE,
        "collapseThreads": true,
        "calculateTotal": true
    });
    let query_args = match client.get("Email/query", q_req).await {
        Ok(args) => args,
        Err(WebmailError::Unauthorized) => return json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
        Err(error) => return json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    let ids: Vec<String> = query_args
        .get("ids")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    let total = query_args.get("total").and_then(Value::as_u64).unwrap_or(0);

    let mut emails = Vec::new();
    if !ids.is_empty() {
        let get = json!({
            "ids": ids,
            "properties": [
                "id", "threadId", "mailboxIds", "from", "to",
                "subject", "preview", "receivedAt", "keywords", "hasAttachment"
            ]
        });
        match client.get("Email/get", get).await {
            Ok(args) => {
                emails = args
                    .get("list")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
            }
            Err(WebmailError::Unauthorized) => return json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
            Err(error) => return json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
        }
    }

    let thread_ids: Vec<String> = emails
        .iter()
        .filter_map(|e| e.get("threadId").and_then(Value::as_str).map(str::to_string))
        .collect();
    let mut thread_counts: HashMap<String, usize> = HashMap::new();
    if !thread_ids.is_empty() {
        if let Ok(t_args) = client
            .get("Thread/get", json!({"ids": thread_ids}))
            .await
        {
            if let Some(t_list) = t_args.get("list").and_then(Value::as_array) {
                for t in t_list {
                    let tid = text(t, "id");
                    let count = t
                        .get("emailIds")
                        .and_then(Value::as_array)
                        .map(Vec::len)
                        .unwrap_or(1);
                    thread_counts.insert(tid, count);
                }
            }
        }
    }

    let by_id: HashMap<String, &Value> = emails
        .iter()
        .map(|e| (text(e, "id"), e))
        .collect();

    let mut rows = Vec::with_capacity(ids.len());
    for id in &ids {
        let Some(email) = by_id.get(id) else {
            continue;
        };
        let (from_disp, from_em) = first_party(email, "from");
        let (to_disp, _) = first_party(email, "to");
        let tid = text(email, "threadId");
        let kw = email.get("keywords").and_then(Value::as_object);
        let unread = kw.map(|k| !k.contains_key("$seen")).unwrap_or(false);
        let starred = kw.map(|k| k.contains_key("$flagged")).unwrap_or(false);
        let draft = kw.map(|k| k.contains_key("$draft")).unwrap_or(false);
        let received = text(email, "receivedAt");
        let mailbox_ids: Vec<String> = email
            .get("mailboxIds")
            .and_then(Value::as_object)
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default();
        rows.push(MessageRowDto {
            id: id.clone(),
            thread_id: tid.clone(),
            thread_count: *thread_counts.get(&tid).unwrap_or(&1),
            from: if from_disp.is_empty() {
                "Unknown sender".to_string()
            } else {
                from_disp
            },
            from_email: from_em,
            to: if to_disp.is_empty() {
                "(no recipient)".to_string()
            } else {
                to_disp
            },
            subject: {
                let s = text(email, "subject");
                if s.is_empty() {
                    "(no subject)".to_string()
                } else {
                    s
                }
            },
            preview: text(email, "preview"),
            date_short: short_date(&received),
            received_at: received,
            unread,
            starred,
            draft,
            has_attachment: email
                .get("hasAttachment")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            ticket: ticket_state(kw),
            mailbox_ids,
        });
    }

    Json(json!({
        "messages": rows,
        "total": total,
        "page": query.page,
        "pageSize": PAGE_SIZE,
        "mailboxes": map_mailboxes(&boxes)
    }))
    .into_response()
}

#[derive(Deserialize, Default)]
pub struct ThreadQuery {
    #[serde(default)]
    links: bool,
}

#[derive(Serialize)]
struct AttachmentDto {
    name: String,
    kind: String,
    size: u64,
    url: String,
    blob_id: String,
}

#[derive(Serialize)]
struct AddressDto {
    name: String,
    email: String,
}

#[derive(Serialize)]
struct ThreadMessageDto {
    id: String,
    thread_id: String,
    message_id: Vec<String>,
    references: Vec<String>,
    from: Vec<AddressDto>,
    reply_to: Vec<AddressDto>,
    to: Vec<AddressDto>,
    cc: Vec<AddressDto>,
    subject: String,
    preview: String,
    received_at: String,
    date_short: String,
    date_long: String,
    unread: bool,
    starred: bool,
    draft: bool,
    ticket: Option<&'static str>,
    mailbox_ids: Vec<String>,
    body_html: String,
    plain_text: String,
    has_remote_images: bool,
    has_blocked_links: bool,
    attachments: Vec<AttachmentDto>,
}

fn extract_addresses(email: &Value, field: &str) -> Vec<AddressDto> {
    email
        .get(field)
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    let email = text(a, "email");
                    if email.is_empty() {
                        return None;
                    }
                    Some(AddressDto {
                        name: text(a, "name"),
                        email,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn extract_string_array(email: &Value, field: &str) -> Vec<String> {
    email
        .get(field)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

fn render_email_body(
    email: &Value,
    account: &str,
    show_images: bool,
    show_links: bool,
) -> (String, String, bool, bool) {
    let body_values = email.get("bodyValues").cloned().unwrap_or(Value::Null);
    let mut cid_urls = HashMap::new();
    for part in email
        .get("htmlBody")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let (Some(cid), Some(blob)) = (
            part.get("cid").and_then(Value::as_str),
            part.get("blobId").and_then(Value::as_str),
        ) {
            let name = part.get("name").and_then(Value::as_str).unwrap_or("image");
            cid_urls.insert(
                cid.trim_start_matches('<')
                    .trim_end_matches('>')
                    .to_string(),
                format!(
                    "/jmap/download/{}/{}/{}",
                    percent_encode(account),
                    percent_encode(blob),
                    percent_encode(name)
                ),
            );
        }
    }
    let html_part = email
        .get("htmlBody")
        .and_then(Value::as_array)
        .and_then(|parts| {
            parts.iter().find(|part| {
                part.get("type")
                    .and_then(Value::as_str)
                    .map(|kind| kind.starts_with("text/html"))
                    .unwrap_or(false)
            })
        });
    let text_part = email
        .get("textBody")
        .and_then(Value::as_array)
        .and_then(|parts| parts.first())
        .or_else(|| {
            email
                .get("htmlBody")
                .and_then(Value::as_array)
                .and_then(|parts| parts.first())
        });
    let raw_html = html_part.and_then(|part| body_value(&body_values, part));
    let raw_text = text_part.and_then(|part| body_value(&body_values, part));
    let plain = raw_text
        .map(str::to_string)
        .or_else(|| raw_html.map(html_to_text))
        .unwrap_or_default();

    let mut body = match (&raw_html, &raw_text) {
        (Some(html), _) => sanitize_mail_html(html),
        (None, Some(t)) => text_body_html(t),
        _ => "<p class=\"empty\">This message has no readable body.</p>".to_string(),
    };
    let has_remote_images = raw_html.is_some()
        && body.contains("<img")
        && (body.contains("src=\"http://")
            || body.contains("src=\"https://")
            || body.contains("src=\"//"));
    body = resolve_cid(&body, &cid_urls);
    if !show_images {
        body = strip_inline_styles(&body);
        body = block_images(&body);
    }
    if show_links {
        body = enable_links(&body);
    } else {
        body = block_links(&body);
    }
    let has_blocked_links = !show_links && body.contains("data-href=");
    (body, plain, has_remote_images, has_blocked_links)
}

pub async fn api_thread(
    State(app): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<ThreadQuery>,
) -> Response {
    let auth = match authenticate_api(&app, &headers) {
        Ok(auth) => auth,
        Err(response) => return *response,
    };
    let client = jmap_client(&app, &auth);
    let account = client.account_id().to_string();

    let mut email_ids: Vec<String> = Vec::new();
    if let Ok(t_args) = client.get("Thread/get", json!({"ids": [&id]})).await {
        if let Some(ids) = t_args
            .get("list")
            .and_then(Value::as_array)
            .and_then(|l| l.first())
            .and_then(|t| t.get("emailIds"))
            .and_then(Value::as_array)
        {
            email_ids = ids
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
        }
    }

    if email_ids.is_empty() {
        if let Ok(single) = client
            .get("Email/get", json!({"ids": [&id], "properties": ["id", "threadId"]}))
            .await
        {
            if let Some(first) = single
                .get("list")
                .and_then(Value::as_array)
                .and_then(|l| l.first())
            {
                let tid = text(first, "threadId");
                if !tid.is_empty() {
                    if let Ok(t_args) = client.get("Thread/get", json!({"ids": [&tid]})).await {
                        if let Some(ids) = t_args
                            .get("list")
                            .and_then(Value::as_array)
                            .and_then(|l| l.first())
                            .and_then(|t| t.get("emailIds"))
                            .and_then(Value::as_array)
                        {
                            email_ids = ids
                                .iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect();
                        }
                    }
                }
                if email_ids.is_empty() {
                    email_ids.push(id.clone());
                }
            }
        }
    }

    if email_ids.is_empty() {
        return json_err(StatusCode::NOT_FOUND, "Message not found.");
    }
    if email_ids.len() > 50 {
        let start = email_ids.len() - 50;
        email_ids = email_ids[start..].to_vec();
    }

    let get = json!({
        "ids": email_ids,
        "properties": [
            "id", "threadId", "messageId", "references", "mailboxIds",
            "from", "replyTo", "to", "cc", "subject", "preview",
            "receivedAt", "keywords", "bodyValues", "textBody", "htmlBody", "attachments"
        ],
        "bodyProperties": ["partId", "blobId", "type", "charset", "disposition", "name", "cid", "size"],
        "fetchTextBodyValues": true,
        "fetchHTMLBodyValues": true,
        "maxBodyValueBytes": MAX_BODY_BYTES
    });
    let args = match client.get("Email/get", get).await {
        Ok(args) => args,
        Err(WebmailError::Unauthorized) => return json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
        Err(error) => return json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    let list = args
        .get("list")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if list.is_empty() {
        return json_err(StatusCode::NOT_FOUND, "Message not found.");
    }

    let mut unread_updates = serde_json::Map::new();
    let mut messages = Vec::with_capacity(list.len());
    for email in &list {
        let eid = text(email, "id");
        let kw = email.get("keywords").and_then(Value::as_object);
        let unread = kw.map(|k| !k.contains_key("$seen")).unwrap_or(false);
        if unread {
            unread_updates.insert(eid.clone(), json!({"keywords/$seen": true}));
        }
        let (body_html, plain_text, has_remote_images, has_blocked_links) =
            render_email_body(email, &account, false, query.links);
        let attachments = email
            .get("attachments")
            .and_then(Value::as_array)
            .map(|parts| {
                parts
                    .iter()
                    .map(|p| {
                        let name = p
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("attachment")
                            .to_string();
                        let blob_id = text(p, "blobId");
                        let url = format!(
                            "/jmap/download/{}/{}/{}",
                            percent_encode(&account),
                            percent_encode(&blob_id),
                            percent_encode(&name)
                        );
                        AttachmentDto {
                            name,
                            kind: text(p, "type"),
                            size: p.get("size").and_then(Value::as_u64).unwrap_or(0),
                            url,
                            blob_id,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let received = text(email, "receivedAt");
        let mailbox_ids: Vec<String> = email
            .get("mailboxIds")
            .and_then(Value::as_object)
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default();
        messages.push(ThreadMessageDto {
            id: eid,
            thread_id: text(email, "threadId"),
            message_id: extract_string_array(email, "messageId"),
            references: extract_string_array(email, "references"),
            from: extract_addresses(email, "from"),
            reply_to: extract_addresses(email, "replyTo"),
            to: extract_addresses(email, "to"),
            cc: extract_addresses(email, "cc"),
            subject: {
                let s = text(email, "subject");
                if s.is_empty() {
                    "(no subject)".to_string()
                } else {
                    s
                }
            },
            preview: text(email, "preview"),
            date_short: short_date(&received),
            date_long: long_date(&received),
            received_at: received,
            unread,
            starred: kw.map(|k| k.contains_key("$flagged")).unwrap_or(false),
            draft: kw.map(|k| k.contains_key("$draft")).unwrap_or(false),
            ticket: ticket_state(kw),
            mailbox_ids,
            body_html,
            plain_text,
            has_remote_images,
            has_blocked_links,
            attachments,
        });
    }

    messages.sort_by(|a, b| a.received_at.cmp(&b.received_at));

    if !unread_updates.is_empty() {
        let _ = client
            .get("Email/set", json!({"update": Value::Object(unread_updates)}))
            .await;
    }

    let updated_boxes = mailboxes(&client).await.unwrap_or_default();
    let thread_subject = messages
        .first()
        .map(|m| m.subject.clone())
        .unwrap_or_else(|| "(no subject)".to_string());
    let thread_id = messages
        .first()
        .map(|m| m.thread_id.clone())
        .unwrap_or(id);

    Json(json!({
        "threadId": thread_id,
        "subject": thread_subject,
        "messages": messages,
        "mailboxes": map_mailboxes(&updated_boxes)
    }))
    .into_response()
}

pub async fn frame_message(
    State(app): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let auth = match authenticate_api(&app, &headers) {
        Ok(auth) => auth,
        Err(_) => return StatusCode::UNAUTHORIZED.into_response(),
    };
    let client = jmap_client(&app, &auth);
    let account = client.account_id().to_string();
    let get = json!({
        "ids": [&id],
        "properties": ["id", "bodyValues", "textBody", "htmlBody"],
        "bodyProperties": ["partId", "blobId", "type", "charset", "disposition", "name", "cid"],
        "fetchTextBodyValues": true,
        "fetchHTMLBodyValues": true,
        "maxBodyValueBytes": MAX_BODY_BYTES
    });
    let Ok(args) = client.get("Email/get", get).await else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let Some(email) = args
        .get("list")
        .and_then(Value::as_array)
        .and_then(|l| l.first())
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let (body_html, _, _, _) = render_email_body(email, &account, true, false);
    let doc = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"referrer\" content=\"no-referrer\"><style>html,body{{margin:0;padding:12px;background:#181c23;color:#d8dfe9;font:400 14.5px/1.6 'IBM Plex Sans',system-ui,sans-serif;overflow-wrap:anywhere}}img{{max-width:100%;height:auto}}a{{color:#93c5fd}}table{{max-width:100%!important}}</style></head><body>{body_html}</body></html>"
    );
    let mut response = Html(doc).into_response();
    response.headers_mut().insert(
        header::HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(
            "default-src 'none'; style-src 'unsafe-inline'; img-src 'self' data: https:; script-src 'none'; form-action 'none'; frame-ancestors 'self'; base-uri 'none'",
        ),
    );
    response.headers_mut().insert(
        header::X_FRAME_OPTIONS,
        HeaderValue::from_static("SAMEORIGIN"),
    );
    response
}

#[derive(Deserialize)]
pub struct ApiActionPayload {
    ids: Vec<String>,
    action: String,
    #[serde(default)]
    mailbox: Option<String>,
}

pub async fn api_action(
    State(app): State<Shared>,
    headers: HeaderMap,
    Json(payload): Json<ApiActionPayload>,
) -> Response {
    let auth = match authenticate_api(&app, &headers) {
        Ok(auth) => auth,
        Err(response) => return *response,
    };
    if let Err(response) = check_api_csrf(&headers, &auth) {
        return *response;
    }
    if payload.ids.is_empty() || payload.ids.len() > 100 {
        return json_err(StatusCode::BAD_REQUEST, "Select between 1 and 100 messages.");
    }
    let client = jmap_client(&app, &auth);

    if payload.action == "destroy" {
        return match client.get("Email/set", json!({"destroy": payload.ids})).await {
            Ok(_) => {
                let boxes = mailboxes(&client).await.unwrap_or_default();
                Json(json!({"ok": true, "mailboxes": map_mailboxes(&boxes)})).into_response()
            }
            Err(WebmailError::Unauthorized) => json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
            Err(error) => json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
        };
    }

    let move_target = match payload.action.as_str() {
        "delete" => Some("trash"),
        "archive" => Some("archive"),
        "junk" => Some("junk"),
        "not-junk" | "restore" => Some("inbox"),
        "move" => payload.mailbox.as_deref().filter(|s| !s.is_empty()),
        _ => None,
    };

    let mut updates = serde_json::Map::new();
    if let Some(target_key) = move_target {
        let boxes = match mailboxes(&client).await {
            Ok(b) => b,
            Err(WebmailError::Unauthorized) => return json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
            Err(error) => return json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
        };
        let target_id = if let Some(found) = find_mailbox(&boxes, target_key) {
            found.id.clone()
        } else if target_key == "archive" {
            let create = json!({"create": {"arch": {"name": "Archive", "role": "archive"}}});
            match client.get("Mailbox/set", create).await {
                Ok(res) => res
                    .get("created")
                    .and_then(|c| c.get("arch"))
                    .and_then(|m| m.get("id"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_default(),
                Err(_) => String::new(),
            }
        } else {
            String::new()
        };
        if target_id.is_empty() {
            return json_err(StatusCode::BAD_REQUEST, "Target folder does not exist.");
        }
        for id in &payload.ids {
            let mut patch = serde_json::Map::new();
            patch.insert("mailboxIds".to_string(), json!({(target_id.clone()): true}));
            if payload.action == "junk" {
                patch.insert("keywords/$junk".to_string(), json!(true));
            } else if payload.action == "not-junk" {
                patch.insert("keywords/$junk".to_string(), Value::Null);
            }
            updates.insert(id.clone(), Value::Object(patch));
        }
    } else {
        let patch = match payload.action.as_str() {
            "mark-read" => json!({"keywords/$seen": true}),
            "mark-unread" => json!({"keywords/$seen": null}),
            "star" => json!({"keywords/$flagged": true}),
            "unstar" => json!({"keywords/$flagged": null}),
            "ticket-open" => json!({
                "keywords/$ticket_open": true,
                "keywords/$ticket_waiting": null,
                "keywords/$ticket_closed": null
            }),
            "ticket-waiting" => json!({
                "keywords/$ticket_open": null,
                "keywords/$ticket_waiting": true,
                "keywords/$ticket_closed": null
            }),
            "ticket-closed" => json!({
                "keywords/$ticket_open": null,
                "keywords/$ticket_waiting": null,
                "keywords/$ticket_closed": true
            }),
            "ticket-clear" => json!({
                "keywords/$ticket_open": null,
                "keywords/$ticket_waiting": null,
                "keywords/$ticket_closed": null
            }),
            _ => return json_err(StatusCode::BAD_REQUEST, "Unknown action."),
        };
        for id in &payload.ids {
            updates.insert(id.clone(), patch.clone());
        }
    }

    match client
        .get("Email/set", json!({"update": Value::Object(updates)}))
        .await
    {
        Ok(_) => {
            let boxes = mailboxes(&client).await.unwrap_or_default();
            Json(json!({"ok": true, "mailboxes": map_mailboxes(&boxes)})).into_response()
        }
        Err(WebmailError::Unauthorized) => json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
        Err(error) => json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
    }
}

#[derive(Deserialize)]
pub struct EmptyTrashPayload {
    mailbox_id: String,
}

pub async fn api_empty_trash(
    State(app): State<Shared>,
    headers: HeaderMap,
    Json(payload): Json<EmptyTrashPayload>,
) -> Response {
    let auth = match authenticate_api(&app, &headers) {
        Ok(auth) => auth,
        Err(response) => return *response,
    };
    if let Err(response) = check_api_csrf(&headers, &auth) {
        return *response;
    }
    let client = jmap_client(&app, &auth);
    let boxes = match mailboxes(&client).await {
        Ok(b) => b,
        Err(WebmailError::Unauthorized) => return json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
        Err(error) => return json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    let is_trash = boxes
        .iter()
        .any(|b| b.id == payload.mailbox_id && b.role.as_deref() == Some("trash"));
    if !is_trash {
        return json_err(StatusCode::BAD_REQUEST, "Only Trash can be emptied.");
    }
    let ids: Vec<String> = match client
        .get(
            "Email/query",
            json!({"filter": {"inMailbox": payload.mailbox_id}, "limit": 200}),
        )
        .await
    {
        Ok(args) => args
            .get("ids")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default(),
        Err(WebmailError::Unauthorized) => return json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
        Err(error) => return json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    if !ids.is_empty() {
        if let Err(error) = client.get("Email/set", json!({"destroy": ids})).await {
            return json_err(StatusCode::BAD_GATEWAY, &error.user_message());
        }
    }
    let updated = mailboxes(&client).await.unwrap_or_default();
    Json(json!({"ok": true, "mailboxes": map_mailboxes(&updated)})).into_response()
}

#[derive(Deserialize)]
pub struct SwitchAccountPayload {
    account: String,
}

pub async fn api_switch_account(
    State(app): State<Shared>,
    headers: HeaderMap,
    Json(payload): Json<SwitchAccountPayload>,
) -> Response {
    let auth = match authenticate_api(&app, &headers) {
        Ok(auth) => auth,
        Err(response) => return *response,
    };
    if let Err(response) = check_api_csrf(&headers, &auth) {
        return *response;
    }
    let switched = {
        let mut sessions = app
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        sessions.switch(&auth.session_id, payload.account.trim())
    };
    if switched {
        return Json(json!({"ok": true, "switched": true})).into_response();
    }
    let known = app
        .config
        .known_accounts
        .iter()
        .any(|k| k.eq_ignore_ascii_case(payload.account.trim()));
    if known {
        return Json(json!({
            "ok": false,
            "needsLogin": true,
            "url": format!("/login?add=1&address={}", percent_encode(payload.account.trim()))
        }))
        .into_response();
    }
    json_err(StatusCode::BAD_REQUEST, "Unknown account.")
}

pub async fn api_upload(
    State(app): State<Shared>,
    headers: HeaderMap,
    mut multipart: axum::extract::Multipart,
) -> Response {
    let auth = match authenticate_api(&app, &headers) {
        Ok(auth) => auth,
        Err(response) => return *response,
    };
    if let Err(response) = check_api_csrf(&headers, &auth) {
        return *response;
    }
    let client = jmap_client(&app, &auth);
    let mut uploaded = Vec::new();
    let mut total_bytes = 0usize;
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(_) => return json_err(StatusCode::BAD_REQUEST, "Could not read upload."),
        };
        let Some(filename) = field.file_name().map(str::to_string) else {
            continue;
        };
        if filename.is_empty() {
            continue;
        }
        let kind = clean_content_type(field.content_type().unwrap_or(""));
        let data = match field.bytes().await {
            Ok(d) => d.to_vec(),
            Err(_) => return json_err(StatusCode::BAD_REQUEST, "Attachment read failed."),
        };
        if data.is_empty() {
            continue;
        }
        if uploaded.len() >= MAX_ATTACHMENTS
            || data.len() > MAX_ATTACHMENT_BYTES
            || total_bytes + data.len() > MAX_UPLOAD_BYTES
        {
            return json_err(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Attachments are limited to five files, 10 MB each and 20 MB total.",
            );
        }
        total_bytes += data.len();
        let size = data.len();
        let name = safe_attachment_name(&filename);
        match client.upload(&kind, data).await {
            Ok(blob_id) => uploaded.push(json!({
                "blobId": blob_id,
                "name": name,
                "type": kind,
                "size": size
            })),
            Err(WebmailError::Unauthorized) => return json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
            Err(error) => return json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
        }
    }
    Json(json!({"attachments": uploaded})).into_response()
}

#[derive(Deserialize)]
pub struct UploadedAttachment {
    #[serde(rename = "blobId")]
    blob_id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
pub struct ComposeApiPayload {
    #[serde(default, rename = "draftId")]
    draft_id: String,
    #[serde(default)]
    to: String,
    #[serde(default)]
    cc: String,
    #[serde(default)]
    bcc: String,
    #[serde(default)]
    subject: String,
    #[serde(default)]
    body: String,
    #[serde(default, rename = "inReplyTo")]
    in_reply_to: Vec<String>,
    #[serde(default)]
    references: Vec<String>,
    #[serde(default)]
    attachments: Vec<UploadedAttachment>,
}

fn validate_compose_payload(p: &ComposeApiPayload) -> Result<(), &'static str> {
    if p.draft_id.len() > 128
        || p.to.len() > 4_000
        || p.cc.len() > 4_000
        || p.bcc.len() > 4_000
        || p.subject.chars().count() > 255
        || p.subject.chars().any(char::is_control)
        || p.body.len() > 200_000
        || p.attachments.len() > MAX_ATTACHMENTS
        || p.in_reply_to.len() > 10
        || p.references.len() > 30
    {
        return Err("Message fields exceed limits or contain invalid characters.");
    }
    for h in p.in_reply_to.iter().chain(&p.references) {
        if h.len() > 256 || h.chars().any(char::is_control) {
            return Err("Invalid reply header.");
        }
    }
    Ok(())
}

async fn save_draft_jmap(
    client: &JmapClient,
    payload: &ComposeApiPayload,
    identity: &crate::routes::Identity,
) -> Result<(String, Vec<String>), WebmailError> {
    let to_addrs = parse_recipients(&payload.to);
    let cc_addrs = parse_recipients(&payload.cc);
    let bcc_addrs = parse_recipients(&payload.bcc);
    let mut all_rcpt = Vec::new();
    for a in to_addrs.iter().chain(&cc_addrs).chain(&bcc_addrs) {
        if !all_rcpt.iter().any(|x| x == a) {
            all_rcpt.push(a.clone());
        }
    }
    let addr_json = |list: &[String]| -> Vec<Value> {
        list.iter().map(|email| json!({"email": email})).collect()
    };
    let atts: Vec<Value> = payload
        .attachments
        .iter()
        .filter(|a| !a.blob_id.is_empty() && a.blob_id.len() <= 200)
        .map(|a| {
            json!({
                "blobId": a.blob_id,
                "type": clean_content_type(&a.kind),
                "name": safe_attachment_name(&a.name),
                "disposition": "attachment"
            })
        })
        .collect();

    if !payload.draft_id.is_empty() {
        let _ = client
            .get("Email/set", json!({"destroy": [&payload.draft_id]}))
            .await;
    }

    let draft_key = format!("draft-{}", random_u64());
    let mut email_obj = serde_json::Map::new();
    email_obj.insert("mailboxIds".to_string(), json!({(identity.drafts_id.clone()): true}));
    email_obj.insert("keywords".to_string(), json!({"$draft": true, "$seen": true}));
    email_obj.insert("from".to_string(), json!([identity.from.clone()]));
    email_obj.insert("to".to_string(), json!(addr_json(&to_addrs)));
    email_obj.insert("cc".to_string(), json!(addr_json(&cc_addrs)));
    email_obj.insert("bcc".to_string(), json!(addr_json(&bcc_addrs)));
    email_obj.insert("subject".to_string(), json!(payload.subject.clone()));
    email_obj.insert(
        "textBody".to_string(),
        json!([{"partId": "text", "type": "text/plain"}]),
    );
    email_obj.insert(
        "bodyValues".to_string(),
        json!({"text": {"value": payload.body.clone()}}),
    );
    if !payload.in_reply_to.is_empty() {
        email_obj.insert("inReplyTo".to_string(), json!(payload.in_reply_to));
    }
    if !payload.references.is_empty() {
        email_obj.insert("references".to_string(), json!(payload.references));
    }
    if !atts.is_empty() {
        email_obj.insert("attachments".to_string(), json!(atts));
    }

    let args = client
        .get(
            "Email/set",
            json!({"create": {(draft_key.clone()): Value::Object(email_obj)}}),
        )
        .await?;
    if let Some(errs) = args.get("notCreated").and_then(Value::as_object) {
        if !errs.is_empty() {
            return Err(WebmailError::upstream("Draft could not be saved."));
        }
    }
    let id = args
        .get("created")
        .and_then(|c| c.get(&draft_key))
        .and_then(|e| e.get("id"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| WebmailError::upstream("Missing created draft id"))?;
    Ok((id, all_rcpt))
}

pub async fn api_save_draft(
    State(app): State<Shared>,
    headers: HeaderMap,
    Json(payload): Json<ComposeApiPayload>,
) -> Response {
    let auth = match authenticate_api(&app, &headers) {
        Ok(auth) => auth,
        Err(response) => return *response,
    };
    if let Err(response) = check_api_csrf(&headers, &auth) {
        return *response;
    }
    if let Err(msg) = validate_compose_payload(&payload) {
        return json_err(StatusCode::BAD_REQUEST, msg);
    }
    let client = jmap_client(&app, &auth);
    let Some(identity) = identities(&client).await.ok().and_then(|v| v.into_iter().next()) else {
        return json_err(StatusCode::BAD_GATEWAY, "No sender identity configured.");
    };
    if identity.drafts_id.is_empty() {
        return json_err(StatusCode::BAD_GATEWAY, "Account has no Drafts mailbox.");
    }
    match save_draft_jmap(&client, &payload, &identity).await {
        Ok((draft_id, _)) => {
            let boxes = mailboxes(&client).await.unwrap_or_default();
            Json(json!({
                "ok": true,
                "draftId": draft_id,
                "mailboxes": map_mailboxes(&boxes)
            }))
            .into_response()
        }
        Err(WebmailError::Unauthorized) => json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
        Err(error) => json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
    }
}

pub async fn api_send(
    State(app): State<Shared>,
    headers: HeaderMap,
    Json(payload): Json<ComposeApiPayload>,
) -> Response {
    let auth = match authenticate_api(&app, &headers) {
        Ok(auth) => auth,
        Err(response) => return *response,
    };
    if let Err(response) = check_api_csrf(&headers, &auth) {
        return *response;
    }
    if let Err(msg) = validate_compose_payload(&payload) {
        return json_err(StatusCode::BAD_REQUEST, msg);
    }
    let client = jmap_client(&app, &auth);
    let Some(identity) = identities(&client).await.ok().and_then(|v| v.into_iter().next()) else {
        return json_err(StatusCode::BAD_GATEWAY, "No sender identity configured.");
    };
    if identity.drafts_id.is_empty() || identity.sent_id.is_empty() {
        return json_err(StatusCode::BAD_GATEWAY, "Account has no Drafts or Sent mailbox.");
    }
    let (email_id, recipients) = match save_draft_jmap(&client, &payload, &identity).await {
        Ok(res) => res,
        Err(WebmailError::Unauthorized) => return json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
        Err(error) => return json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    if recipients.is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "Enter at least one valid recipient.");
    }
    let rcpt: Vec<Value> = recipients.iter().map(|e| json!({"email": e})).collect();
    let sent_key = format!("mailboxIds/{}", identity.sent_id);
    let drafts_key = format!("mailboxIds/{}", identity.drafts_id);
    let submit = json!({
        "create": {
            "submit-1": {
                "emailId": email_id,
                "identityId": identity.id,
                "envelope": {
                    "mailFrom": {"email": identity.email.clone()},
                    "rcptTo": rcpt
                }
            }
        },
        "onSuccessUpdateEmail": {
            "#submit-1": {
                (sent_key): true,
                (drafts_key): null,
                "keywords/$draft": null
            }
        }
    });
    match client
        .get_using(
            "EmailSubmission/set",
            submit,
            &["urn:ietf:params:jmap:submission"],
        )
        .await
    {
        Ok(args) => {
            if let Some(errs) = args.get("notCreated").and_then(Value::as_object) {
                if !errs.is_empty() {
                    return json_err(
                        StatusCode::BAD_GATEWAY,
                        "Message could not be sent. Saved in Drafts.",
                    );
                }
            }
            let boxes = mailboxes(&client).await.unwrap_or_default();
            Json(json!({"ok": true, "mailboxes": map_mailboxes(&boxes)})).into_response()
        }
        Err(WebmailError::Unauthorized) => json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
        Err(error) => json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
    }
}

#[derive(Deserialize)]
pub struct FolderApiPayload {
    op: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
}

pub async fn api_folder(
    State(app): State<Shared>,
    headers: HeaderMap,
    Json(payload): Json<FolderApiPayload>,
) -> Response {
    let auth = match authenticate_api(&app, &headers) {
        Ok(auth) => auth,
        Err(response) => return *response,
    };
    if let Err(response) = check_api_csrf(&headers, &auth) {
        return *response;
    }
    let client = jmap_client(&app, &auth);
    let name = payload.name.trim();
    let req = match payload.op.as_str() {
        "create" => {
            if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
                return json_err(StatusCode::BAD_REQUEST, "Enter a valid folder name.");
            }
            json!({"create": {"new-folder": {"name": name}}})
        }
        "rename" => {
            if payload.id.is_empty()
                || name.is_empty()
                || name.chars().count() > 64
                || name.chars().any(char::is_control)
            {
                return json_err(StatusCode::BAD_REQUEST, "Enter a valid folder and name.");
            }
            json!({"update": {(payload.id): {"name": name}}})
        }
        "delete" => {
            if payload.id.is_empty() {
                return json_err(StatusCode::BAD_REQUEST, "Choose a folder to delete.");
            }
            json!({"destroy": [payload.id], "onDestroyRemoveEmails": false})
        }
        _ => return json_err(StatusCode::BAD_REQUEST, "Unknown folder operation."),
    };
    match client.get("Mailbox/set", req).await {
        Ok(args) => {
            if let Some(errs) = args.get("notDestroyed").and_then(Value::as_object) {
                if !errs.is_empty() {
                    return json_err(
                        StatusCode::BAD_REQUEST,
                        "Move messages out of this folder before deleting it.",
                    );
                }
            }
            let boxes = mailboxes(&client).await.unwrap_or_default();
            Json(json!({"ok": true, "mailboxes": map_mailboxes(&boxes)})).into_response()
        }
        Err(WebmailError::Unauthorized) => json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
        Err(error) => json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
    }
}

#[derive(Deserialize)]
pub struct IdentityApiPayload {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    signature: String,
}

pub async fn api_identity(
    State(app): State<Shared>,
    headers: HeaderMap,
    Json(payload): Json<IdentityApiPayload>,
) -> Response {
    let auth = match authenticate_api(&app, &headers) {
        Ok(auth) => auth,
        Err(response) => return *response,
    };
    if let Err(response) = check_api_csrf(&headers, &auth) {
        return *response;
    }
    let name = payload.name.trim();
    if payload.id.is_empty()
        || name.chars().count() > 80
        || name.chars().any(char::is_control)
        || payload.signature.len() > 2000
    {
        return json_err(StatusCode::BAD_REQUEST, "Invalid sender name or signature.");
    }
    let client = jmap_client(&app, &auth);
    let update = json!({
        "update": {
            (payload.id): {
                "name": name,
                "textSignature": payload.signature
            }
        }
    });
    match client
        .get_using(
            "Identity/set",
            update,
            &["urn:ietf:params:jmap:submission"],
        )
        .await
    {
        Ok(_) => Json(json!({"ok": true})).into_response(),
        Err(WebmailError::Unauthorized) => json_err(StatusCode::UNAUTHORIZED, "Sign in again."),
        Err(error) => json_err(StatusCode::BAD_GATEWAY, &error.user_message()),
    }
}

pub fn app_shell_html(brand: &str, csrf: &str) -> String {
    let brand_esc = escape_html(brand);
    let csrf_esc = escape_html(csrf);
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex, nofollow">
<meta name="referrer" content="no-referrer">
<title>{brand_esc}</title>
<link rel="stylesheet" href="/assets/style.css">
</head>
<body class="app-body" data-csrf="{csrf_esc}">
<div id="app" class="app-shell">
  <div class="boot-state">Loading mailbox...</div>
</div>
<noscript><main class="failure"><div class="panel"><h1>JavaScript required</h1><p>Enable JavaScript in your browser to use the interactive mail client.</p></div></main></noscript>
<script src="/assets/client.js" defer></script>
</body>
</html>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_payload_validation_enforces_limits() {
        let valid = ComposeApiPayload {
            draft_id: "d1".into(),
            to: "a@example.com".into(),
            cc: String::new(),
            bcc: String::new(),
            subject: "Hello".into(),
            body: "World".into(),
            in_reply_to: vec!["<msg@example.com>".into()],
            references: vec!["<msg@example.com>".into()],
            attachments: Vec::new(),
        };
        assert!(validate_compose_payload(&valid).is_ok());

        let bad_subj = ComposeApiPayload {
            subject: "Bad\r\nHeader".into(),
            ..valid
        };
        assert!(validate_compose_payload(&bad_subj).is_err());
    }
}
