# Meskd Mail

A self-hosted, single-binary Rust webmail client built for [Stalwart Mail Server](https://stalw.art/) and any RFC 8620 / RFC 8621 JMAP server.

Zero client-side frameworks, zero external CDNs, zero local database, and no plaintext credentials on disk. Credentials live only in zeroized memory for the lifetime of an active browser session.

## What it does

- Connects directly to Stalwart or any RFC 8620 JMAP server using `/.well-known/jmap` discovery (with `/jmap/session` fallback and strict origin pinning)
- Full-viewport responsive 3-pane workspace with embedded IBM Plex Sans font and monochrome SVG icons
- Multi-account sessions with live per-account Inbox unread counts in the rail and one-click switching
- Inline stacked conversation threads (`Thread/get`) with collapsible older messages and a docked quick-reply box (Reply, Reply all, Forward, templates, `Ctrl+Enter` send)
- Floating/docked Compose drawer with minimize/expand, interactive To/Cc/Bcc recipient chips, recent-contact autocomplete, drag-and-drop multi-file uploads, automatic draft saving, and one-click reply templates
- Sender display name and signature editor backed by JMAP `Identity/set`
- Instant search across folders (`from:`, `to:`, `subject:`, `has:attachment`) with clickable filter chips (`Unread`, `Starred`, `Has file`, `Open`, `Waiting`)
- Hover quick-actions on rows, bulk triage, Undo toast notifications, custom folder create/rename/delete, Empty Trash, and JMAP keyword workflow tags (`$ticket_open`, `$ticket_waiting`, `$ticket_closed`)
- Defense-in-depth reader: `ammonia`-sanitized HTML, remote tracking images blocked by default and only loaded inside a sandboxed `script-src 'none'` iframe on click, external links disabled until enabled per view with confirmation, and attachments proxied with `Content-Security-Policy: sandbox`
- Keyboard shortcuts (`?` help modal, `c` compose, `/` search, `j`/`k` navigate, `e` archive, `#` delete, `s` star, `u` unread, `r`/`a`/`f` reply/all/forward, `Ctrl+Enter` send)
- Hardened session security: 256-bit CSPRNG session IDs with rotation on login, pre-auth double-submit CSRF, `X-CSRF-Token` + `Sec-Fetch-Site`/`Origin` enforcement on all API mutations, per-session serialization lock, IPv6 `/64` rate limiting, and optional honeypot / decoy path IP bans

## Quick start

```sh
cargo build --release
```

Set the JMAP endpoint and bind address:

```sh
export MESKD_MAIL_BIND=127.0.0.1:8082
export MESKD_MAIL_JMAP_URL=http://127.0.0.1:8080
export MESKD_MAIL_SECURE_COOKIES=false
./target/release/meskd-mail
```

Open `http://127.0.0.1:8082` and sign in with any account hosted by your Stalwart or JMAP server.

## Configuration

All settings come from environment variables (`MESKD_MAIL_*`; legacy `MESKD_WEBMAIL_*` names are accepted as fallback):

| Variable | Default | Description |
| --- | --- | --- |
| `MESKD_MAIL_BIND` | `127.0.0.1:8082` | Socket address to listen on |
| `MESKD_MAIL_JMAP_URL` | `http://127.0.0.1:8080` | Base URL of the upstream JMAP server (Stalwart) |
| `MESKD_MAIL_BRAND` | `Meskd Mail` | Title shown in the header and sign-in screen |
| `MESKD_MAIL_SESSION_MINUTES` | `120` | Idle session lifetime in minutes |
| `MESKD_MAIL_MAX_SESSIONS` | `100` | Maximum concurrent in-memory sessions |
| `MESKD_MAIL_SECURE_COOKIES` | `true` | Emit `__Host-` + `Secure` cookies, HSTS and COOP (set `false` for plain HTTP LAN access) |
| `MESKD_MAIL_ACCOUNTS` | empty | Optional comma-separated list of addresses shown only after sign-in when adding another account |
| `MESKD_MAIL_HONEYPOTS` | empty | Optional comma-separated trap addresses that trigger an IP ban if targeted |
| `MESKD_MAIL_BAN_MINUTES` | `1440` | Ban duration in minutes for honeypot or decoy hits |

## Running with systemd

A hardened systemd unit is included under [deploy/meskd-mail.service](deploy/meskd-mail.service) along with [deploy/meskd-mail.env.example](deploy/meskd-mail.env.example).

1. Build or install the binary at `/opt/meskd-mail/meskd-mail`.
2. Create a dedicated system user: `sudo useradd --system --no-create-home --shell /usr/sbin/nologin meskd-mail`.
3. Copy `deploy/meskd-mail.env.example` to `/etc/meskd-mail.env`, set `chmod 0600` and edit values for your server.
4. Copy `deploy/meskd-mail.service` to `/etc/systemd/system/meskd-mail.service`, then run:

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now meskd-mail
```

When exposing `meskd-mail` over HTTPS behind a reverse proxy (Caddy or Nginx), leave `MESKD_MAIL_SECURE_COOKIES=true` so cookies carry the `__Host-` prefix and `Secure` flag.

## Security

See [SECURITY.md](SECURITY.md) for the security model and responsible disclosure instructions.

## License

[MIT](LICENSE)
