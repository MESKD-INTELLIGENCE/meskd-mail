pub const PLEX_SANS: &[u8] = include_bytes!("../assets/fonts/plex-sans-latin.woff2");

pub const CSS: &str = r#"
@font-face{font-family:"IBM Plex Sans";src:url("/assets/plex-sans-latin.woff2") format("woff2");font-weight:100 700;font-display:swap}
:root{color-scheme:dark;--bg:#0e1014;--surface:#15181d;--surface-2:#1d2129;--surface-3:#242934;--line:#282e38;--line-strong:#4a5364;--ink:#f2f4f7;--text:#cfd5df;--muted:#98a2b3;--accent:#e2e5e9;--accent-hover:#ffffff;--accent-ink:#15181d;--ok:#5cc98d;--ok-bg:#12241b;--warn:#e5b95c;--warn-bg:#241e10;--warn-line:#6e5720;--danger:#ea6d63;--danger-bg:#281414;--sans:"IBM Plex Sans","Segoe UI",system-ui,sans-serif;--mono:ui-monospace,SFMono-Regular,Consolas,monospace;--radius:4px}
*,*::before,*::after{box-sizing:border-box}
html{-webkit-text-size-adjust:100%;scrollbar-gutter:stable}
body{margin:0;background:var(--bg);color:var(--text);font:400 15px/1.6 var(--sans);-webkit-font-smoothing:antialiased}
a{color:inherit}
h1,h2,h3{margin:0;color:var(--ink)}
h1{font-size:28px;line-height:1.15;font-weight:600;letter-spacing:-.02em}
h2{font-size:17px;line-height:1.3;font-weight:600}
:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
::selection{background:var(--accent);color:var(--accent-ink)}
.bar{background:var(--surface);border-bottom:1px solid var(--line);color:var(--muted);position:sticky;top:0;z-index:30}
.bar-in{display:flex;align-items:center;gap:16px;width:min(100% - 32px,1400px);margin-inline:auto;min-height:52px}
.brand{display:inline-flex;align-items:baseline;gap:8px;margin-right:auto;text-decoration:none;color:var(--ink)}
.brand b{font-size:16px;font-weight:600;letter-spacing:-.015em}
.bar-search{display:flex;align-items:center;gap:6px}
.bar-search input{width:220px;min-height:32px;padding:4px 10px;border:1px solid var(--line-strong);border-radius:var(--radius);background:var(--bg);color:var(--ink);font:400 13.5px var(--sans)}
.bar-search input:focus{border-color:var(--accent)}
.bar form{margin:0}
.linkish{padding:6px 2px;border:0;background:none;color:var(--muted);font:500 13.5px var(--sans);cursor:pointer;text-decoration:none;white-space:nowrap}
.linkish:hover{color:var(--ink)}
.bar-compose{padding:6px 12px;border-radius:var(--radius);background:var(--accent);color:var(--accent-ink);font:600 13.5px var(--sans);text-decoration:none;white-space:nowrap}
.bar-compose:hover{background:var(--accent-hover)}
.switcher{display:inline-flex;align-items:center;gap:6px}
.switcher select{max-width:22ch;min-height:32px;padding:4px 8px;border:1px solid var(--line-strong);border-radius:var(--radius);background:var(--bg);color:var(--ink);font:400 13px var(--sans)}
.who{color:var(--ink);font-size:13.5px;font-weight:500;max-width:24ch;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.wrap{width:min(100% - 32px,1400px);margin-inline:auto;padding:20px 0 48px}
.grid{display:grid;grid-template-columns:224px minmax(0,380px) minmax(0,1fr);border:1px solid var(--line);border-radius:var(--radius);background:var(--surface);min-height:calc(100vh - 110px);overflow:hidden}
.grid.reader-only{grid-template-columns:224px minmax(0,1fr)}
.pane{border-right:1px solid var(--line);min-width:0}
.pane:last-child{border-right:0}
.side{padding:14px 0;display:flex;flex-direction:column;gap:4px}
.side-head{padding:10px 16px 6px;color:var(--muted);font-size:12px;font-weight:600}
.mailbox{display:flex;align-items:center;gap:8px;padding:8px 16px;color:var(--text);text-decoration:none;font-size:14px;border-left:2px solid transparent}
.mailbox:hover{background:var(--surface-2)}
.mailbox[aria-current="page"]{background:var(--surface-2);border-left-color:var(--accent);font-weight:600;color:var(--ink)}
.mailbox .count{margin-left:auto;color:var(--muted);font-size:12px;font-variant-numeric:tabular-nums}
.side-empty{padding:4px 16px;color:var(--muted);font-size:13.5px}
.side-manage{margin-top:auto;padding:12px 16px 4px;border-top:1px solid var(--line)}
.side-manage summary{cursor:pointer;font-size:13px;color:var(--muted);padding:4px 0;list-style:none}
.side-manage summary:hover{color:var(--ink)}
.side-manage form{display:grid;gap:6px;margin-top:8px}
.side-manage input,.side-manage select{width:100%;min-height:32px;padding:4px 8px;border:1px solid var(--line-strong);border-radius:var(--radius);background:var(--bg);color:var(--ink);font:400 13px var(--sans)}
.list-head{display:flex;align-items:center;justify-content:space-between;gap:10px;padding:14px 16px 10px;border-bottom:1px solid var(--line)}
.list-head h2{font-size:16px}
.list-head .pager{display:flex;align-items:center;gap:8px;font-size:12.5px;color:var(--muted);font-variant-numeric:tabular-nums}
.list-head .pager a{color:var(--ink);text-decoration:none;padding:2px 6px;border:1px solid var(--line-strong);border-radius:var(--radius)}
.search{display:flex;gap:6px;padding:10px 16px;border-bottom:1px solid var(--line)}
.search input{flex:1;min-width:0;min-height:34px;padding:6px 10px;border:1px solid var(--line-strong);border-radius:var(--radius);background:var(--bg);color:var(--ink);font:400 13.5px var(--sans)}
.search input:focus{border-color:var(--accent)}
.bulk-bar{display:flex;flex-wrap:wrap;align-items:center;gap:6px;padding:8px 16px;border-bottom:1px solid var(--line);background:var(--bg)}
.bulk-bar label{display:inline-flex;align-items:center;gap:6px;font-size:12.5px;color:var(--muted);cursor:pointer;margin-right:4px}
.bulk-bar select{min-height:30px;padding:2px 6px;border:1px solid var(--line-strong);border-radius:var(--radius);background:var(--surface);color:var(--ink);font:400 12.5px var(--sans)}
.bulk-bar .btn-sm{min-height:30px;padding:0 10px;font-size:12.5px}
.rows{list-style:none;margin:0;padding:0}
.row{display:flex;align-items:flex-start;border-bottom:1px solid var(--line)}
.row:hover{background:var(--surface-2)}
.row.is-selected{background:var(--surface-3)}
.row-check{flex:none;padding:14px 0 14px 14px}
.row-check input{width:15px;height:15px;accent-color:var(--accent);cursor:pointer}
.row a{flex:1;min-width:0;display:block;padding:11px 14px 11px 10px;text-decoration:none;color:var(--text)}
.row .meta-top{display:flex;align-items:center;gap:6px;min-width:0}
.row .from{color:var(--ink);font-weight:600;font-size:14px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:1}
.row .when{color:var(--muted);font-size:12px;font-variant-numeric:tabular-nums;flex:none}
.row .subject{display:block;margin-top:2px;font-size:13.5px;color:var(--ink);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.row.is-read .from,.row.is-read .subject{font-weight:400;color:var(--text)}
.row .preview{display:block;margin-top:2px;font-size:12.5px;color:var(--muted);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.row .unread{display:inline-block;width:7px;height:7px;border-radius:50%;background:var(--accent);flex:none}
.row .starred{color:var(--warn);font-size:12px;flex:none}
.pill{display:inline-block;padding:1px 6px;border-radius:3px;font-size:11px;font-weight:600;border:1px solid var(--line-strong);color:var(--muted);flex:none}
.pill.open{border-color:var(--ok);color:var(--ok);background:var(--ok-bg)}
.pill.waiting{border-color:var(--warn-line);color:var(--warn);background:var(--warn-bg)}
.pill.closed{border-color:var(--line-strong);color:var(--muted)}
.empty{padding:28px 16px;color:var(--muted);font-size:14px}
.reader{padding:22px 26px 40px;min-width:0}
.reader-head h1{font-size:clamp(20px,2.2vw,26px)}
.meta{margin:8px 0 0;color:var(--muted);font-size:13.5px}
.meta b{color:var(--ink);font-weight:600}
.actions{display:flex;flex-wrap:wrap;gap:8px;margin:16px 0;padding:12px 0;border-top:1px solid var(--line);border-bottom:1px solid var(--line)}
.actions .move{display:flex;gap:6px;align-items:center}
.actions select{min-height:34px;padding:4px 8px;border:1px solid var(--line-strong);border-radius:var(--radius);background:var(--bg);color:var(--ink);font:400 13.5px var(--sans)}
.actions form{margin:0}
.btn{display:inline-flex;align-items:center;justify-content:center;min-height:34px;padding:0 12px;border:1px solid var(--line-strong);border-radius:var(--radius);background:transparent;color:var(--ink);font:500 13.5px var(--sans);text-decoration:none;cursor:pointer;white-space:nowrap}
.btn:hover{border-color:var(--muted);background:var(--surface-2)}
.btn-primary{background:var(--accent);border-color:var(--accent);color:var(--accent-ink);font-weight:600}
.btn-primary:hover{background:var(--accent-hover);border-color:var(--accent-hover)}
.btn-danger{border-color:var(--danger);color:var(--danger);background:transparent}
.btn-danger:hover{background:var(--danger-bg)}
.btn[disabled]{opacity:.55;cursor:default}
.notice{margin:14px 0;padding:10px 14px;border:1px solid var(--warn-line);background:var(--warn-bg);color:var(--warn);font-size:13.5px;border-radius:var(--radius)}
.notice.warn{border-color:var(--danger);background:var(--danger-bg);color:#f3a39b}
.notice form{display:inline;margin:0}
.notice .linkish{color:inherit;text-decoration:underline;font-size:inherit}
.thread-strip{margin:14px 0;padding:10px 14px;border:1px solid var(--line);border-radius:var(--radius);background:var(--bg)}
.thread-strip h2{font-size:13px;color:var(--muted);margin-bottom:6px}
.thread-strip ul{list-style:none;margin:0;padding:0;display:grid;gap:4px}
.thread-strip a{display:flex;justify-content:space-between;gap:12px;padding:4px 6px;border-radius:3px;text-decoration:none;font-size:13px;color:var(--text)}
.thread-strip a:hover{background:var(--surface-2)}
.thread-strip a[aria-current="page"]{background:var(--surface-2);color:var(--ink);font-weight:600}
.body{margin-top:20px;overflow-wrap:anywhere;font-size:15px;line-height:1.65;max-width:74ch}
.body table{max-width:100%!important}
.body img{max-width:100%;height:auto}
.body pre{overflow:auto;padding:12px;background:var(--bg);border:1px solid var(--line);border-radius:var(--radius);font-family:var(--mono);font-size:13px}
.body blockquote{margin:1em 0;padding-left:14px;border-left:2px solid var(--line-strong);color:var(--muted)}
.plain-body{margin:0;white-space:pre-wrap;font-family:inherit}
.blocked-img{display:inline-block;margin:4px 0;padding:6px 10px;border:1px dashed var(--line-strong);background:var(--bg);color:var(--muted);font-size:12.5px;border-radius:var(--radius)}
.blocked-link{color:var(--muted)!important;text-decoration:underline dotted!important;cursor:help}
.attachments{margin-top:24px;padding-top:16px;border-top:1px solid var(--line)}
.attachments h2{font-size:14.5px}
.attachments ul{list-style:none;margin:8px 0 0;padding:0;display:flex;flex-wrap:wrap;gap:8px}
.attachments a{display:inline-block;padding:6px 10px;border:1px solid var(--line-strong);border-radius:var(--radius);background:var(--bg);color:var(--ink);font-size:13px;text-decoration:none}
.attachments a:hover{border-color:var(--accent)}
.attachments span{color:var(--muted);font-size:12px}
.auth{width:min(100% - 32px,400px);margin:10vh auto 0}
.auth .panel{padding:28px;border:1px solid var(--line);border-radius:var(--radius);background:var(--surface)}
.auth p.lede{color:var(--muted);margin:8px 0 20px;font-size:14px}
.field{display:block;margin:0 0 14px}
.field span{display:block;margin-bottom:5px;color:var(--ink);font-size:13.5px;font-weight:600}
.field input,.field select,.field textarea{width:100%;min-height:42px;padding:9px 11px;border:1px solid var(--line-strong);border-radius:var(--radius);background:var(--bg);color:var(--ink);font:400 15px var(--sans)}
.field input[type="file"]{padding:7px 10px}
.field textarea{min-height:260px;resize:vertical;line-height:1.6}
.field input:focus,.field select:focus,.field textarea:focus{border-color:var(--accent)}
.field ::placeholder{color:#778192;opacity:1}
.hint-inline{display:block;margin-top:5px;color:var(--muted);font-size:12.5px;font-weight:400}
.error{margin:0 0 14px;padding:10px 12px;border:1px solid var(--danger);background:var(--danger-bg);color:#f3a39b;font-size:13.5px;border-radius:var(--radius)}
.hint{margin:16px 0 0;color:var(--muted);font-size:13px}
.account-picks{display:flex;flex-wrap:wrap;gap:6px;margin:0 0 18px}
.account-picks a{padding:5px 9px;border:1px solid var(--line-strong);border-radius:var(--radius);background:var(--bg);color:var(--ink);font-size:12.5px;text-decoration:none}
.account-picks a:hover{border-color:var(--accent)}
.failure{width:min(100% - 32px,520px);margin:10vh auto 0}
.failure .panel{padding:28px;border:1px solid var(--line);border-radius:var(--radius);background:var(--surface)}
.compose{max-width:740px}
.template-bar{display:flex;flex-wrap:wrap;gap:6px;margin:14px 0 18px;padding:12px;border:1px solid var(--line);border-radius:var(--radius);background:var(--surface)}
.template-bar span{width:100%;font-size:12.5px;color:var(--muted);font-weight:600}
.template-bar a{padding:4px 9px;border:1px solid var(--line-strong);border-radius:var(--radius);font-size:12.5px;text-decoration:none;color:var(--text)}
.template-bar a:hover{border-color:var(--accent);color:var(--ink)}
.sr{position:absolute;width:1px;height:1px;margin:-1px;padding:0;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap;border:0}
@media (max-width: 1020px){
.grid,.grid.reader-only{grid-template-columns:minmax(0,1fr);min-height:0}
.pane{border-right:0;border-bottom:1px solid var(--line)}
.side{flex-direction:row;flex-wrap:wrap;padding:10px}
.side-head,.side-empty,.side-manage{width:100%;padding:4px 8px}
.mailbox{padding:7px 10px;border-left:0;border-bottom:2px solid transparent}
.mailbox[aria-current="page"]{border-left:0;border-bottom-color:var(--accent)}
.reader{padding:18px}
}
@media (max-width: 720px){
.bar-in{flex-wrap:wrap;gap:8px 12px;padding:8px 0}
.bar-search{order:10;width:100%}
.bar-search input{flex:1;width:auto}
.who,.switcher select{max-width:16ch}
}
@media (prefers-reduced-motion: reduce){*{scroll-behavior:auto!important;transition:none!important}}
"#;
