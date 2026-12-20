# Meskd Mail

A minimal, server-rendered Rust webmail server built for [Stalwart Mail Server](https://stalw.art/) and any RFC 8620 / RFC 8621 JMAP server.

No client-side JavaScript framework, no database of its own, and no plaintext credentials on disk. Credentials live only in zeroized memory for the lifetime of an active browser session.

## What it does

- Connects directly to Stalwart or any RFC 8620 JMAP server using standard `/.well-known/jmap` discovery (with automatic `/jmap/session` fallback and origin pinning)
- Server-rendered HTML and embedded font/CSS with zero external CDN requests
- Multi-account switcher in one browser session, with quick switching between mailboxes
- Full mailbox management: create, rename and delete custom folders, bulk triage (read, unread, star, move, delete), empty Trash, and permanent delete inside Trash
- Conversation thread strip on open messages (`Thread/get`)
- Operator search across all folders (`from:`, `to:`, `subject:`, `has:attachment`)
- JMAP keyword workflow tags (`$ticket_open`, `$ticket_waiting`, `$ticket_closed`) with dedicated sidebar views
- Compose, reply, reply-all, forward, save drafts, multipart attachments, and customizable reply templates
- Safe HTML reader powered by `ammonia`: scripts and event handlers stripped, remote images blocked by default, links disabled until explicitly enabled per view, and attachments proxied with `Content-Security-Policy: sandbox`
- Keyboard shortcuts (`c` compose, `/` search, `j`/`k` navigate, `r` reply, `Esc` blur)
- Optional honeypot addresses and decoy admin paths with automatic IP / IPv6 `/64` bans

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

All settings come from environment variables (`MESKD_MAIL_*`; legacy `MESKD_WEBMAIL_*` names are also accepted as fallback):

| Variable | Default | Description |
| --- | --- | --- |
| `MESKD_MAIL_BIND` | `127.0.0.1:8082` | Socket address to listen on |
| `MESKD_MAIL_JMAP_URL` | `http://127.0.0.1:8080` | Base URL of the upstream JMAP server (Stalwart) |
| `MESKD_MAIL_BRAND` | `Meskd Mail` | Title shown in the header and sign-in screen |
| `MESKD_MAIL_SESSION_MINUTES` | `120` | Idle session lifetime in minutes |
| `MESKD_MAIL_MAX_SESSIONS` | `100` | Maximum concurrent in-memory sessions |
| `MESKD_MAIL_SECURE_COOKIES` | `true` | Emit `__Host-` + `Secure` cookies and HSTS (set `false` for plain HTTP LAN access) |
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
