# Security

## Architecture

- **No local password database:** `meskd-mail` never writes credentials, mail bodies, or sessions to disk. Active session credentials are kept in memory with `zeroize` and wiped on sign-out, expiry, or process exit.
- **Session security:** Session identifiers and CSRF tokens are 256-bit values generated directly from the OS CSPRNG (`getrandom`). Session IDs and CSRF tokens rotate on login, and login itself requires a double-submit pre-auth CSRF token.
- **Origin-pinned JMAP discovery:** `apiUrl`, `uploadUrl`, and `downloadUrl` discovered from `/.well-known/jmap` are verified against the configured upstream origin so a compromised redirect cannot redirect authenticated requests to an external host.
- **Account-scoped attachment proxy:** Attachment and inline CID downloads are pinned to the authenticated user's JMAP `accountId`, strictly validate path segments, and ship with `Content-Security-Policy: sandbox` and `X-Content-Type-Options: nosniff`.
- **HTML sanitization:** HTML email bodies pass through `ammonia` before rendering. Remote images are blocked and links are neutralized until explicitly enabled per message view.
- **Strict response headers:** Every response sets `Content-Security-Policy` with a per-request nonce (no `unsafe-inline` scripts), `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`, `Cache-Control: no-store`, and conditional HSTS when `MESKD_MAIL_SECURE_COOKIES=true`.
- **Rate limiting and honeypots:** Failed logins are rate-limited per client IP (grouping IPv6 by `/64` prefix). Optional honeypot addresses and common scanner decoy paths trigger automatic IP bans.

## Reporting a vulnerability

Report security issues privately to `security@meskd.com`. Please do not open public GitHub issues for unpatched vulnerabilities.

Meskd's responsible disclosure policy is published at https://meskd.com/legal/responsible-disclosure.
