use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::{ConnectInfo, Form, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::{json, Value};
use zeroize::Zeroizing;

use crate::assets::{CSS, PLEX_SANS};
use crate::config::Config;
use crate::error::WebmailError;
use crate::html::escape_html;
use crate::jmap::{basic_auth, JmapClient};
use crate::sanitize::{block_images, block_links, resolve_cid, sanitize_mail_html};
use crate::session::{random_token, random_u64, tokens_match, Active, Sessions};
use crate::templates::{default_template_for_address, find_template, TEMPLATES};
use crate::views::{bar, document, notice, CLIENT_JS};

pub struct App {
    pub config: Config,
    pub http: reqwest::Client,
    pub sessions: Mutex<Sessions>,
    pub session_locks: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    pub attempts: Mutex<HashMap<IpAddr, (u32, Instant)>>,
    pub bans: Mutex<HashMap<IpAddr, Instant>>,
}

type Shared = Arc<App>;

const PAGE_SIZE: u64 = 25;
const MAX_BODY_BYTES: usize = 524_288;
const MAX_ATTACHMENTS: usize = 5;
const MAX_ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;
const MAX_UPLOAD_BYTES: usize = 20 * 1024 * 1024;
const MAX_MULTIPART_BYTES: usize = MAX_UPLOAD_BYTES + 1024 * 1024;
const LOGIN_WINDOW: Duration = Duration::from_secs(600);
const LOGIN_MAX_FAILURES: u32 = 8;

fn session_cookie_name(secure: bool) -> &'static str {
    if secure {
        "__Host-meskd_mail_session"
    } else {
        "meskd_mail_session"
    }
}

fn login_csrf_cookie_name(secure: bool) -> &'static str {
    if secure {
        "__Host-meskd_mail_csrf"
    } else {
        "meskd_mail_csrf"
    }
}

pub fn build(config: Config) -> Router {
    let app = Arc::new(App {
        http: reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("reqwest client"),
        sessions: Mutex::new(Sessions::new(&config)),
        session_locks: Mutex::new(HashMap::new()),
        attempts: Mutex::new(HashMap::new()),
        bans: Mutex::new(HashMap::new()),
        config,
    });
    let guard_state = app.clone();
    let header_state = app.clone();
    let post_state = app.clone();
    Router::new()
        .route("/", get(root))
        .route("/login", get(login_page).post(login))
        .route("/logout", post(logout))
        .route("/logout-all", post(logout_all))
        .route("/account/switch", post(switch_account))
        .route("/inbox", get(inbox))
        .route("/search", get(global_search))
        .route("/mailbox/{id}", get(mailbox))
        .route("/mailbox/{id}/bulk", post(bulk_action))
        .route("/mailbox/{id}/empty-trash", post(empty_trash))
        .route("/folders/create", post(create_folder))
        .route("/folders/rename", post(rename_folder))
        .route("/folders/delete", post(delete_folder))
        .route("/message/{id}", get(message))
        .route("/message/{id}/load-images", post(load_images))
        .route("/message/{id}/open-link", post(open_link))
        .route("/message/{id}/action", post(action))
        .route(
            "/compose",
            get(compose_page)
                .post(compose)
                .layer(axum::extract::DefaultBodyLimit::max(MAX_MULTIPART_BYTES)),
        )
        .route("/jmap/download/{account}/{blob}/{name}", get(download))
        .route("/assets/style.css", get(style_css))
        .route("/assets/client.js", get(client_js))
        .route("/assets/plex-sans-latin.woff2", get(plex_font))
        .route("/healthz", get(health))
        .with_state(app)
        .layer(axum::extract::DefaultBodyLimit::max(256 * 1024))
        .layer(axum::middleware::from_fn_with_state(
            guard_state,
            honeypot_guard,
        ))
        .layer(axum::middleware::from_fn_with_state(
            header_state,
            security_headers,
        ))
        .layer(axum::middleware::from_fn_with_state(
            post_state,
            guard_posts,
        ))
}

async fn security_headers(
    State(app): State<Shared>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    if !headers.contains_key(header::HeaderName::from_static("content-security-policy")) {
        headers.insert(
            header::HeaderName::from_static("content-security-policy"),
            HeaderValue::from_static(
                "default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self' data:; script-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'",
            ),
        );
    }
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    if app.config.secure_cookies {
        headers.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, private"),
    );
    headers.insert(
        header::HeaderName::from_static("cross-origin-opener-policy"),
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        header::HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=()"),
    );
    response
}

async fn guard_posts(
    State(app): State<Shared>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    if request.method() != axum::http::Method::POST {
        return next.run(request).await;
    }
    if !same_origin(&request) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let cookie_name = session_cookie_name(app.config.secure_cookies);
    let session_key = cookie(request.headers(), cookie_name);
    if let Some(key) = session_key {
        let lock = {
            let mut locks = app
                .session_locks
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if locks.len() > 256 {
                locks.retain(|_, mutex| Arc::strong_count(mutex) > 1);
            }
            locks
                .entry(key)
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
                .clone()
        };
        let Ok(_permit) = tokio::time::timeout(Duration::from_secs(15), lock.lock()).await else {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        };
        return next.run(request).await;
    }
    next.run(request).await
}

fn same_origin(request: &axum::extract::Request) -> bool {
    let headers = request.headers();
    if let Some(site) = headers
        .get("sec-fetch-site")
        .and_then(|value| value.to_str().ok())
    {
        if site != "same-origin" && site != "none" {
            return false;
        }
    }
    if let Some(origin) = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
    {
        if origin == "null" {
            return true;
        }
        let host = headers
            .get(header::HOST)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("");
        let origin_host = origin
            .split("://")
            .nth(1)
            .unwrap_or("")
            .trim_end_matches('/');
        if !host.is_empty() && !origin_host.eq_ignore_ascii_case(host) {
            return false;
        }
    }
    true
}

fn peer_ip(request: &axum::extract::Request) -> Option<IpAddr> {
    request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(address)| address.ip())
}

fn client_ip(headers: &HeaderMap, peer: IpAddr) -> IpAddr {
    if !peer.is_loopback() {
        return peer;
    }
    if let Some(value) = headers
        .get("cf-connecting-ip")
        .and_then(|value| value.to_str().ok())
    {
        if let Ok(ip) = value.trim().parse::<IpAddr>() {
            return ip;
        }
    }
    if let Some(value) = headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
    {
        for raw in value.split(',').rev() {
            if let Ok(ip) = raw.trim().parse::<IpAddr>() {
                if !ip.is_loopback() {
                    return ip;
                }
            }
        }
    }
    peer
}

fn ban_key(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(v4) => IpAddr::V4(v4),
        IpAddr::V6(v6) => {
            let s = v6.segments();
            IpAddr::V6(std::net::Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
    }
}

fn banned(app: &App, ip: IpAddr) -> bool {
    let key = ban_key(ip);
    let mut bans = app
        .bans
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let now = Instant::now();
    bans.retain(|_, until| *until > now);
    bans.contains_key(&key)
}

fn ban(app: &App, ip: IpAddr) {
    if !bannable(ip) {
        tracing::warn!(%ip, "decoy or honeypot hit from a private address; not banning");
        return;
    }
    let key = ban_key(ip);
    let until = Instant::now() + Duration::from_secs(app.config.ban_minutes.saturating_mul(60));
    app.bans
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(key, until);
}

fn bannable(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !(v4.is_private() || v4.is_loopback() || v4.is_link_local()),
        IpAddr::V6(v6) => !(v6.is_loopback() || v6.is_unique_local()),
    }
}

fn decoy_path(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    const MARKERS: [&str; 24] = [
        "/admin",
        "/administrator",
        "/wp-admin",
        "/wp-login",
        "/wp-content",
        "/phpmyadmin",
        "/pma",
        "/server-status",
        "/actuator",
        "/console",
        "/manager/html",
        "/cgi-bin",
        "/xmlrpc.php",
        "/config",
        "/backup",
        "/db.php",
        "/shell.php",
        "/login.php",
        "/owa/",
        "/autodiscover",
        "/.env",
        "/.git",
        "/.ssh",
        "/.aws",
    ];
    MARKERS.iter().any(|marker| {
        path == *marker
            || path.starts_with(&format!("{marker}/"))
            || path.starts_with(&format!("{marker}."))
    })
}

fn is_honeypot(username: &str, honeypots: &[String]) -> bool {
    let username = username.trim().to_ascii_lowercase();
    !username.is_empty() && honeypots.contains(&username)
}

async fn honeypot_guard(
    State(app): State<Shared>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let Some(peer) = peer_ip(&request) else {
        return next.run(request).await;
    };
    let ip = client_ip(request.headers(), peer);
    if banned(&app, ip) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if decoy_path(request.uri().path()) {
        ban(&app, ip);
        tracing::warn!(path = request.uri().path(), "decoy path {ip} banned");
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}

async fn health() -> &'static str {
    "ok"
}

async fn root() -> Redirect {
    Redirect::to("/inbox")
}

async fn style_css() -> Response {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], CSS).into_response()
}

async fn client_js() -> Response {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        CLIENT_JS,
    )
        .into_response()
}

async fn plex_font() -> Response {
    ([(header::CONTENT_TYPE, "font/woff2")], PLEX_SANS).into_response()
}

fn session_of(app: &App, id: &str) -> Option<Active> {
    let mut sessions = app
        .sessions
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    sessions.active(id)
}

async fn authenticate(app: &App, headers: &HeaderMap) -> Result<Active, Response> {
    let cookie_name = session_cookie_name(app.config.secure_cookies);
    let session_id = cookie(headers, cookie_name);
    session_id
        .as_deref()
        .and_then(|id| session_of(app, id))
        .ok_or_else(|| Redirect::to("/login").into_response())
}

fn jmap_client(app: &App, auth: &Active) -> JmapClient {
    JmapClient::from_session(&app.http, &auth.username, &auth.password, auth.jmap.clone())
}

fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    raw.split(';').find_map(|part| {
        let (key, value) = part.trim().split_once('=')?;
        (key == name && !value.is_empty()).then(|| value.to_string())
    })
}

fn set_cookie(name: &str, value: &str, secure: bool, max_age: Option<u64>) -> String {
    let mut cookie = format!("{name}={value}; Path=/; HttpOnly; SameSite=Strict");
    if secure {
        cookie.push_str("; Secure");
    }
    if let Some(age) = max_age {
        cookie.push_str(&format!("; Max-Age={age}"));
    }
    cookie
}

fn with_cookies(mut response: Response, cookies: &[String]) -> Response {
    let headers = response.headers_mut();
    for value in cookies {
        if let Ok(header) = HeaderValue::from_str(value) {
            headers.append(header::SET_COOKIE, header);
        }
    }
    response
}

fn failure(app: &App, status: StatusCode, message: &str) -> Response {
    let body = format!(
        "{}<main class=\"failure\"><div class=\"panel\"><h1>Something went wrong</h1><p>{}</p><p><a class=\"btn\" href=\"/inbox\">Back to mail</a></p></div></main>",
        bar(&app.config.brand, None),
        escape_html(message)
    );
    (status, Html(document("Error", &app.config.brand, &body))).into_response()
}

#[derive(Deserialize, Default)]
struct LoginQuery {
    add: Option<String>,
    address: Option<String>,
}

async fn login_page(
    State(app): State<Shared>,
    headers: HeaderMap,
    Query(query): Query<LoginQuery>,
) -> Response {
    let signed_in = authenticate(&app, &headers).await.is_ok();
    let add = query.add.is_some() && signed_in;
    let csrf_name = login_csrf_cookie_name(app.config.secure_cookies);
    let csrf_token = cookie(&headers, csrf_name).unwrap_or_else(random_token);
    let visible_accounts: &[String] = if add {
        &app.config.known_accounts
    } else {
        &[]
    };
    let html = document(
        if add { "Add account" } else { "Sign in" },
        &app.config.brand,
        &login_body(
            &app.config.brand,
            &csrf_token,
            None,
            add,
            query.address.as_deref(),
            visible_accounts,
        ),
    );
    let response = Html(html).into_response();
    with_cookies(
        response,
        &[set_cookie(
            csrf_name,
            &csrf_token,
            app.config.secure_cookies,
            Some(1800),
        )],
    )
}

fn login_body(
    brand: &str,
    csrf: &str,
    error: Option<&str>,
    add: bool,
    address: Option<&str>,
    accounts: &[String],
) -> String {
    let error = error
        .map(|text| format!("<p class=\"error\">{}</p>", escape_html(text)))
        .unwrap_or_default();
    let heading = if add { "Add an account" } else { "Sign in" };
    let lede = if add {
        "Sign in to another mailbox. Your active session stays open."
    } else {
        "Enter your mailbox address and password."
    };
    let picks = if accounts.is_empty() {
        String::new()
    } else {
        let links: String = accounts
            .iter()
            .map(|account| {
                format!(
                    "<a href=\"/login?add=1&amp;address={}\">{}</a>",
                    percent_encode(account),
                    escape_html(account)
                )
            })
            .collect();
        format!("<div class=\"account-picks\" aria-label=\"Mailbox accounts\">{links}</div>")
    };
    format!(
        "{}<main class=\"auth\"><div class=\"panel\"><h1>{}</h1><p class=\"lede\">{}</p>{error}{picks}<form method=\"post\" action=\"/login\"><input type=\"hidden\" name=\"csrf\" value=\"{}\"><input type=\"hidden\" name=\"add\" value=\"{}\"><label class=\"field\"><span>Email address</span><input type=\"email\" name=\"username\" autocomplete=\"username\" value=\"{}\" required autofocus></label><label class=\"field\"><span>Password</span><input type=\"password\" name=\"password\" autocomplete=\"current-password\" required></label><button class=\"btn btn-primary\" type=\"submit\">Sign in</button></form><p class=\"hint\">Private mailbox access. Credentials stay in memory for the current session only.</p></div></main>",
        bar(brand, None),
        escape_html(heading),
        escape_html(lede),
        escape_html(csrf),
        if add { "1" } else { "0" },
        escape_html(address.unwrap_or(""))
    )
}

#[derive(Deserialize)]
struct LoginForm {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    add: String,
    username: String,
    password: String,
}

fn attempts(app: &App) -> std::sync::MutexGuard<'_, HashMap<IpAddr, (u32, Instant)>> {
    app.attempts
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn login_blocked(app: &App, ip: IpAddr) -> bool {
    let key = ban_key(ip);
    let attempts = attempts(app);
    match attempts.get(&key) {
        Some((count, since)) => *count >= LOGIN_MAX_FAILURES && since.elapsed() < LOGIN_WINDOW,
        None => false,
    }
}

fn record_failure(app: &App, ip: IpAddr) {
    let key = ban_key(ip);
    let mut attempts = attempts(app);
    attempts.retain(|_, (_, since)| since.elapsed() < LOGIN_WINDOW);
    let entry = attempts.entry(key).or_insert((0, Instant::now()));
    if entry.1.elapsed() >= LOGIN_WINDOW {
        *entry = (0, Instant::now());
    }
    entry.0 = entry.0.saturating_add(1);
}

fn clear_failures(app: &App, ip: IpAddr) {
    attempts(app).remove(&ban_key(ip));
}

fn login_error_response(
    app: &App,
    status: StatusCode,
    message: &str,
    add: bool,
    address: Option<&str>,
) -> Response {
    let csrf_name = login_csrf_cookie_name(app.config.secure_cookies);
    let fresh_csrf = random_token();
    let html = document(
        "Sign in",
        &app.config.brand,
        &login_body(&app.config.brand, &fresh_csrf, Some(message), add, address, &[]),
    );
    let response = (status, Html(html)).into_response();
    with_cookies(
        response,
        &[set_cookie(
            csrf_name,
            &fresh_csrf,
            app.config.secure_cookies,
            Some(1800),
        )],
    )
}

async fn login(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Form(form): Form<LoginForm>,
) -> Response {
    let ip = client_ip(&headers, peer.ip());
    let add = form.add == "1";
    if login_blocked(&app, ip) {
        let mut response = login_error_response(
            &app,
            StatusCode::TOO_MANY_REQUESTS,
            "Too many attempts. Wait ten minutes and try again.",
            add,
            None,
        );
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from_static("600"));
        return response;
    }
    let csrf_name = login_csrf_cookie_name(app.config.secure_cookies);
    let expected_csrf = cookie(&headers, csrf_name).unwrap_or_default();
    if expected_csrf.is_empty() || !tokens_match(&expected_csrf, &form.csrf) {
        return login_error_response(
            &app,
            StatusCode::FORBIDDEN,
            "That sign-in form expired. Reload and try again.",
            add,
            Some(form.username.trim()),
        );
    }
    let username = form.username.trim().to_string();
    if is_honeypot(&username, &app.config.honeypots) {
        ban(&app, ip);
        tracing::warn!("honeypot login {ip} banned");
        return StatusCode::FORBIDDEN.into_response();
    }
    if username.len() > 254 || form.password.is_empty() || form.password.len() > 256 {
        record_failure(&app, ip);
        return login_error_response(
            &app,
            StatusCode::BAD_REQUEST,
            "Enter a valid address and password.",
            add,
            None,
        );
    }
    match JmapClient::connect(&app.http, &app.config.jmap_url, &username, &form.password).await {
        Ok(client) => {
            clear_failures(&app, ip);
            let jmap = client.session_info().clone();
            let password = Zeroizing::new(form.password);
            let session_name = session_cookie_name(app.config.secure_cookies);
            let previous = if add {
                cookie(&headers, session_name)
            } else {
                None
            };
            let new_session_id = {
                let mut sessions = app
                    .sessions
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                sessions.login_and_rotate(previous.as_deref(), username, password, jmap)
            };
            let secure = app.config.secure_cookies;
            let response = Redirect::to("/inbox").into_response();
            with_cookies(
                response,
                &[
                    set_cookie(session_name, &new_session_id, secure, None),
                    set_cookie(csrf_name, "", secure, Some(0)),
                ],
            )
        }
        Err(WebmailError::Unauthorized) => {
            record_failure(&app, ip);
            login_error_response(
                &app,
                StatusCode::UNAUTHORIZED,
                "That address or password was not accepted.",
                add,
                Some(&username),
            )
        }
        Err(error) => {
            tracing::warn!("login failed: {error}");
            record_failure(&app, ip);
            login_error_response(
                &app,
                StatusCode::BAD_GATEWAY,
                "The mail server is not reachable. Try again shortly.",
                add,
                Some(&username),
            )
        }
    }
}

#[derive(Deserialize)]
struct CsrfForm {
    csrf: String,
}

async fn logout(
    State(app): State<Shared>,
    headers: HeaderMap,
    Form(form): Form<CsrfForm>,
) -> Response {
    let mut clear_cookie = false;
    let mut remaining = 0usize;
    if let Ok(auth) = authenticate(&app, &headers).await {
        if tokens_match(&auth.csrf, &form.csrf) {
            let mut sessions = app
                .sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match sessions.remove_active(&auth.session_id) {
                Some(count) => remaining = count,
                None => clear_cookie = true,
            }
        }
    }
    if remaining > 0 {
        return Redirect::to("/inbox").into_response();
    }
    let response = Redirect::to("/login").into_response();
    if clear_cookie {
        let secure = app.config.secure_cookies;
        with_cookies(
            response,
            &[set_cookie(session_cookie_name(secure), "", secure, Some(0))],
        )
    } else {
        response
    }
}

async fn logout_all(
    State(app): State<Shared>,
    headers: HeaderMap,
    Form(form): Form<CsrfForm>,
) -> Response {
    if let Ok(auth) = authenticate(&app, &headers).await {
        if tokens_match(&auth.csrf, &form.csrf) {
            let mut sessions = app
                .sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            sessions.destroy_browser(&auth.session_id);
        }
    }
    let secure = app.config.secure_cookies;
    with_cookies(
        Redirect::to("/login").into_response(),
        &[set_cookie(session_cookie_name(secure), "", secure, Some(0))],
    )
}

#[derive(Deserialize)]
struct SwitchForm {
    csrf: String,
    account: String,
}

async fn switch_account(
    State(app): State<Shared>,
    headers: HeaderMap,
    Form(form): Form<SwitchForm>,
) -> Response {
    let Ok(auth) = authenticate(&app, &headers).await else {
        return Redirect::to("/login").into_response();
    };
    if !tokens_match(&auth.csrf, &form.csrf) {
        return failure(&app, StatusCode::FORBIDDEN, "That form expired. Reload the page.");
    }
    let switched = {
        let mut sessions = app
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        sessions.switch(&auth.session_id, &form.account)
    };
    if switched {
        return Redirect::to("/inbox").into_response();
    }
    let known = app
        .config
        .known_accounts
        .iter()
        .any(|known| known.eq_ignore_ascii_case(form.account.trim()));
    if known {
        return Redirect::to(&format!(
            "/login?add=1&address={}",
            percent_encode(form.account.trim())
        ))
        .into_response();
    }
    failure(&app, StatusCode::BAD_REQUEST, "Unknown account.")
}

#[derive(Deserialize, Default)]
struct PageQuery {
    #[serde(default)]
    page: u64,
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    tag: Option<String>,
}

struct MailboxInfo {
    id: String,
    name: String,
    role: Option<String>,
    unread: u64,
    total: u64,
}

async fn mailboxes(client: &JmapClient) -> Result<Vec<MailboxInfo>, WebmailError> {
    let result = client.get("Mailbox/get", json!({})).await?;
    let list = result
        .get("list")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut boxes: Vec<MailboxInfo> = list
        .iter()
        .map(|mailbox| MailboxInfo {
            id: text(mailbox, "id"),
            name: text(mailbox, "name"),
            role: mailbox
                .get("role")
                .and_then(Value::as_str)
                .map(str::to_string),
            unread: number(mailbox, "unreadEmails"),
            total: number(mailbox, "totalEmails"),
        })
        .collect();
    let order = ["inbox", "drafts", "sent", "archive", "junk", "trash"];
    boxes.sort_by_key(|mailbox| {
        let role = mailbox.role.as_deref().unwrap_or("");
        let position = order
            .iter()
            .position(|entry| *entry == role)
            .unwrap_or(order.len());
        (position, mailbox.name.clone())
    });
    Ok(boxes)
}

async fn inbox(
    State(app): State<Shared>,
    headers: HeaderMap,
    Query(query): Query<PageQuery>,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let client = jmap_client(&app, &auth);
    let boxes = match mailboxes(&client).await {
        Ok(boxes) => boxes,
        Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
        Err(error) => return failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    let inbox_id = boxes
        .iter()
        .find(|mailbox| mailbox.role.as_deref() == Some("inbox"))
        .or_else(|| boxes.first())
        .map(|mailbox| mailbox.id.clone())
        .unwrap_or_else(|| "a".to_string());
    list_view(
        &app,
        &auth,
        &client,
        &boxes,
        Some(&inbox_id),
        query.page,
        query.q.as_deref(),
        query.tag.as_deref(),
    )
    .await
}

async fn mailbox(
    State(app): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<PageQuery>,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let client = jmap_client(&app, &auth);
    let boxes = match mailboxes(&client).await {
        Ok(boxes) => boxes,
        Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
        Err(error) => return failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    if !boxes.iter().any(|mailbox| mailbox.id == id) {
        return failure(&app, StatusCode::NOT_FOUND, "That mailbox does not exist.");
    }
    list_view(
        &app,
        &auth,
        &client,
        &boxes,
        Some(&id),
        query.page,
        query.q.as_deref(),
        query.tag.as_deref(),
    )
    .await
}

async fn global_search(
    State(app): State<Shared>,
    headers: HeaderMap,
    Query(query): Query<PageQuery>,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let client = jmap_client(&app, &auth);
    let boxes = match mailboxes(&client).await {
        Ok(boxes) => boxes,
        Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
        Err(error) => return failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    list_view(
        &app,
        &auth,
        &client,
        &boxes,
        None,
        query.page,
        query.q.as_deref(),
        query.tag.as_deref(),
    )
    .await
}

fn build_search_filter(mailbox_id: Option<&str>, q: Option<&str>, tag: Option<&str>) -> Value {
    let mut filter = serde_json::Map::new();
    if let Some(id) = mailbox_id {
        filter.insert("inMailbox".to_string(), json!(id));
    }
    if let Some(raw) = q.map(str::trim).filter(|s| !s.is_empty()) {
        let mut free_text = Vec::new();
        for token in raw.split_whitespace() {
            if let Some(val) = token.strip_prefix("from:").filter(|v| !v.is_empty()) {
                filter.insert("from".to_string(), json!(val));
            } else if let Some(val) = token.strip_prefix("to:").filter(|v| !v.is_empty()) {
                filter.insert("to".to_string(), json!(val));
            } else if let Some(val) = token.strip_prefix("subject:").filter(|v| !v.is_empty()) {
                filter.insert("subject".to_string(), json!(val));
            } else if token.eq_ignore_ascii_case("has:attachment") {
                filter.insert("hasAttachment".to_string(), json!(true));
            } else {
                free_text.push(token);
            }
        }
        if !free_text.is_empty() {
            filter.insert("text".to_string(), json!(free_text.join(" ")));
        }
    }
    match tag.unwrap_or("") {
        "unread" => {
            filter.insert("notKeyword".to_string(), json!("$seen"));
        }
        "starred" => {
            filter.insert("hasKeyword".to_string(), json!("$flagged"));
        }
        "open" => {
            filter.insert("hasKeyword".to_string(), json!("$ticket_open"));
        }
        "waiting" => {
            filter.insert("hasKeyword".to_string(), json!("$ticket_waiting"));
        }
        "closed" => {
            filter.insert("hasKeyword".to_string(), json!("$ticket_closed"));
        }
        _ => {}
    }
    Value::Object(filter)
}

#[allow(clippy::too_many_arguments)]
async fn list_view(
    app: &App,
    auth: &Active,
    client: &JmapClient,
    boxes: &[MailboxInfo],
    mailbox_id: Option<&str>,
    page: u64,
    q: Option<&str>,
    tag: Option<&str>,
) -> Response {
    let search = q.map(str::trim).filter(|value| !value.is_empty());
    let filter = build_search_filter(mailbox_id, search, tag);
    let position = page.saturating_mul(PAGE_SIZE);
    let query = json!({
        "filter": filter,
        "sort": [{"property": "receivedAt", "isAscending": false}],
        "position": position,
        "limit": PAGE_SIZE,
        "collapseThreads": true,
        "calculateTotal": true
    });
    let query_args = match client.get("Email/query", query).await {
        Ok(args) => args,
        Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
        Err(error) => return failure(app, StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    let ids: Vec<String> = query_args
        .get("ids")
        .and_then(Value::as_array)
        .map(|ids| {
            ids.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let total = query_args.get("total").and_then(Value::as_u64).unwrap_or(0);
    let mut emails = Vec::new();
    if !ids.is_empty() {
        let get = json!({
            "ids": ids,
            "properties": ["id", "from", "to", "subject", "preview", "receivedAt", "keywords", "hasAttachment"],
            "bodyProperties": []
        });
        match client.get("Email/get", get).await {
            Ok(args) => {
                emails = args
                    .get("list")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
            }
            Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
            Err(error) => return failure(app, StatusCode::BAD_GATEWAY, &error.user_message()),
        }
    }
    let active_box = mailbox_id.and_then(|id| boxes.iter().find(|b| b.id == id));
    let role = active_box.and_then(|b| b.role.as_deref());
    let show_to = matches!(role, Some("sent") | Some("drafts"));
    let is_trash = role == Some("trash");
    let heading = match (active_box, tag) {
        (Some(b), _) => b.name.clone(),
        (None, Some("open")) => "Tickets: Open".to_string(),
        (None, Some("waiting")) => "Tickets: Waiting".to_string(),
        (None, Some("closed")) => "Tickets: Closed".to_string(),
        (None, Some("unread")) => "Unread".to_string(),
        (None, Some("starred")) => "Starred".to_string(),
        (None, _) => "Search results".to_string(),
    };
    let last = position.saturating_add(PAGE_SIZE).min(total);
    let base_href = match mailbox_id {
        Some(id) => format!("/mailbox/{}", escape_html(id)),
        None => "/search".to_string(),
    };
    let mut qs = String::new();
    if let Some(text) = search {
        qs.push_str(&format!("&q={}", percent_encode(text)));
    }
    if let Some(t) = tag.filter(|v| !v.is_empty()) {
        qs.push_str(&format!("&tag={}", percent_encode(t)));
    }
    let pager = if total > PAGE_SIZE {
        let previous = if page > 0 {
            format!("<a href=\"{base_href}?page={}{qs}\">Newer</a>", page - 1)
        } else {
            String::new()
        };
        let next = if last < total {
            format!("<a href=\"{base_href}?page={}{qs}\">Older</a>", page + 1)
        } else {
            String::new()
        };
        format!(
            "<span class=\"pager\">{previous} {}-{last} of {total} {next}</span>",
            position.saturating_add(1)
        )
    } else {
        String::new()
    };
    let mut rows = String::new();
    for email in &emails {
        rows.push_str(&email_row(email, show_to, mailbox_id.is_some()));
    }
    if rows.is_empty() {
        let empty_msg = if search.is_some() {
            "No messages match your search."
        } else {
            "No messages here."
        };
        rows.push_str(&format!("<li class=\"empty\">{empty_msg}</li>"));
    }
    let search_form = format!(
        "<form class=\"search\" method=\"get\" action=\"{base_href}\">{tag_hidden}<label class=\"sr\" for=\"mail-search\">Filter messages</label><input id=\"mail-search\" type=\"search\" name=\"q\" value=\"{value}\" placeholder=\"Filter (from:, to:, subject:, has:attachment)\"><button class=\"btn\" type=\"submit\">Filter</button>{clear}</form>",
        tag_hidden = tag
            .filter(|v| !v.is_empty())
            .map(|t| format!("<input type=\"hidden\" name=\"tag\" value=\"{}\">", escape_html(t)))
            .unwrap_or_default(),
        value = escape_html(search.unwrap_or("")),
        clear = if search.is_some() {
            format!("<a class=\"btn\" href=\"{base_href}\">Clear</a>")
        } else {
            String::new()
        }
    );
    let empty_trash_btn = if is_trash && total > 0 {
        format!(
            "<form method=\"post\" action=\"/mailbox/{}/empty-trash\"><input type=\"hidden\" name=\"csrf\" value=\"{}\"><button class=\"btn btn-danger btn-sm\" type=\"submit\">Empty trash</button></form>",
            escape_html(mailbox_id.unwrap_or("")),
            escape_html(&auth.csrf)
        )
    } else {
        String::new()
    };
    let list_body = if let Some(mid) = mailbox_id {
        let move_opts: String = boxes
            .iter()
            .filter(|b| b.id != mid)
            .map(|b| {
                format!(
                    "<option value=\"{}\">{}</option>",
                    escape_html(&b.id),
                    escape_html(&b.name)
                )
            })
            .collect();
        let delete_label = if is_trash { "Delete forever" } else { "Delete" };
        let delete_val = if is_trash { "destroy" } else { "delete" };
        format!(
            "<form method=\"post\" action=\"/mailbox/{mid}/bulk\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><div class=\"bulk-bar\"><label><input type=\"checkbox\" data-select-all> All</label><button class=\"btn btn-sm\" type=\"submit\" name=\"action\" value=\"mark-read\">Read</button><button class=\"btn btn-sm\" type=\"submit\" name=\"action\" value=\"mark-unread\">Unread</button><button class=\"btn btn-sm\" type=\"submit\" name=\"action\" value=\"star\">Star</button><button class=\"btn btn-sm btn-danger\" type=\"submit\" name=\"action\" value=\"{delete_val}\">{delete_label}</button><select name=\"mailbox\" aria-label=\"Target folder\">{move_opts}</select><button class=\"btn btn-sm\" type=\"submit\" name=\"action\" value=\"move\">Move</button></div><ul class=\"rows\">{rows}</ul></form>",
            mid = escape_html(mid),
            csrf = escape_html(&auth.csrf),
        )
    } else {
        format!("<ul class=\"rows\">{rows}</ul>")
    };
    let list = format!(
        "<section class=\"pane\" aria-label=\"{h}\"><div class=\"list-head\"><h2>{h}</h2>{empty_trash_btn}{pager}</div>{search_form}{list_body}</section>",
        h = escape_html(&heading)
    );
    let reader = "<section class=\"reader\"><p class=\"empty\">Select a message to read it. Shortcuts: c compose, / search, j/k navigate.</p></section>";
    let body = format!(
        "{}<main class=\"wrap\"><div class=\"grid\">{}{}{}</div></main>",
        bar(&app.config.brand, Some(auth)),
        sidebar(boxes, mailbox_id, tag, &auth.csrf),
        list,
        reader
    );
    Html(document(&heading, &app.config.brand, &body)).into_response()
}

fn sidebar(boxes: &[MailboxInfo], active: Option<&str>, active_tag: Option<&str>, csrf: &str) -> String {
    let mut items = String::new();
    for mailbox in boxes {
        let count = if mailbox.unread > 0 {
            format!(
                "<span class=\"count\" title=\"{} unread of {}\">{}</span>",
                mailbox.unread, mailbox.total, mailbox.unread
            )
        } else {
            String::new()
        };
        let current = if active == Some(mailbox.id.as_str()) {
            " aria-current=\"page\""
        } else {
            ""
        };
        items.push_str(&format!(
            "<a class=\"mailbox\" href=\"/mailbox/{}\"{}>{}{}</a>",
            escape_html(&mailbox.id),
            current,
            escape_html(&mailbox.name),
            count
        ));
    }
    if items.is_empty() {
        items.push_str("<p class=\"side-empty\">No mailboxes.</p>");
    }
    let tag_link = |key: &str, label: &str| {
        let current = if active_tag == Some(key) {
            " aria-current=\"page\""
        } else {
            ""
        };
        format!(
            "<a class=\"mailbox\" href=\"/search?tag={key}\"{current}>{label}</a>"
        )
    };
    let views = format!(
        "<p class=\"side-head\">Views</p>{}{}{}{}{}",
        tag_link("unread", "Unread"),
        tag_link("starred", "Starred"),
        tag_link("open", "Tickets: Open"),
        tag_link("waiting", "Tickets: Waiting"),
        tag_link("closed", "Tickets: Closed"),
    );
    let custom_options: String = boxes
        .iter()
        .filter(|b| b.role.is_none())
        .map(|b| {
            format!(
                "<option value=\"{}\">{}</option>",
                escape_html(&b.id),
                escape_html(&b.name)
            )
        })
        .collect();
    let manage_existing = if custom_options.is_empty() {
        String::new()
    } else {
        format!(
            "<form method=\"post\" action=\"/folders/rename\"><input type=\"hidden\" name=\"csrf\" value=\"{c}\"><select name=\"id\" aria-label=\"Folder to rename\">{opts}</select><input type=\"text\" name=\"name\" maxlength=\"64\" placeholder=\"New name\" required><button class=\"btn btn-sm\" type=\"submit\">Rename folder</button></form><form method=\"post\" action=\"/folders/delete\"><input type=\"hidden\" name=\"csrf\" value=\"{c}\"><select name=\"id\" aria-label=\"Folder to delete\">{opts}</select><button class=\"btn btn-sm btn-danger\" type=\"submit\">Delete folder</button></form>",
            c = escape_html(csrf),
            opts = custom_options
        )
    };
    let manage = format!(
        "<details class=\"side-manage\"><summary>Manage folders</summary><form method=\"post\" action=\"/folders/create\"><input type=\"hidden\" name=\"csrf\" value=\"{c}\"><input type=\"text\" name=\"name\" maxlength=\"64\" placeholder=\"New folder name\" required><button class=\"btn btn-sm\" type=\"submit\">Create folder</button></form>{manage_existing}</details>",
        c = escape_html(csrf)
    );
    format!(
        "<nav class=\"pane side\" aria-label=\"Mailboxes\"><p class=\"side-head\">Mailboxes</p>{items}{views}{manage}</nav>"
    )
}

fn ticket_pill(keywords: Option<&serde_json::Map<String, Value>>) -> &'static str {
    let Some(kw) = keywords else {
        return "";
    };
    if kw.contains_key("$ticket_open") {
        "<span class=\"pill open\">Open</span>"
    } else if kw.contains_key("$ticket_waiting") {
        "<span class=\"pill waiting\">Waiting</span>"
    } else if kw.contains_key("$ticket_closed") {
        "<span class=\"pill closed\">Closed</span>"
    } else {
        ""
    }
}

fn email_row(email: &Value, show_to: bool, selectable: bool) -> String {
    let id = text(email, "id");
    let subject = text(email, "subject");
    let subject = if subject.is_empty() {
        "(no subject)".to_string()
    } else {
        subject
    };
    let field = if show_to { "to" } else { "from" };
    let party = email
        .get(field)
        .and_then(Value::as_array)
        .and_then(|list| list.first())
        .map(|address| {
            address
                .get("name")
                .and_then(Value::as_str)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| text(address, "email"))
        })
        .unwrap_or_else(|| {
            if show_to {
                "(no recipient)".to_string()
            } else {
                "Unknown sender".to_string()
            }
        });
    let party = if show_to {
        format!("To: {party}")
    } else {
        party
    };
    let preview = text(email, "preview");
    let when = short_date(&text(email, "receivedAt"));
    let kw = email.get("keywords").and_then(Value::as_object);
    let unread = kw.map(|k| !k.contains_key("$seen")).unwrap_or(false);
    let flagged = kw.map(|k| k.contains_key("$flagged")).unwrap_or(false);
    let has_att = email
        .get("hasAttachment")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let ticket = ticket_pill(kw);
    let att = if has_att {
        "<span class=\"pill\" title=\"Has attachment\">File</span>"
    } else {
        ""
    };
    let check = if selectable {
        format!(
            "<span class=\"row-check\"><input type=\"checkbox\" name=\"ids\" value=\"{}\" aria-label=\"Select message\"></span>",
            escape_html(&id)
        )
    } else {
        String::new()
    };
    format!(
        "<li class=\"row{read_cls}\">{check}<a href=\"/message/{id}\"><span class=\"meta-top\">{dot}{star}<span class=\"from\">{party}</span>{ticket}{att}<span class=\"when\">{when}</span></span><span class=\"subject\">{subject}</span><span class=\"preview\">{preview}</span></a></li>",
        read_cls = if unread { "" } else { " is-read" },
        id = escape_html(&id),
        dot = if unread {
            "<span class=\"unread\" aria-label=\"Unread\"></span>"
        } else {
            ""
        },
        star = if flagged {
            "<span class=\"starred\" aria-label=\"Starred\">&#9733;</span>"
        } else {
            ""
        },
        party = escape_html(&party),
        when = escape_html(&when),
        subject = escape_html(&subject),
        preview = escape_html(&preview)
    )
}

async fn bulk_action(
    State(app): State<Shared>,
    headers: HeaderMap,
    Path(mailbox_id): Path<String>,
    body: axum::body::Bytes,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let mut csrf = String::new();
    let mut action_name = String::new();
    let mut target_mailbox = String::new();
    let mut ids: Vec<String> = Vec::new();
    for (k, v) in url_form_pairs(&body) {
        match k.as_str() {
            "csrf" => csrf = v,
            "action" => action_name = v,
            "mailbox" => target_mailbox = v,
            "ids" if !v.is_empty() && ids.len() < 100 => ids.push(v),
            _ => {}
        }
    }
    if !tokens_match(&auth.csrf, &csrf) {
        return failure(&app, StatusCode::FORBIDDEN, "That form expired. Reload the page.");
    }
    if ids.is_empty() {
        return Redirect::to(&format!("/mailbox/{}", percent_encode(&mailbox_id))).into_response();
    }
    let client = jmap_client(&app, &auth);
    if action_name == "destroy" {
        let req = json!({"destroy": ids});
        return match client.get("Email/set", req).await {
            Ok(_) => Redirect::to(&format!("/mailbox/{}", percent_encode(&mailbox_id))).into_response(),
            Err(WebmailError::Unauthorized) => Redirect::to("/login").into_response(),
            Err(error) => failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
        };
    }
    let mut updates = serde_json::Map::new();
    match action_name.as_str() {
        "mark-read" => {
            for id in ids {
                updates.insert(id, json!({"keywords/$seen": true}));
            }
        }
        "mark-unread" => {
            for id in ids {
                updates.insert(id, json!({"keywords/$seen": null}));
            }
        }
        "star" => {
            for id in ids {
                updates.insert(id, json!({"keywords/$flagged": true}));
            }
        }
        "delete" | "move" => {
            let boxes = match mailboxes(&client).await {
                Ok(b) => b,
                Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
                Err(error) => return failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
            };
            let key = if action_name == "delete" {
                "trash"
            } else {
                target_mailbox.as_str()
            };
            let Some(target) = find_mailbox(&boxes, key) else {
                return failure(&app, StatusCode::BAD_REQUEST, "Target folder not found.");
            };
            for id in ids {
                updates.insert(id, json!({"mailboxIds": {(target.id.clone()): true}}));
            }
        }
        _ => return failure(&app, StatusCode::BAD_REQUEST, "Unknown bulk action."),
    }
    match client
        .get("Email/set", json!({"update": Value::Object(updates)}))
        .await
    {
        Ok(_) => Redirect::to(&format!("/mailbox/{}", percent_encode(&mailbox_id))).into_response(),
        Err(WebmailError::Unauthorized) => Redirect::to("/login").into_response(),
        Err(error) => failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
    }
}

async fn empty_trash(
    State(app): State<Shared>,
    headers: HeaderMap,
    Path(mailbox_id): Path<String>,
    Form(form): Form<CsrfForm>,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    if !tokens_match(&auth.csrf, &form.csrf) {
        return failure(&app, StatusCode::FORBIDDEN, "That form expired. Reload the page.");
    }
    let client = jmap_client(&app, &auth);
    let boxes = match mailboxes(&client).await {
        Ok(b) => b,
        Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
        Err(error) => return failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    let is_trash = boxes
        .iter()
        .any(|b| b.id == mailbox_id && b.role.as_deref() == Some("trash"));
    if !is_trash {
        return failure(&app, StatusCode::BAD_REQUEST, "Only Trash can be emptied.");
    }
    let query = json!({
        "filter": {"inMailbox": mailbox_id},
        "limit": 200
    });
    let ids: Vec<String> = match client.get("Email/query", query).await {
        Ok(args) => args
            .get("ids")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default(),
        Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
        Err(error) => return failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    if !ids.is_empty() {
        if let Err(error) = client.get("Email/set", json!({"destroy": ids})).await {
            return failure(&app, StatusCode::BAD_GATEWAY, &error.user_message());
        }
    }
    Redirect::to(&format!("/mailbox/{}", percent_encode(&mailbox_id))).into_response()
}

#[derive(Deserialize)]
struct FolderForm {
    csrf: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
}

async fn create_folder(
    State(app): State<Shared>,
    headers: HeaderMap,
    Form(form): Form<FolderForm>,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    if !tokens_match(&auth.csrf, &form.csrf) {
        return failure(&app, StatusCode::FORBIDDEN, "That form expired. Reload the page.");
    }
    let name = form.name.trim();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return failure(&app, StatusCode::BAD_REQUEST, "Enter a valid folder name.");
    }
    let client = jmap_client(&app, &auth);
    let create = json!({"create": {"new-folder": {"name": name}}});
    match client.get("Mailbox/set", create).await {
        Ok(_) => Redirect::to("/inbox").into_response(),
        Err(WebmailError::Unauthorized) => Redirect::to("/login").into_response(),
        Err(error) => failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
    }
}

async fn rename_folder(
    State(app): State<Shared>,
    headers: HeaderMap,
    Form(form): Form<FolderForm>,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    if !tokens_match(&auth.csrf, &form.csrf) {
        return failure(&app, StatusCode::FORBIDDEN, "That form expired. Reload the page.");
    }
    let name = form.name.trim();
    if form.id.is_empty()
        || name.is_empty()
        || name.chars().count() > 64
        || name.chars().any(char::is_control)
    {
        return failure(&app, StatusCode::BAD_REQUEST, "Enter a valid folder name.");
    }
    let client = jmap_client(&app, &auth);
    let update = json!({"update": {(form.id): {"name": name}}});
    match client.get("Mailbox/set", update).await {
        Ok(_) => Redirect::to("/inbox").into_response(),
        Err(WebmailError::Unauthorized) => Redirect::to("/login").into_response(),
        Err(error) => failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
    }
}

async fn delete_folder(
    State(app): State<Shared>,
    headers: HeaderMap,
    Form(form): Form<FolderForm>,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    if !tokens_match(&auth.csrf, &form.csrf) {
        return failure(&app, StatusCode::FORBIDDEN, "That form expired. Reload the page.");
    }
    if form.id.is_empty() {
        return failure(&app, StatusCode::BAD_REQUEST, "Choose a folder to delete.");
    }
    let client = jmap_client(&app, &auth);
    let destroy = json!({"destroy": [form.id], "onDestroyRemoveEmails": false});
    match client.get("Mailbox/set", destroy).await {
        Ok(args) => {
            if let Some(errs) = args.get("notDestroyed").and_then(Value::as_object) {
                if !errs.is_empty() {
                    return failure(
                        &app,
                        StatusCode::BAD_REQUEST,
                        "Move messages out of this folder before deleting it.",
                    );
                }
            }
            Redirect::to("/inbox").into_response()
        }
        Err(WebmailError::Unauthorized) => Redirect::to("/login").into_response(),
        Err(error) => failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
    }
}

async fn message(
    State(app): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let client = jmap_client(&app, &auth);
    let boxes = mailboxes(&client).await.unwrap_or_default();
    render_message(&app, &auth, &client, &boxes, &id, MessageOptions::default()).await
}

#[derive(Default)]
struct MessageOptions {
    show_images: bool,
    show_links: bool,
    status: Option<(bool, String)>,
}

async fn render_thread_strip(client: &JmapClient, thread_id: &str, active_id: &str) -> String {
    if thread_id.is_empty() {
        return String::new();
    }
    let Ok(thread_args) = client.get("Thread/get", json!({"ids": [thread_id]})).await else {
        return String::new();
    };
    let ids: Vec<String> = thread_args
        .get("list")
        .and_then(Value::as_array)
        .and_then(|l| l.first())
        .and_then(|t| t.get("emailIds"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    if ids.len() < 2 {
        return String::new();
    }
    let Ok(email_args) = client
        .get(
            "Email/get",
            json!({"ids": ids, "properties": ["id", "from", "receivedAt"]}),
        )
        .await
    else {
        return String::new();
    };
    let mut items = String::new();
    let list = email_args
        .get("list")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for item in &list {
        let eid = text(item, "id");
        let who = address_line(item, "from");
        let when = short_date(&text(item, "receivedAt"));
        let current = if eid == active_id {
            " aria-current=\"page\""
        } else {
            ""
        };
        items.push_str(&format!(
            "<li><a href=\"/message/{}\"{}><span>{}</span><span>{}</span></a></li>",
            escape_html(&eid),
            current,
            escape_html(&who),
            escape_html(&when)
        ));
    }
    format!(
        "<section class=\"thread-strip\" aria-label=\"Conversation\"><h2>Conversation ({} messages)</h2><ul>{}</ul></section>",
        list.len(),
        items
    )
}

async fn render_message(
    app: &App,
    auth: &Active,
    client: &JmapClient,
    boxes: &[MailboxInfo],
    id: &str,
    options: MessageOptions,
) -> Response {
    let account = client.account_id();
    let get = json!({
        "ids": [id],
        "properties": ["id", "threadId", "mailboxIds", "from", "to", "cc", "subject", "receivedAt", "keywords", "bodyValues", "textBody", "htmlBody", "attachments"],
        "bodyProperties": ["partId", "blobId", "type", "charset", "disposition", "name", "cid", "size"],
        "fetchTextBodyValues": true,
        "fetchHTMLBodyValues": true,
        "maxBodyValueBytes": MAX_BODY_BYTES
    });
    let args = match client.get("Email/get", get).await {
        Ok(args) => args,
        Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
        Err(error) => return failure(app, StatusCode::BAD_GATEWAY, &error.user_message()),
    };
    let Some(email) = args
        .get("list")
        .and_then(Value::as_array)
        .and_then(|list| list.first())
        .cloned()
    else {
        return failure(app, StatusCode::NOT_FOUND, "That message does not exist.");
    };
    let mailbox_id = email
        .get("mailboxIds")
        .and_then(Value::as_object)
        .and_then(|ids| ids.keys().next())
        .cloned()
        .unwrap_or_default();
    let mailbox_name = boxes
        .iter()
        .find(|mailbox| mailbox.id == mailbox_id)
        .map(|mailbox| mailbox.name.clone())
        .unwrap_or_else(|| "Mail".to_string());
    let thread_strip = render_thread_strip(client, &text(&email, "threadId"), id).await;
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
                    "/jmap/download/{account}/{blob}/{name}",
                    account = percent_encode(account),
                    blob = percent_encode(blob),
                    name = percent_encode(name)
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
    let mut body = match (&raw_html, &raw_text) {
        (Some(html), _) => sanitize_mail_html(html),
        (None, Some(text)) => text_body_html(text),
        _ => "<p class=\"empty\">This message has no readable body.</p>".to_string(),
    };
    let remote_images = raw_html.is_some()
        && body.contains("<img")
        && (body.contains("src=\"http://")
            || body.contains("src=\"https://")
            || body.contains("src=\"//"));
    body = resolve_cid(&body, &cid_urls);
    if !options.show_images {
        body = block_images(&body);
    }
    if options.show_links {
        body = enable_links(&body);
    } else {
        body = block_links(&body);
    }
    let attachments = attachment_list(&email, account);
    let kw = email.get("keywords").and_then(Value::as_object);
    let unread = kw.map(|k| !k.contains_key("$seen")).unwrap_or(false);
    if unread {
        let update = json!({"update": {(id.to_string()): {"keywords/$seen": true}}});
        if let Err(error) = client.get("Email/set", update).await {
            tracing::debug!("could not mark message read: {error}");
        }
    }
    let status = options
        .status
        .map(|(warn, message)| notice(&message, warn))
        .unwrap_or_default();
    let images_notice = if remote_images && !options.show_images {
        format!(
            "<div class=\"notice\">Remote images stay blocked to prevent tracking. <form method=\"post\" action=\"/message/{}/load-images\"><input type=\"hidden\" name=\"csrf\" value=\"{}\"><button class=\"linkish\" type=\"submit\">Load images once</button></form></div>",
            escape_html(id),
            escape_html(&auth.csrf)
        )
    } else {
        String::new()
    };
    let links_notice = if !options.show_links && body.contains("data-href=") {
        format!(
            "<div class=\"notice\">Links are inert by default. <form method=\"post\" action=\"/message/{}/open-link\"><input type=\"hidden\" name=\"csrf\" value=\"{}\"><button class=\"linkish\" type=\"submit\">Enable links for this view</button></form></div>",
            escape_html(id),
            escape_html(&auth.csrf)
        )
    } else {
        String::new()
    };
    let from = address_line(&email, "from");
    let to = address_line(&email, "to");
    let cc = address_line(&email, "cc");
    let subject = {
        let subject = text(&email, "subject");
        if subject.is_empty() {
            "(no subject)".to_string()
        } else {
            subject
        }
    };
    let when = long_date(&text(&email, "receivedAt"));
    let reply_forward = format!(
        "<a class=\"btn\" href=\"/compose?reply={id}\">Reply</a><a class=\"btn\" href=\"/compose?reply-all={id}\">Reply all</a><a class=\"btn\" href=\"/compose?forward={id}\">Forward</a>",
        id = escape_html(id)
    );
    let flagged = kw.map(|k| k.contains_key("$flagged")).unwrap_or(false);
    let star_action = if flagged {
        ("unstar", "Unstar")
    } else {
        ("star", "Star")
    };
    let role = boxes
        .iter()
        .find(|mailbox| mailbox.id == mailbox_id)
        .and_then(|mailbox| mailbox.role.as_deref());
    let junk_button = match role {
        Some("junk") => ("not-junk", "Not junk"),
        Some("trash") => ("not-junk", "Restore to inbox"),
        _ => ("junk", "Junk"),
    };
    let delete_button = if role == Some("trash") {
        ("destroy", "Delete forever")
    } else {
        ("delete", "Delete")
    };
    let mailbox_options: String = boxes
        .iter()
        .filter(|mailbox| mailbox.id != mailbox_id)
        .map(|mailbox| {
            format!(
                "<option value=\"{}\">{}</option>",
                escape_html(&mailbox.id),
                escape_html(&mailbox.name)
            )
        })
        .collect();
    let edit_draft = if role == Some("drafts") {
        format!(
            "<a class=\"btn btn-primary\" href=\"/compose?draft={}\">Edit draft</a>",
            escape_html(id)
        )
    } else {
        String::new()
    };
    let ticket_form = format!(
        "<form class=\"move\" method=\"post\" action=\"/message/{id}/action\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><label class=\"sr\" for=\"ticket-state\">Ticket status</label><select id=\"ticket-state\" name=\"action\"><option value=\"ticket-open\">Ticket: Open</option><option value=\"ticket-waiting\">Ticket: Waiting</option><option value=\"ticket-closed\">Ticket: Closed</option><option value=\"ticket-clear\">Clear ticket</option></select><button class=\"btn\" type=\"submit\">Tag</button></form>",
        id = escape_html(id),
        csrf = escape_html(&auth.csrf),
    );
    let destructive = format!(
        "<form method=\"post\" action=\"/message/{id}/action\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><input type=\"hidden\" name=\"action\" value=\"{star_action}\"><button class=\"btn\" type=\"submit\">{star_label}</button></form><form method=\"post\" action=\"/message/{id}/action\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><input type=\"hidden\" name=\"action\" value=\"{del_action}\"><button class=\"btn btn-danger\" type=\"submit\">{del_label}</button></form><form method=\"post\" action=\"/message/{id}/action\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><input type=\"hidden\" name=\"action\" value=\"{junk_action}\"><button class=\"btn\" type=\"submit\">{junk_label}</button></form><form class=\"move\" method=\"post\" action=\"/message/{id}/action\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><input type=\"hidden\" name=\"action\" value=\"move\"><label class=\"sr\" for=\"move-mailbox\">Move to</label><select id=\"move-mailbox\" name=\"mailbox\">{mailbox_options}</select><button class=\"btn\" type=\"submit\">Move</button></form>{ticket_form}",
        id = escape_html(id),
        csrf = escape_html(&auth.csrf),
        star_action = star_action.0,
        star_label = star_action.1,
        del_action = delete_button.0,
        del_label = delete_button.1,
        junk_action = junk_button.0,
        junk_label = junk_button.1
    );
    let read_action = if unread {
        ("mark-read", "Mark read")
    } else {
        ("mark-unread", "Mark unread")
    };
    let mark_read = format!(
        "<form method=\"post\" action=\"/message/{id}/action\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><input type=\"hidden\" name=\"action\" value=\"{action}\"><button class=\"btn\" type=\"submit\">{label}</button></form>",
        id = escape_html(id),
        csrf = escape_html(&auth.csrf),
        action = read_action.0,
        label = read_action.1
    );
    let pill = ticket_pill(kw);
    let reader = format!(
        "<section class=\"reader\"><header class=\"reader-head\"><h1>{subject} {pill}</h1><p class=\"meta\"><b>{from}</b> / {when}</p><p class=\"meta\">To: {to}{cc}</p></header><div class=\"actions\"><a class=\"btn\" href=\"/mailbox/{mailbox}\">Back to {mailbox_name}</a>{reply_forward}{edit_draft}{mark_read}{destructive}</div>{thread_strip}{status}{images_notice}{links_notice}<div class=\"body\">{body}</div>{attachments}</section>",
        subject = escape_html(&subject),
        from = escape_html(&from),
        when = escape_html(&when),
        to = escape_html(&to),
        cc = if cc.is_empty() {
            String::new()
        } else {
            format!(" / Cc: {}", escape_html(&cc))
        },
        mailbox = escape_html(&mailbox_id),
        mailbox_name = escape_html(&mailbox_name),
        edit_draft = edit_draft,
        status = status,
        images_notice = images_notice,
        links_notice = links_notice,
        body = body,
        attachments = attachments
    );
    let body = format!(
        "{}<main class=\"wrap\"><div class=\"grid reader-only\">{}{}</div></main>",
        bar(&app.config.brand, Some(auth)),
        sidebar(boxes, Some(&mailbox_id), None, &auth.csrf),
        reader
    );
    let mut response = Html(document(&subject, &app.config.brand, &body)).into_response();
    if options.show_images {
        response.headers_mut().insert(
            header::HeaderName::from_static("content-security-policy"),
            HeaderValue::from_static(
                "default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self' data: https:; script-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'",
            ),
        );
    }
    response
}

fn body_value<'a>(body_values: &'a Value, part: &Value) -> Option<&'a str> {
    let part_id = part.get("partId").and_then(Value::as_str)?;
    body_values
        .get(part_id)
        .and_then(|value| value.get("value"))
        .and_then(Value::as_str)
}

fn attachment_list(email: &Value, account: &str) -> String {
    let attachments: Vec<&Value> = email
        .get("attachments")
        .and_then(Value::as_array)
        .map(|list| list.iter().collect())
        .unwrap_or_default();
    if attachments.is_empty() {
        return String::new();
    }
    let mut items = String::new();
    for part in attachments {
        let name = part
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("attachment");
        let blob = part.get("blobId").and_then(Value::as_str).unwrap_or("");
        let kind = part.get("type").and_then(Value::as_str).unwrap_or("");
        let size = part.get("size").and_then(Value::as_u64).unwrap_or(0);
        let url = format!(
            "/jmap/download/{account}/{blob}/{name}",
            account = percent_encode(account),
            blob = percent_encode(blob),
            name = percent_encode(name)
        );
        items.push_str(&format!(
            "<li><a href=\"{url}\" rel=\"noopener\">{name}</a> <span>{kind} ({size})</span></li>",
            url = escape_html(&url),
            name = escape_html(name),
            kind = escape_html(kind),
            size = human_size(size)
        ));
    }
    format!("<section class=\"attachments\"><h2>Attachments</h2><ul>{items}</ul></section>")
}

async fn load_images(
    State(app): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(form): Form<CsrfForm>,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    if !tokens_match(&auth.csrf, &form.csrf) {
        return failure(&app, StatusCode::FORBIDDEN, "That form expired. Reload the message.");
    }
    let client = jmap_client(&app, &auth);
    let boxes = mailboxes(&client).await.unwrap_or_default();
    let options = MessageOptions {
        show_images: true,
        show_links: false,
        status: Some((false, "Images loaded for this view only.".to_string())),
    };
    render_message(&app, &auth, &client, &boxes, &id, options).await
}

async fn open_link(
    State(app): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(form): Form<CsrfForm>,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    if !tokens_match(&auth.csrf, &form.csrf) {
        return failure(&app, StatusCode::FORBIDDEN, "That form expired. Reload the message.");
    }
    let client = jmap_client(&app, &auth);
    let boxes = mailboxes(&client).await.unwrap_or_default();
    let options = MessageOptions {
        show_images: false,
        show_links: true,
        status: Some((
            false,
            "Links are active for this view only. Confirm destinations before opening.".to_string(),
        )),
    };
    render_message(&app, &auth, &client, &boxes, &id, options).await
}

#[derive(Deserialize)]
struct ActionForm {
    csrf: String,
    action: String,
    #[serde(default)]
    mailbox: Option<String>,
}

async fn action(
    State(app): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(form): Form<ActionForm>,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    if !tokens_match(&auth.csrf, &form.csrf) {
        return failure(&app, StatusCode::FORBIDDEN, "That form expired. Reload the message.");
    }
    let client = jmap_client(&app, &auth);
    if form.action == "destroy" {
        return match client.get("Email/set", json!({"destroy": [id]})).await {
            Ok(_) => Redirect::to("/inbox").into_response(),
            Err(WebmailError::Unauthorized) => Redirect::to("/login").into_response(),
            Err(error) => failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
        };
    }
    let move_to = match form.action.as_str() {
        "delete" => Some("trash".to_string()),
        "junk" => Some("junk".to_string()),
        "not-junk" => Some("inbox".to_string()),
        "move" => form.mailbox.clone().filter(|mailbox| !mailbox.is_empty()),
        _ => None,
    };
    if let Some(target_id) = move_to {
        let boxes = match mailboxes(&client).await {
            Ok(boxes) => boxes,
            Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
            Err(error) => return failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
        };
        let Some(target) = find_mailbox(&boxes, &target_id) else {
            return failure(&app, StatusCode::BAD_REQUEST, "That mailbox does not exist.");
        };
        let mut patch = serde_json::Map::new();
        patch.insert(
            "mailboxIds".to_string(),
            json!({(target.id.clone()): true}),
        );
        match form.action.as_str() {
            "junk" => {
                patch.insert("keywords/$junk".to_string(), json!(true));
            }
            "not-junk" => {
                patch.insert("keywords/$junk".to_string(), Value::Null);
            }
            _ => {}
        }
        let update = json!({"update": {(id.clone()): Value::Object(patch)}});
        return match client.get("Email/set", update).await {
            Ok(_) => Redirect::to(&format!("/mailbox/{}", target.id)).into_response(),
            Err(WebmailError::Unauthorized) => Redirect::to("/login").into_response(),
            Err(error) => failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
        };
    }
    let patch = match form.action.as_str() {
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
        _ => return failure(&app, StatusCode::BAD_REQUEST, "Unknown action."),
    };
    let update = json!({"update": {(id.clone()): patch}});
    match client.get("Email/set", update).await {
        Ok(_) => Redirect::to(&format!("/message/{id}")).into_response(),
        Err(WebmailError::Unauthorized) => Redirect::to("/login").into_response(),
        Err(error) => failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
    }
}

#[derive(Deserialize, Default)]
struct ComposeQuery {
    reply: Option<String>,
    #[serde(rename = "reply-all")]
    reply_all: Option<String>,
    forward: Option<String>,
    draft: Option<String>,
    template: Option<String>,
}

struct ComposeDraft {
    heading: &'static str,
    draft_id: String,
    to: String,
    cc: String,
    bcc: String,
    subject: String,
    body: String,
}

impl ComposeDraft {
    fn empty() -> Self {
        Self {
            heading: "New message",
            draft_id: String::new(),
            to: String::new(),
            cc: String::new(),
            bcc: String::new(),
            subject: String::new(),
            body: String::new(),
        }
    }
}

async fn compose_page(
    State(app): State<Shared>,
    headers: HeaderMap,
    Query(query): Query<ComposeQuery>,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let mut draft = ComposeDraft::empty();
    let client = jmap_client(&app, &auth);
    let identity = match identities(&client).await {
        Ok(list) => list.into_iter().next(),
        Err(error) => {
            tracing::warn!("identity lookup failed: {error}");
            None
        }
    };
    let signature = identity
        .as_ref()
        .map(|identity| identity.signature.clone())
        .unwrap_or_default();
    let me = identity
        .as_ref()
        .map(|identity| identity.email.clone())
        .unwrap_or_default();
    let reply_id = query.reply.as_deref();
    let reply_all_id = query.reply_all.as_deref();
    let forward_id = query.forward.as_deref();
    if let Some(id) = query.draft.as_deref() {
        match load_draft(&client, id).await {
            Ok(Some(saved)) => draft = saved,
            Ok(None) => return failure(&app, StatusCode::NOT_FOUND, "That draft does not exist."),
            Err(error) => return failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
        }
    } else if let Some(id) = reply_id.or(reply_all_id).or(forward_id) {
        let reply = reply_id.is_some();
        let reply_all = reply_all_id.is_some();
        match load_original(&client, id).await {
            Ok(Some(original)) => {
                if reply || reply_all {
                    draft.heading = if reply_all { "Reply all" } else { "Reply" };
                    let mut recipients: Vec<String> = Vec::new();
                    let source = if reply_all {
                        format!("{}, {}, {}", original.reply_to, original.to, original.cc)
                    } else {
                        original.reply_to.clone()
                    };
                    for address in source.split(',') {
                        let address = address.trim().to_string();
                        if !address.is_empty()
                            && !address.eq_ignore_ascii_case(&me)
                            && !recipients
                                .iter()
                                .any(|known| known.eq_ignore_ascii_case(&address))
                        {
                            recipients.push(address);
                        }
                    }
                    draft.to = recipients.join(", ");
                    draft.subject = prefixed_subject("Re:", &original.subject);
                    draft.body = format!(
                        "\n\nOn {}, {} wrote:\n{}",
                        original.date,
                        original.from,
                        quote(&original.text)
                    );
                } else {
                    draft.heading = "Forward";
                    draft.subject = prefixed_subject("Fwd:", &original.subject);
                    draft.body = format!(
                        "\n\n---------- Forwarded message ----------\nFrom: {}\nDate: {}\nSubject: {}\n\n{}",
                        original.from, original.date, original.subject, original.text
                    );
                }
            }
            Ok(None) => return failure(&app, StatusCode::NOT_FOUND, "That message does not exist."),
            Err(error) => return failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
        }
    } else if let Some(tpl_id) = query.template.as_deref() {
        if let Some(tpl) = find_template(tpl_id) {
            draft.subject = tpl.subject.to_string();
            draft.body = tpl.body.to_string();
        }
    }
    let signature = signature.trim_end();
    if !signature.is_empty() && query.draft.is_none() && query.template.is_none() {
        draft.body.push_str(&format!("\n\n-- \n{signature}"));
    }
    compose_form(&app.config.brand, &auth, None, &draft)
}

fn compose_form(
    brand: &str,
    auth: &Active,
    error: Option<&str>,
    draft: &ComposeDraft,
) -> Response {
    let error = error
        .map(|text| format!("<p class=\"error\">{}</p>", escape_html(text)))
        .unwrap_or_default();
    let suggested = default_template_for_address(&auth.username);
    let tpl_links: String = TEMPLATES
        .iter()
        .map(|tpl| {
            let mark = if suggested == Some(tpl.id) { " *" } else { "" };
            format!(
                "<a href=\"/compose?template={}\">{}{mark}</a>",
                escape_html(tpl.id),
                escape_html(tpl.label)
            )
        })
        .collect();
    let templates_html = format!(
        "<div class=\"template-bar\"><span>Templates for {}</span>{}</div>",
        escape_html(&auth.username),
        tpl_links
    );
    let body = format!(
        "{}<main class=\"wrap\"><section class=\"compose\"><h1>{heading}</h1>{templates_html}{error}<form method=\"post\" action=\"/compose\" enctype=\"multipart/form-data\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><input type=\"hidden\" name=\"draft_id\" value=\"{draft_id}\"><label class=\"field\"><span>To</span><input type=\"text\" name=\"to\" autocomplete=\"off\" value=\"{to}\"></label><label class=\"field\"><span>Cc</span><input type=\"text\" name=\"cc\" autocomplete=\"off\" value=\"{cc}\"></label><label class=\"field\"><span>Bcc</span><input type=\"text\" name=\"bcc\" autocomplete=\"off\" value=\"{bcc}\"></label><label class=\"field\"><span>Subject</span><input type=\"text\" name=\"subject\" maxlength=\"255\" value=\"{subject}\"></label><label class=\"field\"><span>Message</span><textarea name=\"body\">{body}</textarea></label><label class=\"field\"><span>Attachments</span><input type=\"file\" name=\"files\" multiple><span class=\"hint-inline\">Up to five files, 10 MB each, 20 MB total.</span></label><div class=\"actions\"><button class=\"btn btn-primary\" type=\"submit\" name=\"action\" value=\"send\">Send message</button><button class=\"btn\" type=\"submit\" name=\"action\" value=\"draft\">Save draft</button></div></form></section></main>",
        bar(brand, Some(auth)),
        heading = draft.heading,
        csrf = escape_html(&auth.csrf),
        draft_id = escape_html(&draft.draft_id),
        to = escape_html(&draft.to),
        cc = escape_html(&draft.cc),
        bcc = escape_html(&draft.bcc),
        subject = escape_html(&draft.subject),
        body = escape_html(&draft.body)
    );
    Html(document(draft.heading, brand, &body)).into_response()
}

struct PendingFile {
    name: String,
    kind: String,
    data: Vec<u8>,
}

#[derive(Default)]
struct ComposeFields {
    csrf: String,
    action: String,
    draft_id: String,
    to: String,
    cc: String,
    bcc: String,
    subject: String,
    body: String,
}

impl ComposeFields {
    fn set(&mut self, name: &str, value: String) {
        match name {
            "csrf" => self.csrf = value,
            "action" => self.action = value,
            "draft_id" => self.draft_id = value,
            "to" => self.to = value,
            "cc" => self.cc = value,
            "bcc" => self.bcc = value,
            "subject" => self.subject = value,
            "body" => self.body = value,
            _ => {}
        }
    }

    fn bounded(&self) -> bool {
        self.csrf.len() <= 128
            && self.action.len() <= 16
            && self.draft_id.len() <= 128
            && self.to.len() <= 4_000
            && self.cc.len() <= 4_000
            && self.bcc.len() <= 4_000
            && self.subject.chars().count() <= 255
            && !self.subject.chars().any(char::is_control)
            && self.body.len() <= 200_000
    }

    fn as_draft(&self) -> ComposeDraft {
        ComposeDraft {
            heading: if self.draft_id.is_empty() {
                "New message"
            } else {
                "Edit draft"
            },
            draft_id: self.draft_id.clone(),
            to: self.to.clone(),
            cc: self.cc.clone(),
            bcc: self.bcc.clone(),
            subject: self.subject.clone(),
            body: self.body.clone(),
        }
    }
}

async fn compose(
    State(app): State<Shared>,
    headers: HeaderMap,
    mut multipart: axum::extract::Multipart,
) -> Response {
    let auth = match authenticate(&app, &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let mut fields = ComposeFields::default();
    let mut files: Vec<PendingFile> = Vec::new();
    let mut upload_total = 0usize;
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(error) => {
                tracing::warn!("multipart read failed: {error}");
                return failure(&app, StatusCode::BAD_REQUEST, "That form could not be read.");
            }
        };
        let name = field.name().unwrap_or("").to_string();
        if name == "files" {
            let Some(filename) = field.file_name().map(str::to_string) else {
                continue;
            };
            if filename.is_empty() {
                continue;
            }
            let kind = clean_content_type(field.content_type().unwrap_or(""));
            let data = match field.bytes().await {
                Ok(data) => data.to_vec(),
                Err(_) => {
                    return failure(
                        &app,
                        StatusCode::BAD_REQUEST,
                        "That attachment could not be read.",
                    )
                }
            };
            if data.is_empty() {
                continue;
            }
            if files.len() >= MAX_ATTACHMENTS
                || data.len() > MAX_ATTACHMENT_BYTES
                || upload_total + data.len() > MAX_UPLOAD_BYTES
            {
                return failure(
                    &app,
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "Attachments are limited to five files, 10 MB each and 20 MB in total.",
                );
            }
            upload_total += data.len();
            files.push(PendingFile {
                name: safe_attachment_name(&filename),
                kind,
                data,
            });
        } else {
            match field.text().await {
                Ok(value) => fields.set(&name, value),
                Err(_) => {
                    return failure(&app, StatusCode::BAD_REQUEST, "That form could not be read.")
                }
            }
        }
    }
    if !fields.bounded() {
        return failure(&app, StatusCode::BAD_REQUEST, "That message is too large or contains invalid header characters.");
    }
    if !tokens_match(&auth.csrf, &fields.csrf) {
        return failure(&app, StatusCode::FORBIDDEN, "That form expired. Reload the page.");
    }
    let to_addresses = parse_recipients(&fields.to);
    let cc_addresses = parse_recipients(&fields.cc);
    let bcc_addresses = parse_recipients(&fields.bcc);
    let mut recipients: Vec<String> = Vec::new();
    for address in to_addresses
        .iter()
        .chain(&cc_addresses)
        .chain(&bcc_addresses)
    {
        if !recipients.iter().any(|known| known == address) {
            recipients.push(address.clone());
        }
    }
    let is_draft = fields.action == "draft";
    if !is_draft && recipients.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            compose_form(
                &app.config.brand,
                &auth,
                Some("Enter at least one valid recipient address."),
                &fields.as_draft(),
            ),
        )
            .into_response();
    }
    let client = jmap_client(&app, &auth);
    let identity = match identities(&client).await {
        Ok(list) => list.into_iter().next(),
        Err(error) => {
            tracing::warn!("identity lookup failed: {error}");
            None
        }
    };
    let Some(identity) = identity else {
        return failure(
            &app,
            StatusCode::BAD_GATEWAY,
            "No sender identity is configured for this account.",
        );
    };
    if identity.drafts_id.is_empty() || identity.sent_id.is_empty() {
        return failure(
            &app,
            StatusCode::BAD_GATEWAY,
            "This account has no Drafts or Sent mailbox.",
        );
    }
    let draft_key = format!("draft-{}", random_u64());
    let address_list = |addresses: &[String]| -> Vec<Value> {
        addresses
            .iter()
            .map(|email| json!({"email": email}))
            .collect()
    };
    let mut attachments: Vec<Value> = Vec::new();
    for file in files {
        match client.upload(&file.kind, file.data).await {
            Ok(blob) => attachments.push(json!({
                "blobId": blob,
                "type": file.kind,
                "name": file.name,
                "disposition": "attachment"
            })),
            Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
            Err(error) => {
                tracing::warn!("attachment upload failed: {error}");
                return failure(
                    &app,
                    StatusCode::BAD_GATEWAY,
                    "An attachment could not be uploaded. Try again.",
                );
            }
        }
    }
    let saved_draft = fields.draft_id.clone();
    let email_id = if saved_draft.is_empty() {
        let create = json!({
            "create": {
                (draft_key.clone()): {
                    "mailboxIds": {(identity.drafts_id.clone()): true},
                    "keywords": {"$draft": true},
                    "from": [identity.from.clone()],
                    "to": address_list(&to_addresses),
                    "cc": address_list(&cc_addresses),
                    "bcc": address_list(&bcc_addresses),
                    "subject": fields.subject.clone(),
                    "textBody": [{"partId": "text", "type": "text/plain"}],
                    "bodyValues": {"text": {"value": fields.body.clone()}},
                    "attachments": attachments
                }
            }
        });
        match client.get("Email/set", create).await {
            Ok(args) => {
                if let Some(errors) = args.get("notCreated").and_then(Value::as_object) {
                    if !errors.is_empty() {
                        tracing::warn!("draft create failed: {errors:?}");
                        return failure(
                            &app,
                            StatusCode::BAD_GATEWAY,
                            "The draft could not be saved. Try again.",
                        );
                    }
                }
                match args
                    .get("created")
                    .and_then(|created| created.get(&draft_key))
                    .and_then(|email| email.get("id"))
                    .and_then(Value::as_str)
                {
                    Some(id) => id.to_string(),
                    None => {
                        return failure(
                            &app,
                            StatusCode::BAD_GATEWAY,
                            "The draft could not be saved. Try again.",
                        )
                    }
                }
            }
            Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
            Err(error) => return failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
        }
    } else {
        let mut patch = serde_json::Map::new();
        patch.insert("to".to_string(), json!(address_list(&to_addresses)));
        patch.insert("cc".to_string(), json!(address_list(&cc_addresses)));
        patch.insert("bcc".to_string(), json!(address_list(&bcc_addresses)));
        patch.insert("subject".to_string(), json!(fields.subject.clone()));
        patch.insert(
            "textBody".to_string(),
            json!([{"partId": "text", "type": "text/plain"}]),
        );
        patch.insert(
            "bodyValues".to_string(),
            json!({"text": {"value": fields.body.clone()}}),
        );
        if !attachments.is_empty() {
            patch.insert("attachments".to_string(), json!(attachments));
        }
        let update = json!({"update": {(saved_draft.clone()): Value::Object(patch)}});
        match client.get("Email/set", update).await {
            Ok(args) => {
                if let Some(errors) = args.get("notUpdated").and_then(Value::as_object) {
                    if !errors.is_empty() {
                        tracing::warn!("draft update failed: {errors:?}");
                        return failure(
                            &app,
                            StatusCode::BAD_GATEWAY,
                            "The draft could not be saved. Try again.",
                        );
                    }
                }
                saved_draft
            }
            Err(WebmailError::Unauthorized) => return Redirect::to("/login").into_response(),
            Err(error) => return failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
        }
    };
    if is_draft {
        return Redirect::to(&format!("/mailbox/{}", identity.drafts_id)).into_response();
    }
    let rcpt: Vec<Value> = recipients
        .iter()
        .map(|email| json!({"email": email}))
        .collect();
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
            if let Some(errors) = args.get("notCreated").and_then(Value::as_object) {
                if !errors.is_empty() {
                    tracing::warn!("submission failed: {errors:?}");
                    return failure(
                        &app,
                        StatusCode::BAD_GATEWAY,
                        "The message could not be sent. It is kept in Drafts.",
                    );
                }
            }
            Redirect::to("/inbox").into_response()
        }
        Err(WebmailError::Unauthorized) => Redirect::to("/login").into_response(),
        Err(error) => failure(&app, StatusCode::BAD_GATEWAY, &error.user_message()),
    }
}

struct Identity {
    id: String,
    email: String,
    from: Value,
    drafts_id: String,
    sent_id: String,
    signature: String,
}

async fn identities(client: &JmapClient) -> Result<Vec<Identity>, WebmailError> {
    let result = client
        .get_using(
            "Identity/get",
            json!({}),
            &["urn:ietf:params:jmap:submission"],
        )
        .await?;
    let mailboxes = client.get("Mailbox/get", json!({})).await?;
    let find = |role: &str| -> String {
        mailboxes
            .get("list")
            .and_then(Value::as_array)
            .and_then(|list| {
                list.iter()
                    .find(|mailbox| mailbox.get("role").and_then(Value::as_str) == Some(role))
                    .map(|mailbox| text(mailbox, "id"))
            })
            .unwrap_or_default()
    };
    let drafts_id = find("drafts");
    let sent_id = find("sent");
    let list = result
        .get("list")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(list
        .iter()
        .filter_map(|identity| {
            let email = text(identity, "email");
            if email.is_empty() {
                return None;
            }
            let name = text(identity, "name");
            Some(Identity {
                id: text(identity, "id"),
                email: email.clone(),
                from: json!({"email": email, "name": name}),
                drafts_id: drafts_id.clone(),
                sent_id: sent_id.clone(),
                signature: text(identity, "textSignature"),
            })
        })
        .collect())
}

struct OriginalMail {
    from: String,
    reply_to: String,
    to: String,
    cc: String,
    subject: String,
    date: String,
    text: String,
}

async fn load_original(
    client: &JmapClient,
    id: &str,
) -> Result<Option<OriginalMail>, WebmailError> {
    let args = client
        .get(
            "Email/get",
            json!({
                "ids": [id],
                "properties": ["from", "replyTo", "to", "cc", "subject", "sentAt", "receivedAt", "textBody", "htmlBody", "bodyValues"],
                "bodyProperties": ["partId", "type"],
                "fetchTextBodyValues": true,
                "fetchHTMLBodyValues": true,
                "maxBodyValueBytes": MAX_BODY_BYTES
            }),
        )
        .await?;
    let Some(email) = args
        .get("list")
        .and_then(Value::as_array)
        .and_then(|list| list.first())
    else {
        return Ok(None);
    };
    let first_address = |field: &str| -> Option<String> {
        email
            .get(field)
            .and_then(Value::as_array)
            .and_then(|list| list.first())
            .and_then(|address| address.get("email"))
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let from_email = first_address("from").unwrap_or_default();
    let reply_to = first_address("replyTo").unwrap_or_else(|| from_email.clone());
    let address_list = |field: &str| -> String {
        email
            .get(field)
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|address| address.get("email").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default()
    };
    let to = address_list("to");
    let cc = address_list("cc");
    let from = email
        .get("from")
        .and_then(Value::as_array)
        .and_then(|list| list.first())
        .map(|address| {
            let email = text(address, "email");
            let name = address.get("name").and_then(Value::as_str).unwrap_or("");
            if name.is_empty() {
                email
            } else {
                format!("{name} <{email}>")
            }
        })
        .unwrap_or_else(|| from_email.clone());
    let subject = text(email, "subject");
    let date = {
        let stamp = text(email, "receivedAt");
        let stamp = if stamp.is_empty() {
            text(email, "sentAt")
        } else {
            stamp
        };
        long_date(&stamp)
    };
    let body_values = email.get("bodyValues").cloned().unwrap_or(Value::Null);
    let text_body = email
        .get("textBody")
        .and_then(Value::as_array)
        .and_then(|parts| parts.first())
        .and_then(|part| body_value(&body_values, part).map(str::to_string));
    let html_body = email
        .get("htmlBody")
        .and_then(Value::as_array)
        .and_then(|parts| parts.first())
        .and_then(|part| body_value(&body_values, part).map(str::to_string));
    let text = text_body
        .or_else(|| html_body.map(|html| html_to_text(&html)))
        .unwrap_or_default();
    Ok(Some(OriginalMail {
        from,
        reply_to,
        to,
        cc,
        subject,
        date,
        text,
    }))
}

async fn load_draft(client: &JmapClient, id: &str) -> Result<Option<ComposeDraft>, WebmailError> {
    let args = client
        .get(
            "Email/get",
            json!({
                "ids": [id],
                "properties": ["to", "cc", "bcc", "subject", "bodyValues", "textBody", "htmlBody"],
                "bodyProperties": ["partId", "type"],
                "fetchTextBodyValues": true,
                "fetchHTMLBodyValues": true,
                "maxBodyValueBytes": MAX_BODY_BYTES
            }),
        )
        .await?;
    let Some(email) = args
        .get("list")
        .and_then(Value::as_array)
        .and_then(|list| list.first())
    else {
        return Ok(None);
    };
    let addresses = |field: &str| -> String {
        email
            .get(field)
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|address| address.get("email").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default()
    };
    let body_values = email.get("bodyValues").cloned().unwrap_or(Value::Null);
    let body = email
        .get("textBody")
        .and_then(Value::as_array)
        .and_then(|parts| parts.first())
        .or_else(|| {
            email
                .get("htmlBody")
                .and_then(Value::as_array)
                .and_then(|parts| parts.first())
        })
        .and_then(|part| body_value(&body_values, part))
        .map(|raw| {
            if raw.trim_start().starts_with('<') {
                html_to_text(raw)
            } else {
                raw.to_string()
            }
        })
        .unwrap_or_default();
    Ok(Some(ComposeDraft {
        heading: "Edit draft",
        draft_id: id.to_string(),
        to: addresses("to"),
        cc: addresses("cc"),
        bcc: addresses("bcc"),
        subject: text(email, "subject"),
        body,
    }))
}

fn prefixed_subject(prefix: &str, subject: &str) -> String {
    if subject.to_lowercase().starts_with(&prefix.to_lowercase()) {
        subject.to_string()
    } else if subject.is_empty() {
        prefix.to_string()
    } else {
        format!("{prefix} {subject}")
    }
}

fn quote(text: &str) -> String {
    text.lines()
        .map(|line| format!("> {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn html_to_text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let out = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse_recipients(raw: &str) -> Vec<String> {
    raw.split([',', ';'])
        .map(str::trim)
        .filter(|part| {
            !part.is_empty()
                && part.len() <= 254
                && !part.chars().any(char::is_control)
                && !part.contains([' ', '<', '>', '"'])
                && part
                    .split_once('@')
                    .map(|(local, domain)| {
                        !local.is_empty()
                            && !local.contains('@')
                            && !domain.starts_with('.')
                            && domain.contains('.')
                            && !domain.contains('@')
                    })
                    .unwrap_or(false)
        })
        .map(str::to_string)
        .collect()
}

fn enable_links(html: &str) -> String {
    let out = html.replace("<a class=\"blocked-link\" data-href=\"", "<a href=\"");
    out.replace(
        "\" rel=\"noopener noreferrer nofollow\" title=\"Link is disabled until you confirm it\">",
        "\" rel=\"noopener noreferrer nofollow\">",
    )
}

fn text_body_html(text: &str) -> String {
    format!("<pre class=\"plain-body\">{}</pre>", escape_html(text))
}

fn address_line(email: &Value, field: &str) -> String {
    email
        .get(field)
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .map(|address| {
                    let email = text(address, "email");
                    let name = address.get("name").and_then(Value::as_str).unwrap_or("");
                    if name.is_empty() {
                        email
                    } else {
                        format!("{name} <{email}>")
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

fn percent_encode(text: &str) -> String {
    percent_encoding::utf8_percent_encode(text, percent_encoding::NON_ALPHANUMERIC).to_string()
}

fn url_form_pairs(body: &[u8]) -> Vec<(String, String)> {
    let text = String::from_utf8_lossy(body);
    text.split('&')
        .filter_map(|pair| {
            let (k, v) = pair.split_once('=')?;
            let k = percent_decode_form(k);
            let v = percent_decode_form(v);
            Some((k, v))
        })
        .collect()
}

fn percent_decode_form(raw: &str) -> String {
    let plus_spaces = raw.replace('+', " ");
    percent_encoding::percent_decode_str(&plus_spaces)
        .decode_utf8_lossy()
        .to_string()
}

fn human_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn short_date(value: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|date| date.format("%d %b %H:%M").to_string())
        .unwrap_or_else(|_| value.to_string())
}

fn long_date(value: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|date| date.format("%d %B %Y, %H:%M").to_string())
        .unwrap_or_else(|_| value.to_string())
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn number(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn valid_path_segment(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && value != "."
        && value != ".."
        && !value.contains('/')
        && !value.contains('\\')
        && !value.contains("..")
        && !value.chars().any(char::is_control)
}

#[derive(Deserialize)]
struct DownloadQuery {
    accept: Option<String>,
}

async fn download(
    State(app): State<Shared>,
    headers: HeaderMap,
    Path((_account, blob, name)): Path<(String, String, String)>,
    Query(query): Query<DownloadQuery>,
) -> Response {
    let Ok(auth) = authenticate(&app, &headers).await else {
        return Redirect::to("/login").into_response();
    };
    if !valid_path_segment(&blob) || !valid_path_segment(&name) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let client = jmap_client(&app, &auth);
    let accept = query
        .accept
        .as_deref()
        .filter(|value| !value.is_empty() && value.len() < 120 && !value.chars().any(char::is_control));
    let url = client.download_url(&blob, &name, accept);
    let auth_header = basic_auth(&auth.username, &auth.password);
    let upstream = match app
        .http
        .get(url)
        .header(header::AUTHORIZATION, auth_header.as_str())
        .send()
        .await
    {
        Ok(response) => response,
        Err(error) => {
            tracing::warn!("download failed: {error}");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };
    let status = upstream.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Redirect::to("/login").into_response();
    }
    if !status.is_success() {
        return StatusCode::BAD_GATEWAY.into_response();
    }
    let content_type = upstream
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
        .unwrap_or_else(|| "application/octet-stream".to_string());
    let inline = matches!(
        content_type
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/avif"
    );
    let disposition = if inline {
        format!("inline; filename=\"{}\"", safe_filename(&name))
    } else {
        format!("attachment; filename=\"{}\"", safe_filename(&name))
    };
    let mut response = Response::new(Body::from_stream(upstream.bytes_stream()));
    response.headers_mut().insert(
        header::HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static("sandbox"),
    );
    if let Ok(value) = HeaderValue::from_str(&content_type) {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    if let Ok(value) = HeaderValue::from_str(&disposition) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    response
}

fn safe_filename(name: &str) -> String {
    name.chars()
        .map(|ch| match ch {
            '"' | '\\' | '/' | '\r' | '\n' => '_',
            other => other,
        })
        .take(120)
        .collect()
}

fn safe_attachment_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|ch| !ch.is_control())
        .take(120)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "attachment".to_string()
    } else {
        trimmed.to_string()
    }
}

fn clean_content_type(raw: &str) -> String {
    let kind = raw
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let valid = !kind.is_empty()
        && kind.len() <= 100
        && kind.contains('/')
        && kind
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '.' | '+' | '-'));
    if valid {
        kind
    } else {
        "application/octet-stream".to_string()
    }
}

fn find_mailbox<'a>(boxes: &'a [MailboxInfo], target: &str) -> Option<&'a MailboxInfo> {
    boxes
        .iter()
        .find(|mailbox| mailbox.role.as_deref() == Some(target))
        .or_else(|| boxes.iter().find(|mailbox| mailbox.id == target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipients_are_validated() {
        assert_eq!(
            parse_recipients(" a@example.com, b@example.org ; bad "),
            vec!["a@example.com", "b@example.org"]
        );
        assert!(parse_recipients("no-at-sign").is_empty());
        assert!(parse_recipients("two@at@example.com").is_empty());
        assert!(parse_recipients("a@b").is_empty());
        assert!(parse_recipients("a@b.co\r\nX:y").is_empty());
        assert!(parse_recipients("").is_empty());
    }

    #[test]
    fn links_are_only_enabled_explicitly() {
        let blocked = r#"<a class="blocked-link" data-href="https://example.com" rel="noopener noreferrer nofollow" title="Link is disabled until you confirm it">x</a>"#;
        let enabled = enable_links(blocked);
        assert!(enabled.contains("href=\"https://example.com\""));
        assert!(!enabled.contains("data-href"));
    }

    #[test]
    fn filenames_and_segments_are_validated() {
        assert_eq!(safe_filename("a\"b\\c/d\r\n.exe"), "a_b_c_d__.exe");
        assert!(valid_path_segment("blob-123"));
        assert!(!valid_path_segment(".."));
        assert!(!valid_path_segment("../secret"));
        assert!(!valid_path_segment("a/b"));
        assert!(!valid_path_segment(""));
    }

    #[test]
    fn xff_takes_rightmost_untrusted_ip() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("1.2.3.4, 203.0.113.9"),
        );
        let peer: IpAddr = "127.0.0.1".parse().unwrap();
        assert_eq!(
            client_ip(&headers, peer),
            "203.0.113.9".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn search_filter_parses_operators_and_ticket_tags() {
        let filter = build_search_filter(
            Some("mb-1"),
            Some("from:alice@example.com has:attachment urgent"),
            Some("open"),
        );
        assert_eq!(filter["inMailbox"], "mb-1");
        assert_eq!(filter["from"], "alice@example.com");
        assert_eq!(filter["hasAttachment"], true);
        assert_eq!(filter["text"], "urgent");
        assert_eq!(filter["hasKeyword"], "$ticket_open");
    }

    #[test]
    fn attachment_names_and_types_are_cleaned() {
        assert_eq!(safe_attachment_name("report\r\n.pdf"), "report.pdf");
        assert_eq!(safe_attachment_name("   "), "attachment");
        assert_eq!(safe_attachment_name(&"x".repeat(300)).len(), 120);
        assert_eq!(
            clean_content_type("Application/PDF; name=x"),
            "application/pdf"
        );
        assert_eq!(clean_content_type("image/png"), "image/png");
        assert_eq!(clean_content_type(""), "application/octet-stream");
        assert_eq!(
            clean_content_type("text/html\r\nX: y"),
            "application/octet-stream"
        );
        assert_eq!(clean_content_type("no-slash"), "application/octet-stream");
    }

    #[test]
    fn mailbox_targets_resolve_by_role_then_id() {
        let boxes = vec![
            MailboxInfo {
                id: "a".into(),
                name: "Inbox".into(),
                role: Some("inbox".into()),
                unread: 0,
                total: 0,
            },
            MailboxInfo {
                id: "b".into(),
                name: "Deleted Items".into(),
                role: Some("trash".into()),
                unread: 0,
                total: 0,
            },
            MailboxInfo {
                id: "x".into(),
                name: "Archive".into(),
                role: None,
                unread: 0,
                total: 0,
            },
        ];
        assert_eq!(find_mailbox(&boxes, "trash").unwrap().id, "b");
        assert_eq!(find_mailbox(&boxes, "x").unwrap().name, "Archive");
        assert!(find_mailbox(&boxes, "nope").is_none());
    }

    #[test]
    fn compose_fields_are_bounded() {
        let mut fields = ComposeFields::default();
        fields.set("subject", "hello".into());
        fields.set("body", "text".into());
        fields.set("action", "draft".into());
        assert!(fields.bounded());
        fields.subject = "bad\r\nheader".into();
        assert!(!fields.bounded());
        fields.subject = "ok".into();
        fields.draft_id = "x".repeat(129);
        assert!(!fields.bounded());
    }

    #[test]
    fn decoy_paths_are_recognised() {
        for path in [
            "/admin",
            "/wp-login.php",
            "/.env",
            "/.git/config",
            "/phpmyadmin/index.php",
            "/actuator/health",
        ] {
            assert!(decoy_path(path), "{path}");
        }
        for path in ["/", "/login", "/inbox", "/mailbox/a", "/assets/style.css"] {
            assert!(!decoy_path(path), "{path}");
        }
    }

    #[test]
    fn honeypot_addresses_match_exactly() {
        let traps = vec!["trap@example.com".to_string()];
        assert!(is_honeypot(" Trap@Example.com ", &traps));
        assert!(!is_honeypot("contact@example.com", &traps));
        assert!(!is_honeypot("", &traps));
        assert!(!is_honeypot("trap@example.com", &[]));
    }
}
