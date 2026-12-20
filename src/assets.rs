pub const PLEX_SANS: &[u8] = include_bytes!("../assets/fonts/plex-sans-latin.woff2");

pub const CSS: &str = r#"
@font-face{font-family:"IBM Plex Sans";src:url("/assets/plex-sans-latin.woff2") format("woff2");font-weight:100 700;font-display:swap}
:root{color-scheme:dark;--bg:#0c0e12;--rail:#11141a;--surface:#151921;--surface-2:#1b202b;--surface-3:#222836;--line:#242a36;--line-strong:#343d4e;--ink:#f3f5f8;--text:#cbd2de;--muted:#8892a4;--accent:#e6ebf2;--accent-hover:#ffffff;--accent-ink:#0f1115;--star:#e5b94c;--open:#4ec985;--open-bg:#11261b;--wait:#e5b94c;--wait-bg:#261f0e;--danger:#e66b60;--danger-bg:#2a1414;--sans:"IBM Plex Sans","Segoe UI",system-ui,sans-serif;--mono:ui-monospace,SFMono-Regular,Consolas,monospace;--r-sm:6px;--r-md:10px;--r-lg:14px;--shadow:0 18px 48px rgba(0,0,0,.55)}
*,*::before,*::after{box-sizing:border-box}
html{-webkit-text-size-adjust:100%;height:100%}
body{margin:0;min-height:100%;background:var(--bg);color:var(--text);font:400 14px/1.55 var(--sans);-webkit-font-smoothing:antialiased}
body.app-body{height:100vh;overflow:hidden}
a{color:inherit}
button,input,select,textarea{font:inherit;color:inherit}
h1,h2,h3,h4{margin:0;color:var(--ink)}
:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
::selection{background:var(--accent);color:var(--accent-ink)}
.sr{position:absolute;width:1px;height:1px;margin:-1px;padding:0;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap;border:0}
.boot-state{display:grid;place-items:center;height:100vh;color:var(--muted);font-size:14px}

.app-shell{display:grid;grid-template-rows:56px minmax(0,1fr);height:100vh;background:var(--bg)}
.topbar{display:flex;align-items:center;gap:12px;padding:0 16px;background:var(--rail);border-bottom:1px solid var(--line);z-index:20}
.top-left{display:flex;align-items:center;gap:10px;width:228px;flex:none}
.menu-btn{display:none;align-items:center;justify-content:center;width:34px;height:34px;border:1px solid transparent;border-radius:var(--r-sm);background:none;color:var(--ink);cursor:pointer}
.menu-btn:hover{background:var(--surface-2)}
.brand-link{display:inline-flex;align-items:center;gap:9px;text-decoration:none;color:var(--ink);font-weight:600;font-size:15px;letter-spacing:-.015em}
.brand-mark{display:grid;place-items:center;width:26px;height:26px;border-radius:7px;background:var(--accent);color:var(--accent-ink);font-weight:700;font-size:13px}
.search-box{display:flex;align-items:center;gap:8px;flex:1;max-width:680px;height:38px;padding:0 12px;background:var(--surface);border:1px solid var(--line);border-radius:999px;transition:border-color .15s,background .15s}
.search-box:focus-within{border-color:var(--line-strong);background:var(--surface-2)}
.search-box input{flex:1;min-width:0;border:0;background:none;color:var(--ink);font-size:13.5px;outline:none}
.search-box input::placeholder{color:var(--muted)}
.search-icon{color:var(--muted);flex:none;display:inline-flex}
.chip-row{display:flex;align-items:center;gap:6px;flex:none}
.fchip{padding:3px 9px;border:1px solid var(--line-strong);border-radius:999px;background:transparent;color:var(--muted);font-size:12px;font-weight:500;cursor:pointer;white-space:nowrap}
.fchip:hover{color:var(--ink);border-color:var(--muted)}
.fchip.is-on{background:var(--accent);border-color:var(--accent);color:var(--accent-ink);font-weight:600}
.top-right{display:flex;align-items:center;gap:6px;margin-left:auto}
.icon-btn{display:inline-flex;align-items:center;justify-content:center;gap:6px;min-width:34px;height:34px;padding:0 9px;border:1px solid transparent;border-radius:var(--r-sm);background:none;color:var(--text);cursor:pointer;font-size:13px;white-space:nowrap}
.icon-btn:hover{background:var(--surface-2);color:var(--ink)}
.icon-btn.active{background:var(--surface-3);color:var(--ink)}
.acct-pill{display:inline-flex;align-items:center;gap:8px;height:34px;padding:0 10px 0 6px;border:1px solid var(--line);border-radius:999px;background:var(--surface);color:var(--ink);font-size:12.5px;font-weight:500;cursor:pointer}
.acct-pill:hover{border-color:var(--line-strong);background:var(--surface-2)}
.avatar{display:grid;place-items:center;width:24px;height:24px;border-radius:50%;background:var(--surface-3);color:var(--ink);font-size:11px;font-weight:600;flex:none;text-transform:uppercase}
.avatar.lg{width:34px;height:34px;font-size:13px}

.workspace{display:grid;grid-template-columns:244px minmax(320px,420px) minmax(0,1fr);min-height:0;overflow:hidden}
.rail{display:flex;flex-direction:column;background:var(--rail);border-right:1px solid var(--line);padding:14px 10px;overflow-y:auto;gap:16px;scrollbar-width:thin;scrollbar-color:var(--line-strong) transparent}
.nav-ic{display:inline-flex;width:16px;height:16px;flex:none;color:var(--muted)}
.nav-item.is-active .nav-ic,.nav-item:hover .nav-ic{color:var(--ink)}
.nav-ic svg,.search-icon svg,.icon-btn svg{width:16px;height:16px;display:block}
.compose-btn{display:flex;align-items:center;justify-content:center;gap:8px;width:100%;height:42px;border:0;border-radius:var(--r-md);background:var(--accent);color:var(--accent-ink);font-size:14px;font-weight:600;cursor:pointer}
.compose-btn:hover{background:var(--accent-hover)}
.rail-group{display:flex;flex-direction:column;gap:2px}
.rail-title{display:flex;align-items:center;justify-content:space-between;padding:4px 10px;color:var(--muted);font-size:11.5px;font-weight:600}
.rail-add{border:0;background:none;color:var(--muted);cursor:pointer;padding:2px 6px;border-radius:4px;font-size:14px;line-height:1}
.rail-add:hover{background:var(--surface-2);color:var(--ink)}
.rail-empty{padding:4px 10px;font-size:12px;color:var(--muted)}
.ml-auto{margin-left:auto}
.modal-actions{display:flex;gap:8px;flex-wrap:wrap;align-items:center}
.modal-actions-end{display:flex;gap:8px;justify-content:flex-end}
.nav-item{display:flex;align-items:center;gap:10px;width:100%;padding:7px 10px;border:0;border-radius:var(--r-sm);background:none;color:var(--text);font-size:13.5px;text-align:left;cursor:pointer;position:relative}
.nav-item:hover{background:var(--surface-2);color:var(--ink)}
.nav-item.is-active{background:var(--surface-3);color:var(--ink);font-weight:600}
.nav-item .nav-label{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.nav-item .nav-badge{font-size:11.5px;font-variant-numeric:tabular-nums;color:var(--ink);background:var(--surface-2);padding:1px 7px;border-radius:999px;font-weight:600}
.nav-item.is-active .nav-badge{background:var(--accent);color:var(--accent-ink)}
.nav-item .folder-ops{display:none;gap:2px}
.nav-item:hover .folder-ops{display:inline-flex}
.nav-item .folder-ops button{border:0;background:none;color:var(--muted);cursor:pointer;padding:2px 4px;border-radius:4px;font-size:11px}
.nav-item .folder-ops button:hover{background:var(--bg);color:var(--ink)}
.dot-status{width:7px;height:7px;border-radius:50%;flex:none}
.dot-open{background:var(--open)}
.dot-wait{background:var(--wait)}
.dot-closed{background:var(--muted)}
.acct-item{display:flex;align-items:center;gap:8px;width:100%;padding:6px 10px;border:0;border-radius:var(--r-sm);background:none;color:var(--text);font-size:12.5px;text-align:left;cursor:pointer}
.acct-item:hover{background:var(--surface-2);color:var(--ink)}
.acct-item.is-active{background:var(--surface-2);color:var(--ink);font-weight:600}
.acct-item.is-off{color:var(--muted)}
.acct-item .acct-addr{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.acct-dot{width:6px;height:6px;border-radius:50%;background:var(--open);flex:none}
.acct-item.is-off .acct-dot{background:var(--line-strong)}

.list-pane{display:flex;flex-direction:column;background:var(--surface);border-right:1px solid var(--line);min-height:0;overflow:hidden}
.list-toolbar{display:flex;align-items:center;gap:6px;padding:10px 14px;border-bottom:1px solid var(--line);min-height:50px}
.list-toolbar h2{font-size:15px;font-weight:600;margin-right:auto;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.list-pager{display:inline-flex;align-items:center;gap:6px;color:var(--muted);font-size:12px;font-variant-numeric:tabular-nums}
.bulk-strip{display:flex;align-items:center;flex-wrap:wrap;gap:6px;padding:8px 14px;background:var(--surface-2);border-bottom:1px solid var(--line)}
.bulk-count{font-size:12.5px;color:var(--ink);font-weight:600;margin-right:4px}
.trash-banner{display:flex;align-items:center;justify-content:space-between;gap:10px;padding:8px 14px;background:var(--danger-bg);border-bottom:1px solid var(--line);color:#f2a8a0;font-size:12.5px}
.msg-list{flex:1;overflow-y:auto;margin:0;padding:0;list-style:none;scrollbar-width:thin;scrollbar-color:var(--line-strong) transparent}
.msg-row{display:flex;align-items:flex-start;gap:10px;padding:12px 14px;border-bottom:1px solid var(--line);cursor:pointer;position:relative;transition:background .1s}
.msg-row:hover{background:var(--surface-2)}
.msg-row.is-open{background:var(--surface-3)}
.msg-row.is-selected{background:#232b3b}
.msg-row.is-unread .msg-from,.msg-row.is-unread .msg-subj{color:var(--ink);font-weight:600}
.msg-row:not(.is-unread) .msg-from,.msg-row:not(.is-unread) .msg-subj{color:var(--text);font-weight:400}
.row-controls{display:flex;flex-direction:column;align-items:center;gap:6px;padding-top:2px;flex:none}
.row-controls input[type="checkbox"]{width:15px;height:15px;accent-color:var(--accent);cursor:pointer;margin:0}
.star-btn{border:0;background:none;color:var(--muted);cursor:pointer;padding:0;font-size:15px;line-height:1}
.star-btn:hover,.star-btn.is-on{color:var(--star)}
.row-main{flex:1;min-width:0;display:flex;flex-direction:column;gap:2px}
.row-top{display:flex;align-items:center;gap:6px;min-width:0}
.unread-dot{width:7px;height:7px;border-radius:50%;background:var(--accent);flex:none}
.msg-from{font-size:13.5px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:1}
.thread-badge{padding:0 6px;border-radius:999px;background:var(--surface-3);color:var(--muted);font-size:11px;font-variant-numeric:tabular-nums;flex:none}
.msg-date{font-size:11.5px;color:var(--muted);font-variant-numeric:tabular-nums;flex:none}
.msg-subj{font-size:13px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.msg-prev{font-size:12.5px;color:var(--muted);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.row-tags{display:flex;align-items:center;gap:5px;margin-top:3px}
.tag-pill{display:inline-flex;align-items:center;padding:1px 7px;border-radius:4px;font-size:11px;font-weight:600}
.tag-open{background:var(--open-bg);color:var(--open)}
.tag-waiting{background:var(--wait-bg);color:var(--wait)}
.tag-closed{background:var(--surface-3);color:var(--muted)}
.tag-file{background:var(--bg);border:1px solid var(--line-strong);color:var(--muted);font-weight:500}
.tag-draft{background:var(--danger-bg);color:#f3a39b}
.row-hover-actions{display:none;position:absolute;right:10px;top:10px;background:var(--surface-2);border:1px solid var(--line-strong);border-radius:var(--r-sm);padding:2px;gap:2px;box-shadow:0 4px 14px rgba(0,0,0,.4)}
.msg-row:hover .row-hover-actions{display:inline-flex}
.row-hover-actions button{border:0;background:none;color:var(--text);padding:4px 7px;border-radius:4px;font-size:12px;cursor:pointer}
.row-hover-actions button:hover{background:var(--surface-3);color:var(--ink)}

.reader-pane{display:flex;flex-direction:column;background:var(--bg);min-height:0;overflow:hidden}
.reader-empty{display:grid;place-items:center;height:100%;padding:32px;text-align:center;color:var(--muted)}
.reader-empty h3{font-size:16px;color:var(--ink);margin-bottom:6px}
.reader-empty p{margin:0;font-size:13.5px;max-width:38ch}
.reader-bar{display:flex;align-items:center;flex-wrap:wrap;gap:6px;padding:10px 20px;background:var(--surface);border-bottom:1px solid var(--line)}
.btn.reader-back{display:none}
.reader-scroll{flex:1;overflow-y:auto;padding:20px 24px 36px;display:flex;flex-direction:column;gap:14px;scrollbar-width:thin;scrollbar-color:var(--line-strong) transparent}
.thread-header{display:flex;align-items:flex-start;justify-content:space-between;gap:12px;padding-bottom:10px;border-bottom:1px solid var(--line);flex-shrink:0}
.thread-header h1{font-size:21px;line-height:1.25;font-weight:600;letter-spacing:-.015em}
.msg-card{background:var(--surface);border:1px solid var(--line);border-radius:var(--r-md);overflow:hidden;flex-shrink:0}
.msg-card-head{display:flex;align-items:center;gap:12px;padding:14px 18px;cursor:pointer}
.msg-card.is-collapsed .msg-card-head:hover{background:var(--surface-2)}
.msg-card-meta{flex:1;min-width:0}
.msg-card-sender{display:flex;align-items:center;gap:8px;font-size:14px;color:var(--ink);font-weight:600}
.msg-card-email{font-size:12.5px;color:var(--muted);font-weight:400}
.msg-card-sub{font-size:12.5px;color:var(--muted);overflow:hidden;text-overflow:ellipsis;white-space:nowrap;margin-top:2px}
.msg-card-when{font-size:12px;color:var(--muted);font-variant-numeric:tabular-nums;white-space:nowrap}
.msg-card-body{padding:0 18px 18px 64px;border-top:1px solid var(--line)}
.msg-card.is-collapsed .msg-card-body{display:none}
.sec-bar{display:flex;align-items:center;justify-content:space-between;gap:10px;margin:12px 0;padding:8px 12px;border-radius:var(--r-sm);background:var(--wait-bg);border:1px solid #53421a;color:var(--wait);font-size:12.5px}
.sec-bar button{border:1px solid currentColor;background:none;color:inherit;padding:3px 9px;border-radius:4px;font-size:12px;font-weight:600;cursor:pointer}
.mail-html{padding-top:14px;overflow-wrap:anywhere;font-size:14.5px;line-height:1.65;max-width:74ch;color:var(--text)}
.mail-html img{max-width:100%;height:auto}
.mail-html table{max-width:100%!important}
.mail-html pre{overflow:auto;padding:12px;background:var(--bg);border:1px solid var(--line);border-radius:var(--r-sm);font-family:var(--mono);font-size:12.5px}
.mail-html blockquote{margin:1em 0;padding-left:12px;border-left:2px solid var(--line-strong);color:var(--muted)}
.plain-body{margin:0;white-space:pre-wrap;font-family:inherit}
.blocked-img{display:inline-block;margin:4px 0;padding:4px 9px;border:1px dashed var(--line-strong);border-radius:4px;color:var(--muted);font-size:12px}
.blocked-link{color:var(--muted)!important;text-decoration:underline dotted!important;cursor:help}
.remote-frame{width:100%;min-height:420px;border:1px solid var(--line);border-radius:var(--r-sm);background:var(--surface);margin-top:12px}
.att-grid{display:flex;flex-wrap:wrap;gap:8px;margin-top:16px;padding-top:12px;border-top:1px solid var(--line)}
.att-card{display:inline-flex;align-items:center;gap:8px;padding:7px 11px;border:1px solid var(--line-strong);border-radius:var(--r-sm);background:var(--bg);color:var(--ink);text-decoration:none;font-size:12.5px}
.att-card:hover{border-color:var(--accent);background:var(--surface-2)}
.att-size{color:var(--muted);font-size:11.5px}

.quick-reply{background:var(--surface);border:1px solid var(--line);border-radius:var(--r-md);padding:14px 16px;display:flex;flex-direction:column;gap:10px;flex-shrink:0}
.qr-tabs{display:flex;align-items:center;gap:6px}
.qr-tabs button{padding:5px 10px;border:1px solid var(--line-strong);border-radius:var(--r-sm);background:none;color:var(--text);font-size:12.5px;font-weight:500;cursor:pointer}
.qr-tabs button.is-on{background:var(--surface-3);color:var(--ink);border-color:var(--accent)}
.qr-tabs .qr-pop{margin-left:auto;border-color:transparent;color:var(--muted)}
.qr-tabs .qr-pop:hover{color:var(--ink)}
.qr-to{font-size:12.5px;color:var(--muted)}
.quick-reply textarea{width:100%;min-height:96px;padding:10px 12px;border:1px solid var(--line);border-radius:var(--r-sm);background:var(--bg);color:var(--ink);resize:vertical;line-height:1.55}
.quick-reply textarea:focus{border-color:var(--line-strong);outline:none}
.qr-foot{display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap}

.btn{display:inline-flex;align-items:center;justify-content:center;gap:6px;min-height:32px;padding:0 12px;border:1px solid var(--line-strong);border-radius:var(--r-sm);background:transparent;color:var(--ink);font-size:13px;font-weight:500;text-decoration:none;cursor:pointer;white-space:nowrap}
.btn:hover{background:var(--surface-2);border-color:var(--muted)}
.btn-primary{background:var(--accent);border-color:var(--accent);color:var(--accent-ink);font-weight:600}
.btn-primary:hover{background:var(--accent-hover);border-color:var(--accent-hover)}
.btn-danger{border-color:var(--danger);color:var(--danger)}
.btn-danger:hover{background:var(--danger-bg)}
.btn-sm{min-height:28px;padding:0 9px;font-size:12px}
.select-sm{height:30px;padding:0 8px;border:1px solid var(--line-strong);border-radius:var(--r-sm);background:var(--bg);color:var(--ink);font-size:12.5px}

.compose-drawer{position:fixed;right:20px;bottom:0;width:min(580px,calc(100vw - 24px));max-height:calc(100vh - 70px);background:var(--surface);border:1px solid var(--line-strong);border-bottom:0;border-radius:var(--r-lg) var(--r-lg) 0 0;box-shadow:var(--shadow);display:flex;flex-direction:column;z-index:60}
.compose-drawer.is-min{height:44px;overflow:hidden}
.compose-drawer.is-max{right:50%;bottom:50%;transform:translate(50%,50%);width:min(820px,calc(100vw - 32px));height:min(760px,calc(100vh - 48px));border-bottom:1px solid var(--line-strong);border-radius:var(--r-lg)}
.cd-head{display:flex;align-items:center;gap:8px;padding:10px 14px;background:var(--surface-2);border-bottom:1px solid var(--line);border-radius:var(--r-lg) var(--r-lg) 0 0;cursor:pointer}
.cd-head h3{font-size:13.5px;font-weight:600;margin-right:auto}
.cd-status{font-size:11.5px;color:var(--muted)}
.cd-head button{border:0;background:none;color:var(--muted);width:26px;height:26px;border-radius:4px;cursor:pointer}
.cd-head button:hover{background:var(--surface-3);color:var(--ink)}
.cd-body{display:flex;flex-direction:column;flex:1;min-height:0;overflow-y:auto;scrollbar-width:thin;scrollbar-color:var(--line-strong) transparent}
.cd-row{display:flex;align-items:flex-start;gap:8px;padding:6px 14px;border-bottom:1px solid var(--line);position:relative}
.cd-row label{width:46px;padding-top:6px;color:var(--muted);font-size:12.5px;flex:none}
.chip-field{display:flex;flex-wrap:wrap;align-items:center;gap:5px;flex:1;min-width:0;min-height:30px}
.addr-chip{display:inline-flex;align-items:center;gap:5px;padding:2px 8px;border-radius:999px;background:var(--surface-3);border:1px solid var(--line-strong);color:var(--ink);font-size:12.5px}
.addr-chip button{border:0;background:none;color:var(--muted);cursor:pointer;padding:0;line-height:1}
.addr-chip button:hover{color:var(--ink)}
.chip-field input{flex:1;min-width:140px;height:28px;border:0;background:none;color:var(--ink);font-size:13.5px;outline:none}
.cd-row input.plain-in{flex:1;height:30px;border:0;background:none;color:var(--ink);font-size:13.5px;outline:none}
.ac-menu{position:absolute;left:60px;right:14px;top:100%;background:var(--surface-2);border:1px solid var(--line-strong);border-radius:var(--r-sm);box-shadow:var(--shadow);z-index:70;max-height:180px;overflow-y:auto}
.ac-opt{display:flex;justify-content:space-between;gap:10px;width:100%;padding:7px 10px;border:0;background:none;color:var(--text);font-size:13px;text-align:left;cursor:pointer}
.ac-opt:hover{background:var(--surface-3);color:var(--ink)}
.ac-opt span{color:var(--muted);font-size:12px}
.cd-editor{flex:1;min-height:220px;padding:12px 14px;border:0;background:transparent;color:var(--ink);font-size:14px;line-height:1.6;resize:none;outline:none}
.cd-dropzone{padding:0 14px 8px;display:flex;flex-wrap:wrap;gap:6px}
.cd-dropzone.is-over{background:var(--surface-2);outline:1px dashed var(--accent)}
.att-chip{display:inline-flex;align-items:center;gap:6px;padding:4px 9px;border:1px solid var(--line-strong);border-radius:var(--r-sm);background:var(--bg);font-size:12px;color:var(--ink)}
.att-chip button{border:0;background:none;color:var(--muted);cursor:pointer}
.cd-foot{display:flex;align-items:center;gap:8px;padding:10px 14px;border-top:1px solid var(--line);background:var(--rail)}

.modal-bg{position:fixed;inset:0;background:rgba(0,0,0,.65);display:grid;place-items:center;padding:16px;z-index:80}
.modal{width:min(520px,100%);max-height:85vh;overflow-y:auto;background:var(--surface);border:1px solid var(--line-strong);border-radius:var(--r-lg);box-shadow:var(--shadow);padding:20px 22px;display:flex;flex-direction:column;gap:14px}
.modal-head{display:flex;align-items:center;justify-content:space-between}
.modal-head h2{font-size:17px}
.field{display:block;margin:0 0 12px}
.field span{display:block;margin-bottom:5px;color:var(--ink);font-size:13px;font-weight:600}
.field input,.field select,.field textarea{width:100%;min-height:38px;padding:8px 11px;border:1px solid var(--line-strong);border-radius:var(--r-sm);background:var(--bg);color:var(--ink);font-size:14px}
.field textarea{min-height:110px;resize:vertical}
.field input:focus,.field textarea:focus{border-color:var(--accent);outline:none}
.kbd-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:8px 18px}
.kbd-item{display:flex;align-items:center;justify-content:space-between;font-size:13px;color:var(--text);padding:4px 0;border-bottom:1px solid var(--line)}
kbd{padding:2px 7px;border:1px solid var(--line-strong);border-radius:4px;background:var(--bg);color:var(--ink);font-family:var(--mono);font-size:12px}

.toast-wrap{position:fixed;left:20px;bottom:20px;z-index:90;display:flex;flex-direction:column;gap:8px}
.toast{display:flex;align-items:center;gap:12px;padding:10px 14px;background:var(--surface-3);border:1px solid var(--line-strong);border-radius:var(--r-md);color:var(--ink);font-size:13px;box-shadow:var(--shadow)}
.toast.is-err{border-color:var(--danger);background:var(--danger-bg);color:#f5b2ab}
.toast button{border:0;background:none;color:var(--accent);font-weight:600;cursor:pointer;padding:2px 6px}

.bar{background:var(--rail);border-bottom:1px solid var(--line)}
.bar-in{display:flex;align-items:center;gap:16px;width:min(100% - 32px,1120px);margin-inline:auto;min-height:54px}
.brand{display:inline-flex;align-items:center;gap:8px;text-decoration:none;color:var(--ink)}
.brand b{font-size:15px;font-weight:600}
.auth{width:min(100% - 32px,400px);margin:10vh auto 0}
.auth .panel,.failure .panel{padding:28px;border:1px solid var(--line);border-radius:var(--r-lg);background:var(--surface)}
.auth p.lede{color:var(--muted);margin:8px 0 20px;font-size:14px}
.error{margin:0 0 14px;padding:10px 12px;border:1px solid var(--danger);background:var(--danger-bg);color:#f3a39b;font-size:13px;border-radius:var(--r-sm)}
.hint{margin:16px 0 0;color:var(--muted);font-size:12.5px}
.account-picks{display:flex;flex-wrap:wrap;gap:6px;margin:0 0 16px}
.account-picks a{padding:5px 9px;border:1px solid var(--line-strong);border-radius:var(--r-sm);background:var(--bg);color:var(--ink);font-size:12.5px;text-decoration:none}
.account-picks a:hover{border-color:var(--accent)}
.failure{width:min(100% - 32px,480px);margin:10vh auto 0}

@media (max-width:1080px){
  .top-left{width:auto}
  .chip-row{display:none}
  .workspace{grid-template-columns:220px minmax(280px,360px) minmax(0,1fr)}
}
@media (max-width:860px){
  .topbar{padding:0 10px;gap:8px}
  .menu-btn{display:inline-flex}
  .brand-name{display:none}
  .hide-sm{display:none}
  .acct-pill{padding:0 4px}
  .acct-pill-addr{display:none}
  .workspace{grid-template-columns:minmax(0,1fr);position:relative}
  .rail{position:fixed;top:56px;bottom:0;left:0;width:264px;z-index:50;transform:translateX(-100%);transition:transform .18s ease;box-shadow:var(--shadow)}
  .rail.is-open{transform:translateX(0)}
  .workspace.has-thread .list-pane{display:none}
  .workspace:not(.has-thread) .reader-pane{display:none}
  .btn.reader-back{display:inline-flex}
  .msg-card-body{padding:0 14px 16px 14px}
  .compose-drawer{right:0;left:0;width:100%;max-height:calc(100vh - 56px);border-radius:var(--r-md) var(--r-md) 0 0}
}
@media (prefers-reduced-motion:reduce){*{scroll-behavior:auto!important;transition:none!important}}
"#;
