use crate::html::escape_html;

pub const CLIENT_JS: &str = r##"
(function () {
  "use strict";
  var appEl = document.getElementById("app");
  if (!appEl) {
    return;
  }

  var state = {
    brand: "Meskd Mail",
    csrf: document.body.getAttribute("data-csrf") || "",
    username: "",
    inboxId: "",
    accounts: [],
    mailboxes: [],
    identities: [],
    contacts: [],
    templates: [],
    defaultTemplate: null,
    view: { mailbox: "", tag: "", q: "", page: 0 },
    messages: [],
    total: 0,
    pageSize: 25,
    selectedIds: {},
    focusIndex: -1,
    activeThreadId: "",
    activeThread: null,
    collapsedMap: {},
    remoteFrameIds: {},
    linksEnabled: false,
    quickReplyMode: "reply",
    quickReplyBody: "",
    mobileNavOpen: false,
    modal: null,
    compose: null,
    draftTimer: null,
    searchTimer: null,
    toast: null,
    toastTimer: null,
    acField: null,
    acQuery: ""
  };

  function esc(s) {
    return String(s == null ? "" : s)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
  }

  function initials(name) {
    var clean = String(name || "?").replace(/<[^>]*>/g, "").trim();
    var parts = clean.split(/[\s@._-]+/).filter(Boolean);
    if (!parts.length) return "?";
    if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
    return (parts[0][0] + parts[1][0]).toUpperCase();
  }

  function fmtSize(n) {
    if (n >= 1048576) return (n / 1048576).toFixed(1) + " MB";
    if (n >= 1024) return (n / 1024).toFixed(1) + " KB";
    return n + " B";
  }

  function svgIcon(paths) {
    return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + paths + "</svg>";
  }

  function roleIcon(role) {
    switch (role) {
      case "inbox": return svgIcon('<polyline points="22 12 16 12 14 15 10 15 8 12 2 12"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>');
      case "drafts": return svgIcon('<path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z"/>');
      case "sent": return svgIcon('<line x1="22" y1="2" x2="11" y2="13"/><polygon points="22 2 15 22 11 13 2 9 22 2"/>');
      case "archive": return svgIcon('<rect x="2" y="4" width="20" height="5" rx="1"/><path d="M4 9v9a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9"/><path d="M10 13h4"/>');
      case "junk": return svgIcon('<polygon points="7.86 2 16.14 2 22 7.86 22 16.14 16.14 22 7.86 22 2 16.14 2 7.86 7.86 2"/><line x1="12" y1="8" x2="12" y2="12"/><line x1="12" y1="16" x2="12.01" y2="16"/>');
      case "trash": return svgIcon('<polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>');
      case "star": return svgIcon('<polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/>');
      case "search": return svgIcon('<circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>');
      case "refresh": return svgIcon('<polyline points="23 4 23 10 17 10"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/>');
      case "settings": return svgIcon('<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>');
      default: return svgIcon('<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>');
    }
  }

  function showToast(msg, opts) {
    opts = opts || {};
    clearTimeout(state.toastTimer);
    state.toast = { msg: msg, err: !!opts.err, undo: opts.undo || null };
    renderToast();
    state.toastTimer = setTimeout(function () {
      state.toast = null;
      renderToast();
    }, opts.undo ? 6500 : 3500);
  }

  function renderToast() {
    var wrap = document.getElementById("toast-wrap");
    if (!wrap) return;
    if (!state.toast) {
      wrap.innerHTML = "";
      return;
    }
    var undoBtn = state.toast.undo
      ? '<button type="button" data-act="undo-toast">Undo</button>'
      : "";
    wrap.innerHTML =
      '<div class="toast' + (state.toast.err ? " is-err" : "") + '">' +
      "<span>" + esc(state.toast.msg) + "</span>" +
      undoBtn +
      "</div>";
  }

  function apiFetch(url, opts) {
    opts = opts || {};
    var headers = Object.assign({ "Accept": "application/json" }, opts.headers || {});
    if (opts.method && opts.method !== "GET") {
      headers["X-CSRF-Token"] = state.csrf;
    }
    if (opts.json !== undefined) {
      headers["Content-Type"] = "application/json";
      opts.body = JSON.stringify(opts.json);
      delete opts.json;
    }
    opts.headers = headers;
    opts.credentials = "same-origin";
    return fetch(url, opts).then(function (res) {
      if (res.status === 401) {
        window.location.href = "/login";
        return Promise.reject(new Error("Sign in required"));
      }
      return res.json().catch(function () { return {}; }).then(function (data) {
        if (!res.ok) {
          throw new Error(data.error || "Request failed (" + res.status + ")");
        }
        return data;
      });
    });
  }

  function currentMailbox() {
    if (!state.view.mailbox) return null;
    for (var i = 0; i < state.mailboxes.length; i++) {
      if (state.mailboxes[i].id === state.view.mailbox) return state.mailboxes[i];
    }
    return null;
  }

  function mailboxByRole(role) {
    for (var i = 0; i < state.mailboxes.length; i++) {
      if (state.mailboxes[i].role === role) return state.mailboxes[i];
    }
    return null;
  }

  function currentSignature() {
    if (state.identities.length && state.identities[0].signature) {
      return state.identities[0].signature.trim();
    }
    return "";
  }

  function loadBootstrap(keepView) {
    return apiFetch("/api/bootstrap").then(function (data) {
      state.brand = data.brand || "Meskd Mail";
      state.csrf = data.csrf || state.csrf;
      state.username = data.username || "";
      state.inboxId = data.inboxId || "";
      state.accounts = data.accounts || [];
      state.mailboxes = data.mailboxes || [];
      state.identities = data.identities || [];
      state.contacts = data.contacts || [];
      state.templates = data.templates || [];
      state.defaultTemplate = data.defaultTemplate || null;
      document.title = state.brand + " | " + state.username;
      if (!keepView) {
        initFromUrl();
      } else if (!state.view.mailbox && !state.view.tag && !state.view.q) {
        state.view.mailbox = state.inboxId;
      }
      return loadMessages();
    }).catch(function (err) {
      showToast(err.message || "Could not load mailbox.", { err: true });
    });
  }

  function initFromUrl() {
    var path = window.location.pathname;
    var params = new URLSearchParams(window.location.search);
    state.view = { mailbox: state.inboxId, tag: "", q: params.get("q") || "", page: parseInt(params.get("page") || "0", 10) || 0 };
    if (path.indexOf("/mailbox/") === 0) {
      state.view.mailbox = decodeURIComponent(path.slice(9));
      state.view.tag = params.get("tag") || "";
    } else if (path === "/search") {
      state.view.mailbox = "";
      state.view.tag = params.get("tag") || "";
    } else if (path.indexOf("/message/") === 0) {
      var mid = decodeURIComponent(path.slice(9));
      if (mid) {
        loadThread(mid);
      }
    } else if (path === "/compose") {
      openCompose({});
    }
  }

  function loadMessages() {
    var qs = new URLSearchParams();
    if (state.view.mailbox) qs.set("mailbox", state.view.mailbox);
    if (state.view.tag) qs.set("tag", state.view.tag);
    if (state.view.q) qs.set("q", state.view.q);
    if (state.view.page > 0) qs.set("page", String(state.view.page));
    return apiFetch("/api/messages?" + qs.toString()).then(function (data) {
      state.messages = data.messages || [];
      state.total = data.total || 0;
      state.pageSize = data.pageSize || 25;
      if (data.mailboxes) state.mailboxes = data.mailboxes;
      state.selectedIds = {};
      syncAccountUnread();
      render();
    }).catch(function (err) {
      showToast(err.message || "Could not fetch messages.", { err: true });
    });
  }

  function syncAccountUnread() {
    var inbox = mailboxByRole("inbox");
    if (!inbox) return;
    for (var i = 0; i < state.accounts.length; i++) {
      if (state.accounts[i].active) {
        state.accounts[i].unread = inbox.unread;
      }
    }
  }

  function loadThread(threadOrMsgId, opts) {
    opts = opts || {};
    var url = "/api/thread/" + encodeURIComponent(threadOrMsgId) + (opts.links ? "?links=true" : "");
    return apiFetch(url).then(function (data) {
      state.activeThread = data;
      state.activeThreadId = data.threadId || threadOrMsgId;
      state.linksEnabled = !!opts.links;
      state.remoteFrameIds = {};
      state.collapsedMap = {};
      var msgs = data.messages || [];
      for (var i = 0; i < msgs.length - 1; i++) {
        state.collapsedMap[msgs[i].id] = true;
      }
      state.quickReplyMode = "reply";
      state.quickReplyBody = "";
      if (data.mailboxes) state.mailboxes = data.mailboxes;
      for (var j = 0; j < state.messages.length; j++) {
        if (state.messages[j].thread_id === state.activeThreadId || state.messages[j].id === threadOrMsgId) {
          state.messages[j].unread = false;
        }
      }
      syncAccountUnread();
      render();
    }).catch(function (err) {
      showToast(err.message || "Could not open message.", { err: true });
    });
  }

  function runAction(ids, action, extra) {
    extra = extra || {};
    if (!ids.length) return Promise.resolve();
    var prevMailbox = state.view.mailbox;
    return apiFetch("/api/action", {
      method: "POST",
      json: { ids: ids, action: action, mailbox: extra.mailbox || null }
    }).then(function (data) {
      if (data.mailboxes) state.mailboxes = data.mailboxes;
      syncAccountUnread();
      var undoFn = null;
      if (action === "delete" || action === "archive" || action === "junk") {
        if (prevMailbox) {
          undoFn = function () {
            runAction(ids, "move", { mailbox: prevMailbox, silent: true });
          };
        }
        if (state.activeThread && state.activeThread.messages.some(function (m) { return ids.indexOf(m.id) !== -1; })) {
          state.activeThread = null;
          state.activeThreadId = "";
        }
      } else if (action === "destroy") {
        if (state.activeThread && state.activeThread.messages.some(function (m) { return ids.indexOf(m.id) !== -1; })) {
          state.activeThread = null;
          state.activeThreadId = "";
        }
      }
      if (!extra.silent) {
        var labelMap = {
          archive: "Archived",
          delete: "Moved to Trash",
          destroy: "Deleted forever",
          junk: "Marked as junk",
          "not-junk": "Moved to Inbox",
          restore: "Restored to Inbox",
          "mark-read": "Marked as read",
          "mark-unread": "Marked as unread",
          star: "Starred",
          unstar: "Removed star",
          move: "Moved message",
          "ticket-open": "Tagged Open",
          "ticket-waiting": "Tagged Waiting",
          "ticket-closed": "Tagged Closed",
          "ticket-clear": "Cleared ticket tag"
        };
        showToast(labelMap[action] || "Updated", { undo: undoFn });
      }
      return loadMessages().then(function () {
        if (state.activeThreadId && action !== "archive" && action !== "delete" && action !== "destroy" && action !== "junk") {
          return loadThread(state.activeThreadId, { links: state.linksEnabled });
        }
      });
    }).catch(function (err) {
      showToast(err.message || "Action failed.", { err: true });
    });
  }

  function parseAddressTokens(raw) {
    return String(raw || "")
      .split(/[,;\s]+/)
      .map(function (s) { return s.trim(); })
      .filter(function (s) { return s.indexOf("@") > 0; });
  }

  function openCompose(opts) {
    opts = opts || {};
    var sig = currentSignature();
    var body = opts.body != null ? opts.body : (sig ? "\n\n-- \n" + sig : "");
    state.compose = {
      title: opts.title || "New message",
      draftId: opts.draftId || "",
      to: parseAddressTokens(opts.to || ""),
      cc: parseAddressTokens(opts.cc || ""),
      bcc: parseAddressTokens(opts.bcc || ""),
      toInput: "",
      ccInput: "",
      bccInput: "",
      showCc: !!(opts.cc && opts.cc.length),
      showBcc: !!(opts.bcc && opts.bcc.length),
      subject: opts.subject || "",
      body: body,
      inReplyTo: opts.inReplyTo || [],
      references: opts.references || [],
      attachments: opts.attachments || [],
      minimized: false,
      maximized: false,
      status: "",
      sending: false
    };
    renderCompose();
    setTimeout(function () {
      var target = state.compose.to.length ? "#cd-body" : "#cd-to-input";
      var el = document.querySelector(target);
      if (el) el.focus();
    }, 30);
  }

  function buildReplyData(msg, mode) {
    var me = (state.identities[0] && state.identities[0].email || state.username || "").toLowerCase();
    var fromList = (msg.reply_to && msg.reply_to.length ? msg.reply_to : msg.from) || [];
    var to = [];
    var cc = [];
    if (mode === "reply") {
      fromList.forEach(function (a) {
        if (a.email && to.indexOf(a.email) === -1) to.push(a.email);
      });
    } else if (mode === "reply-all") {
      fromList.concat(msg.to || []).forEach(function (a) {
        if (a.email && a.email.toLowerCase() !== me && to.indexOf(a.email) === -1) to.push(a.email);
      });
      (msg.cc || []).forEach(function (a) {
        if (a.email && a.email.toLowerCase() !== me && to.indexOf(a.email) === -1 && cc.indexOf(a.email) === -1) cc.push(a.email);
      });
    }
    var subj = msg.subject || "";
    var prefix = mode === "forward" ? "Fwd:" : "Re:";
    if (subj.toLowerCase().indexOf(prefix.toLowerCase()) !== 0) {
      subj = prefix + " " + subj;
    }
    var refs = (msg.references || []).slice();
    var mid = (msg.message_id || [])[0];
    if (mid && refs.indexOf(mid) === -1) refs.push(mid);
    var senderLabel = (msg.from && msg.from[0]) ? ((msg.from[0].name ? msg.from[0].name + " <" + msg.from[0].email + ">" : msg.from[0].email)) : "sender";
    var quoted = String(msg.plain_text || "").split("\n").map(function (l) { return "> " + l; }).join("\n");
    var sig = currentSignature();
    var sigBlock = sig ? "\n\n-- \n" + sig : "";
    var body = mode === "forward"
      ? sigBlock + "\n\n---------- Forwarded message ----------\nFrom: " + senderLabel + "\nDate: " + msg.date_long + "\nSubject: " + msg.subject + "\n\n" + (msg.plain_text || "")
      : sigBlock + "\n\nOn " + msg.date_long + ", " + senderLabel + " wrote:\n" + quoted;
    return {
      title: mode === "forward" ? "Forward" : (mode === "reply-all" ? "Reply all" : "Reply"),
      to: to.join(", "),
      cc: cc.join(", "),
      subject: subj,
      body: body,
      inReplyTo: mid ? [mid] : [],
      references: refs
    };
  }

  function scheduleDraftSave() {
    clearTimeout(state.draftTimer);
    if (!state.compose) return;
    state.draftTimer = setTimeout(function () {
      saveDraftNow(true);
    }, 3500);
  }

  function commitChipInput(field) {
    if (!state.compose) return;
    var key = field + "Input";
    var raw = String(state.compose[key] || "").trim();
    if (!raw) return;
    var tokens = parseAddressTokens(raw);
    if (tokens.length) {
      tokens.forEach(function (addr) {
        if (state.compose[field].indexOf(addr) === -1) {
          state.compose[field].push(addr);
        }
      });
      state.compose[key] = "";
      state.acField = null;
      state.acQuery = "";
    }
  }

  function composePayload() {
    commitChipInput("to");
    commitChipInput("cc");
    commitChipInput("bcc");
    var c = state.compose;
    return {
      draftId: c.draftId || "",
      to: c.to.join(", "),
      cc: c.cc.join(", "),
      bcc: c.bcc.join(", "),
      subject: c.subject || "",
      body: c.body || "",
      inReplyTo: c.inReplyTo || [],
      references: c.references || [],
      attachments: c.attachments.map(function (a) {
        return { blobId: a.blobId, name: a.name, type: a.type };
      })
    };
  }

  function saveDraftNow(silent) {
    if (!state.compose || state.compose.sending) return Promise.resolve();
    var p = composePayload();
    if (!p.to && !p.subject && !p.body.trim() && !p.attachments.length) return Promise.resolve();
    state.compose.status = "Saving...";
    updateComposeStatus();
    return apiFetch("/api/draft", { method: "POST", json: p }).then(function (data) {
      if (!state.compose) return;
      state.compose.draftId = data.draftId || state.compose.draftId;
      var now = new Date();
      var hh = String(now.getHours()).padStart(2, "0");
      var mm = String(now.getMinutes()).padStart(2, "0");
      state.compose.status = "Draft saved " + hh + ":" + mm;
      if (data.mailboxes) {
        state.mailboxes = data.mailboxes;
        renderRailOnly();
      }
      updateComposeStatus();
      if (!silent) showToast("Draft saved");
    }).catch(function (err) {
      if (state.compose) {
        state.compose.status = "Save failed";
        updateComposeStatus();
      }
      if (!silent) showToast(err.message || "Could not save draft.", { err: true });
    });
  }

  function sendComposeNow() {
    if (!state.compose || state.compose.sending) return;
    clearTimeout(state.draftTimer);
    var p = composePayload();
    if (!p.to && !p.cc && !p.bcc) {
      showToast("Add at least one recipient.", { err: true });
      renderCompose();
      return;
    }
    state.compose.sending = true;
    state.compose.status = "Sending...";
    renderCompose();
    apiFetch("/api/send", { method: "POST", json: p }).then(function (data) {
      state.compose = null;
      if (data.mailboxes) state.mailboxes = data.mailboxes;
      renderCompose();
      showToast("Message sent");
      loadMessages();
      if (state.activeThreadId) loadThread(state.activeThreadId, { links: state.linksEnabled });
    }).catch(function (err) {
      if (state.compose) {
        state.compose.sending = false;
        state.compose.status = "";
        renderCompose();
      }
      showToast(err.message || "Message could not be sent.", { err: true });
    });
  }

  function uploadFiles(fileList) {
    if (!state.compose || !fileList || !fileList.length) return;
    var fd = new FormData();
    for (var i = 0; i < fileList.length; i++) {
      fd.append("files", fileList[i], fileList[i].name);
    }
    state.compose.status = "Uploading...";
    updateComposeStatus();
    apiFetch("/api/upload", { method: "POST", body: fd }).then(function (data) {
      if (!state.compose) return;
      var added = data.attachments || [];
      added.forEach(function (a) { state.compose.attachments.push(a); });
      state.compose.status = "";
      renderCompose();
      scheduleDraftSave();
    }).catch(function (err) {
      if (state.compose) {
        state.compose.status = "";
        updateComposeStatus();
      }
      showToast(err.message || "Attachment upload failed.", { err: true });
    });
  }

  function sendQuickReply() {
    if (!state.activeThread || !state.activeThread.messages.length) return;
    var last = state.activeThread.messages[state.activeThread.messages.length - 1];
    var text = (state.quickReplyBody || "").trim();
    if (!text) {
      showToast("Write a reply first.", { err: true });
      return;
    }
    var base = buildReplyData(last, state.quickReplyMode);
    if (!base.to && state.quickReplyMode !== "forward") {
      showToast("No recipient address found.", { err: true });
      return;
    }
    if (state.quickReplyMode === "forward") {
      openCompose(Object.assign(base, { body: text + "\n" + base.body }));
      return;
    }
    var sig = currentSignature();
    var fullBody = text + (sig ? "\n\n-- \n" + sig : "");
    apiFetch("/api/send", {
      method: "POST",
      json: {
        draftId: "",
        to: base.to,
        cc: base.cc,
        bcc: "",
        subject: base.subject,
        body: fullBody,
        inReplyTo: base.inReplyTo,
        references: base.references,
        attachments: []
      }
    }).then(function () {
      state.quickReplyBody = "";
      showToast("Reply sent");
      loadThread(state.activeThreadId, { links: state.linksEnabled });
      loadMessages();
    }).catch(function (err) {
      showToast(err.message || "Reply failed.", { err: true });
    });
  }

  function renderTopbar() {
    var chips = [
      { key: "unread", label: "Unread" },
      { key: "starred", label: "Starred" },
      { key: "attachments", label: "Has file" },
      { key: "open", label: "Open" },
      { key: "waiting", label: "Waiting" }
    ];
    var chipHtml = chips.map(function (c) {
      var on = state.view.tag === c.key ? " is-on" : "";
      return '<button type="button" class="fchip' + on + '" data-act="toggle-chip" data-tag="' + c.key + '">' + c.label + "</button>";
    }).join("");

    return (
      '<header class="topbar">' +
      '<div class="top-left">' +
      '<button type="button" class="menu-btn" data-act="toggle-nav" aria-label="Menu">&#9776;</button>' +
      '<a href="/inbox" class="brand-link" data-act="go-inbox"><span class="brand-mark">M</span><span class="brand-name">' + esc(state.brand) + "</span></a>" +
      "</div>" +
      '<div class="search-box">' +
      '<span class="search-icon" aria-hidden="true">' + roleIcon("search") + "</span>" +
      '<input id="search-input" type="search" value="' + esc(state.view.q) + '" placeholder="Search mail (from:, to:, subject:, has:attachment)" aria-label="Search mail">' +
      (state.view.q ? '<button type="button" class="icon-btn" data-act="clear-search" aria-label="Clear search">&times;</button>' : "") +
      "</div>" +
      '<div class="chip-row">' + chipHtml + "</div>" +
      '<div class="top-right">' +
      '<button type="button" class="icon-btn" data-act="refresh" title="Refresh">' + roleIcon("refresh") + "</button>" +
      '<button type="button" class="icon-btn hide-sm" data-act="open-shortcuts" title="Keyboard shortcuts (?)">?</button>' +
      '<button type="button" class="icon-btn" data-act="open-settings" title="Settings">' + roleIcon("settings") + "</button>" +
      '<button type="button" class="acct-pill" data-act="open-settings">' +
      '<span class="avatar">' + esc(initials(state.username)) + "</span>" +
      '<span class="acct-pill-addr">' + esc(state.username) + "</span>" +
      "</button>" +
      "</div>" +
      "</header>"
    );
  }

  function renderRailHtml() {
    var systemBoxes = state.mailboxes.filter(function (b) { return !!b.role; });
    var customBoxes = state.mailboxes.filter(function (b) { return !b.role; });

    var sysHtml = systemBoxes.map(function (b) {
      var active = state.view.mailbox === b.id && !state.view.tag ? " is-active" : "";
      var badge = b.unread > 0 ? '<span class="nav-badge">' + b.unread + "</span>" : "";
      return (
        '<button type="button" class="nav-item' + active + '" data-act="select-mailbox" data-id="' + esc(b.id) + '">' +
        '<span class="nav-ic" aria-hidden="true">' + roleIcon(b.role) + "</span>" +
        '<span class="nav-label">' + esc(b.name) + "</span>" +
        badge +
        "</button>"
      );
    }).join("");

    var starActive = !state.view.mailbox && state.view.tag === "starred" ? " is-active" : "";
    sysHtml +=
      '<button type="button" class="nav-item' + starActive + '" data-act="select-tag" data-tag="starred">' +
      '<span class="nav-ic" aria-hidden="true">' + roleIcon("star") + '</span><span class="nav-label">Starred</span></button>';

    var views = [
      { key: "unread", label: "Unread", cls: "" },
      { key: "attachments", label: "Attachments", cls: "" },
      { key: "open", label: "Open tickets", cls: "dot-open" },
      { key: "waiting", label: "Waiting", cls: "dot-wait" },
      { key: "closed", label: "Closed", cls: "dot-closed" }
    ];
    var viewHtml = views.map(function (v) {
      var active = !state.view.mailbox && state.view.tag === v.key ? " is-active" : "";
      var dot = v.cls ? '<span class="dot-status ' + v.cls + '"></span>' : '<span aria-hidden="true">&#8226;</span>';
      return (
        '<button type="button" class="nav-item' + active + '" data-act="select-tag" data-tag="' + v.key + '">' +
        dot + '<span class="nav-label">' + v.label + "</span></button>"
      );
    }).join("");

    var customHtml = customBoxes.map(function (b) {
      var active = state.view.mailbox === b.id && !state.view.tag ? " is-active" : "";
      var badge = b.unread > 0 ? '<span class="nav-badge">' + b.unread + "</span>" : "";
      return (
        '<div class="nav-item' + active + '" data-act="select-mailbox" data-id="' + esc(b.id) + '" role="button" tabindex="0">' +
        '<span class="nav-label">' + esc(b.name) + "</span>" +
        badge +
        '<span class="folder-ops">' +
        '<button type="button" data-act="rename-folder-modal" data-id="' + esc(b.id) + '" data-name="' + esc(b.name) + '" title="Rename">&#9998;</button>' +
        '<button type="button" data-act="delete-folder" data-id="' + esc(b.id) + '" data-name="' + esc(b.name) + '" title="Delete">&times;</button>' +
        "</span>" +
        "</div>"
      );
    }).join("");

    var acctHtml = state.accounts.map(function (a) {
      var cls = a.active ? " is-active" : (a.signed_in ? "" : " is-off");
      var badge = a.signed_in && a.unread > 0 ? '<span class="nav-badge">' + a.unread + "</span>" : (!a.signed_in ? '<span class="msg-date">Sign in</span>' : "");
      return (
        '<button type="button" class="acct-item' + cls + '" data-act="switch-account" data-account="' + esc(a.address) + '">' +
        '<span class="acct-dot"></span>' +
        '<span class="acct-addr">' + esc(a.address) + "</span>" +
        badge +
        "</button>"
      );
    }).join("");

    return (
      '<button type="button" class="compose-btn" data-act="open-compose">Compose</button>' +
      '<div class="rail-group">' + sysHtml + "</div>" +
      '<div class="rail-group"><div class="rail-title"><span>Views</span></div>' + viewHtml + "</div>" +
      '<div class="rail-group"><div class="rail-title"><span>Folders</span><button type="button" class="rail-add" data-act="new-folder-modal" title="New folder">+</button></div>' +
      (customHtml || '<span class="rail-empty">No custom folders</span>') +
      "</div>" +
      '<div class="rail-group"><div class="rail-title"><span>Accounts</span><a class="rail-add" href="/login?add=1" title="Add account">+</a></div>' +
      acctHtml +
      "</div>"
    );
  }

  function renderRailOnly() {
    var rail = document.getElementById("rail");
    if (rail) rail.innerHTML = renderRailHtml();
  }

  function renderListPane() {
    var box = currentMailbox();
    var heading = box ? box.name : (
      state.view.tag === "starred" ? "Starred" :
      state.view.tag === "unread" ? "Unread" :
      state.view.tag === "attachments" ? "Attachments" :
      state.view.tag === "open" ? "Open tickets" :
      state.view.tag === "waiting" ? "Waiting tickets" :
      state.view.tag === "closed" ? "Closed tickets" :
      "Search results"
    );
    var isSentOrDraft = box && (box.role === "sent" || box.role === "drafts");
    var isTrash = box && box.role === "trash";
    var selectedList = Object.keys(state.selectedIds).filter(function (k) { return state.selectedIds[k]; });
    var allChecked = state.messages.length > 0 && selectedList.length === state.messages.length;

    var start = state.total === 0 ? 0 : state.view.page * state.pageSize + 1;
    var end = Math.min((state.view.page + 1) * state.pageSize, state.total);
    var pager =
      '<div class="list-pager">' +
      "<span>" + (state.total ? start + "-" + end + " of " + state.total : "0") + "</span>" +
      '<button type="button" class="icon-btn" data-act="page-prev"' + (state.view.page <= 0 ? " disabled" : "") + ">&#8249;</button>" +
      '<button type="button" class="icon-btn" data-act="page-next"' + (end >= state.total ? " disabled" : "") + ">&#8250;</button>" +
      "</div>";

    var bulkHtml = "";
    if (selectedList.length > 0) {
      var moveOpts = state.mailboxes
        .filter(function (b) { return b.id !== state.view.mailbox; })
        .map(function (b) { return '<option value="' + esc(b.id) + '">' + esc(b.name) + "</option>"; })
        .join("");
      bulkHtml =
        '<div class="bulk-strip">' +
        '<span class="bulk-count">' + selectedList.length + " selected</span>" +
        '<button type="button" class="btn btn-sm" data-act="bulk" data-op="mark-read">Read</button>' +
        '<button type="button" class="btn btn-sm" data-act="bulk" data-op="mark-unread">Unread</button>' +
        '<button type="button" class="btn btn-sm" data-act="bulk" data-op="archive">Archive</button>' +
        '<button type="button" class="btn btn-sm btn-danger" data-act="bulk" data-op="' + (isTrash ? "destroy" : "delete") + '">' + (isTrash ? "Delete forever" : "Trash") + "</button>" +
        '<select id="bulk-move-sel" class="select-sm" aria-label="Move to folder">' + moveOpts + "</select>" +
        '<button type="button" class="btn btn-sm" data-act="bulk-move">Move</button>' +
        "</div>";
    }

    var trashBanner = isTrash && state.total > 0
      ? '<div class="trash-banner"><span>Messages in Trash can be cleared permanently.</span><button type="button" class="btn btn-sm btn-danger" data-act="empty-trash">Empty trash</button></div>'
      : "";

    var rowsHtml = "";
    if (!state.messages.length) {
      rowsHtml = '<li class="reader-empty"><div><h3>No messages</h3><p>' +
        (state.view.q ? "Try clearing the search query or filter chips." : "Nothing in this view right now.") +
        "</p></div></li>";
    } else {
      rowsHtml = state.messages.map(function (m, idx) {
        var isOpen = state.activeThreadId && (m.thread_id === state.activeThreadId || m.id === state.activeThreadId);
        var isSel = !!state.selectedIds[m.id];
        var cls = "msg-row" +
          (m.unread ? " is-unread" : "") +
          (isOpen ? " is-open" : "") +
          (isSel ? " is-selected" : "");
        var party = isSentOrDraft ? ("To: " + m.to) : m.from;
        var tags = "";
        if (m.ticket === "open") tags += '<span class="tag-pill tag-open">Open</span>';
        else if (m.ticket === "waiting") tags += '<span class="tag-pill tag-waiting">Waiting</span>';
        else if (m.ticket === "closed") tags += '<span class="tag-pill tag-closed">Closed</span>';
        if (m.draft) tags += '<span class="tag-pill tag-draft">Draft</span>';
        if (m.has_attachment) tags += '<span class="tag-pill tag-file">Attachment</span>';

        return (
          '<li class="' + cls + '" data-act="open-row" data-id="' + esc(m.id) + '" data-thread="' + esc(m.thread_id) + '" data-draft="' + (m.draft ? "1" : "0") + '" data-idx="' + idx + '">' +
          '<div class="row-controls">' +
          '<input type="checkbox" data-act="toggle-select" data-id="' + esc(m.id) + '"' + (isSel ? " checked" : "") + ' aria-label="Select message">' +
          '<button type="button" class="star-btn' + (m.starred ? " is-on" : "") + '" data-act="row-op" data-id="' + esc(m.id) + '" data-op="' + (m.starred ? "unstar" : "star") + '" title="Star">&#9733;</button>' +
          "</div>" +
          '<div class="row-main">' +
          '<div class="row-top">' +
          (m.unread ? '<span class="unread-dot"></span>' : "") +
          '<span class="msg-from">' + esc(party) + "</span>" +
          (m.thread_count > 1 ? '<span class="thread-badge">' + m.thread_count + "</span>" : "") +
          '<span class="msg-date">' + esc(m.date_short) + "</span>" +
          "</div>" +
          '<div class="msg-subj">' + esc(m.subject) + "</div>" +
          '<div class="msg-prev">' + esc(m.preview) + "</div>" +
          (tags ? '<div class="row-tags">' + tags + "</div>" : "") +
          "</div>" +
          '<div class="row-hover-actions">' +
          '<button type="button" data-act="row-op" data-id="' + esc(m.id) + '" data-op="archive" title="Archive (e)">Arc</button>' +
          '<button type="button" data-act="row-op" data-id="' + esc(m.id) + '" data-op="' + (isTrash ? "destroy" : "delete") + '" title="Delete (#)">Del</button>' +
          '<button type="button" data-act="row-op" data-id="' + esc(m.id) + '" data-op="' + (m.unread ? "mark-read" : "mark-unread") + '" title="Read/Unread">' + (m.unread ? "Read" : "Unread") + "</button>" +
          "</div>" +
          "</li>"
        );
      }).join("");
    }

    return (
      '<section class="list-pane" aria-label="Messages">' +
      '<div class="list-toolbar">' +
      '<input type="checkbox" data-act="toggle-select-all"' + (allChecked ? " checked" : "") + ' aria-label="Select all">' +
      "<h2>" + esc(heading) + "</h2>" +
      pager +
      "</div>" +
      bulkHtml +
      trashBanner +
      '<ul class="msg-list">' + rowsHtml + "</ul>" +
      "</section>"
    );
  }

  function renderReaderPane() {
    if (!state.activeThread || !state.activeThread.messages || !state.activeThread.messages.length) {
      return (
        '<section class="reader-pane">' +
        '<div class="reader-empty"><div>' +
        "<h3>Select a conversation</h3>" +
        "<p>Press c to compose, / to search, j and k to move through messages, or ? for all shortcuts.</p>" +
        "</div></div></section>"
      );
    }

    var msgs = state.activeThread.messages;
    var last = msgs[msgs.length - 1];
    var allIds = msgs.map(function (m) { return m.id; });
    var box = currentMailbox();
    var isTrash = box && box.role === "trash";
    var isJunk = box && box.role === "junk";

    var moveOpts = state.mailboxes
      .map(function (b) { return '<option value="' + esc(b.id) + '">' + esc(b.name) + "</option>"; })
      .join("");

    var ticketVal = last.ticket || "";
    var ticketSelect =
      '<select class="select-sm" data-act="thread-ticket" aria-label="Ticket status">' +
      '<option value="ticket-clear"' + (!ticketVal ? " selected" : "") + ">No ticket tag</option>" +
      '<option value="ticket-open"' + (ticketVal === "open" ? " selected" : "") + ">Ticket: Open</option>" +
      '<option value="ticket-waiting"' + (ticketVal === "waiting" ? " selected" : "") + ">Ticket: Waiting</option>" +
      '<option value="ticket-closed"' + (ticketVal === "closed" ? " selected" : "") + ">Ticket: Closed</option>" +
      "</select>";

    var bar =
      '<div class="reader-bar">' +
      '<button type="button" class="btn btn-sm reader-back" data-act="close-thread">Back</button>' +
      '<button type="button" class="btn btn-sm" data-act="thread-op" data-op="archive">Archive</button>' +
      '<button type="button" class="btn btn-sm" data-act="thread-op" data-op="' + (isJunk || isTrash ? "not-junk" : "junk") + '">' + (isJunk ? "Not junk" : (isTrash ? "Restore" : "Junk")) + "</button>" +
      '<button type="button" class="btn btn-sm btn-danger" data-act="thread-op" data-op="' + (isTrash ? "destroy" : "delete") + '">' + (isTrash ? "Delete forever" : "Delete") + "</button>" +
      '<button type="button" class="btn btn-sm" data-act="thread-op" data-op="mark-unread">Unread</button>' +
      '<button type="button" class="btn btn-sm" data-act="thread-op" data-op="' + (last.starred ? "unstar" : "star") + '">' + (last.starred ? "Unstar" : "Star") + "</button>" +
      ticketSelect +
      '<select id="thread-move-sel" class="select-sm" aria-label="Move thread">' + moveOpts + "</select>" +
      '<button type="button" class="btn btn-sm" data-act="thread-move">Move</button>' +
      (msgs.length > 1 ? '<button type="button" class="btn btn-sm" data-act="toggle-expand-all">Expand all</button>' : "") +
      "</div>";

    var cardsHtml = msgs.map(function (m) {
      var collapsed = !!state.collapsedMap[m.id];
      var from0 = (m.from && m.from[0]) || { name: "Unknown", email: "" };
      var fromName = from0.name || from0.email || "Unknown";
      var toText = (m.to || []).map(function (a) { return a.name || a.email; }).join(", ");
      var ccText = (m.cc || []).map(function (a) { return a.name || a.email; }).join(", ");
      var secBanners = "";
      if (m.has_remote_images && !state.remoteFrameIds[m.id]) {
        secBanners += '<div class="sec-bar"><span>Remote images are blocked to prevent tracking.</span><button type="button" data-act="show-remote-images" data-id="' + esc(m.id) + '">Load images</button></div>';
      }
      if (m.has_blocked_links && !state.linksEnabled) {
        secBanners += '<div class="sec-bar"><span>External links are disabled until enabled for this view.</span><button type="button" data-act="enable-links">Enable links</button></div>';
      }

      var bodyBlock = state.remoteFrameIds[m.id]
        ? '<iframe class="remote-frame" sandbox="" src="/frame/message/' + esc(m.id) + '" title="Message content with remote images"></iframe>'
        : '<div class="mail-html">' + m.body_html + "</div>";

      var attHtml = "";
      if (m.attachments && m.attachments.length) {
        attHtml = '<div class="att-grid">' + m.attachments.map(function (a) {
          return '<a class="att-card" href="' + esc(a.url) + '" target="_blank" rel="noopener"><span>' + esc(a.name) + '</span><span class="att-size">' + fmtSize(a.size) + "</span></a>";
        }).join("") + "</div>";
      }

      return (
        '<article class="msg-card' + (collapsed ? " is-collapsed" : "") + '">' +
        '<div class="msg-card-head" data-act="toggle-card" data-id="' + esc(m.id) + '">' +
        '<span class="avatar lg">' + esc(initials(fromName)) + "</span>" +
        '<div class="msg-card-meta">' +
        '<div class="msg-card-sender"><span>' + esc(fromName) + '</span><span class="msg-card-email">' + esc(from0.email) + "</span></div>" +
        '<div class="msg-card-sub">' + (collapsed ? esc(m.preview) : ("To: " + esc(toText) + (ccText ? " | Cc: " + esc(ccText) : ""))) + "</div>" +
        "</div>" +
        '<span class="msg-card-when">' + esc(collapsed ? m.date_short : m.date_long) + "</span>" +
        "</div>" +
        '<div class="msg-card-body">' +
        secBanners +
        bodyBlock +
        attHtml +
        "</div>" +
        "</article>"
      );
    }).join("");

    var qrBase = buildReplyData(last, state.quickReplyMode);
    var tplOpts = '<option value="">Insert template...</option>' + state.templates.map(function (t) {
      return '<option value="' + esc(t.id) + '">' + esc(t.label) + "</option>";
    }).join("");

    var quickReply =
      '<div class="quick-reply">' +
      '<div class="qr-tabs">' +
      '<button type="button" class="' + (state.quickReplyMode === "reply" ? "is-on" : "") + '" data-act="qr-mode" data-mode="reply">Reply</button>' +
      '<button type="button" class="' + (state.quickReplyMode === "reply-all" ? "is-on" : "") + '" data-act="qr-mode" data-mode="reply-all">Reply all</button>' +
      '<button type="button" class="' + (state.quickReplyMode === "forward" ? "is-on" : "") + '" data-act="qr-mode" data-mode="forward">Forward</button>' +
      '<button type="button" class="qr-pop" data-act="qr-popout">Pop out compose</button>' +
      "</div>" +
      (state.quickReplyMode !== "forward"
        ? '<div class="qr-to">To: ' + esc(qrBase.to || "(no recipient)") + (qrBase.cc ? " | Cc: " + esc(qrBase.cc) : "") + "</div>"
        : '<div class="qr-to">Forward opens full compose so you can pick recipients.</div>') +
      '<textarea id="qr-textarea" placeholder="Write a quick reply... (Ctrl+Enter to send)">' + esc(state.quickReplyBody) + "</textarea>" +
      '<div class="qr-foot">' +
      '<select class="select-sm" data-act="qr-template" aria-label="Insert template">' + tplOpts + "</select>" +
      '<button type="button" class="btn btn-primary" data-act="qr-send">' + (state.quickReplyMode === "forward" ? "Continue forward" : "Send reply") + "</button>" +
      "</div>" +
      "</div>";

    return (
      '<section class="reader-pane">' +
      bar +
      '<div class="reader-scroll">' +
      '<div class="thread-header"><h1>' + esc(state.activeThread.subject) + '</h1><span class="msg-date">' + allIds.length + (allIds.length === 1 ? " message" : " messages") + "</span></div>" +
      cardsHtml +
      quickReply +
      "</div>" +
      "</section>"
    );
  }

  function renderChipRow(field, label) {
    var c = state.compose;
    var chips = c[field].map(function (addr, idx) {
      return '<span class="addr-chip">' + esc(addr) + '<button type="button" data-act="rm-chip" data-field="' + field + '" data-idx="' + idx + '">&times;</button></span>';
    }).join("");
    var acHtml = "";
    if (state.acField === field && state.acQuery.length >= 1) {
      var q = state.acQuery.toLowerCase();
      var matches = state.contacts.filter(function (ct) {
        return (ct.email.toLowerCase().indexOf(q) !== -1 || ct.name.toLowerCase().indexOf(q) !== -1) && c[field].indexOf(ct.email) === -1;
      }).slice(0, 6);
      if (matches.length) {
        acHtml = '<div class="ac-menu">' + matches.map(function (ct) {
          return '<button type="button" class="ac-opt" data-act="pick-ac" data-field="' + field + '" data-email="' + esc(ct.email) + '"><strong>' + esc(ct.name || ct.email) + "</strong><span>" + esc(ct.email) + "</span></button>";
        }).join("") + "</div>";
      }
    }
    var extras = field === "to"
      ? (!c.showCc ? '<button type="button" class="btn btn-sm" data-act="show-cc">Cc</button>' : "") +
        (!c.showBcc ? '<button type="button" class="btn btn-sm" data-act="show-bcc">Bcc</button>' : "")
      : "";
    return (
      '<div class="cd-row">' +
      '<label for="cd-' + field + '-input">' + label + "</label>" +
      '<div class="chip-field">' +
      chips +
      '<input id="cd-' + field + '-input" type="text" data-chip-field="' + field + '" value="' + esc(c[field + "Input"]) + '" placeholder="' + (c[field].length ? "" : "name@example.com") + '" autocomplete="off">' +
      "</div>" +
      extras +
      acHtml +
      "</div>"
    );
  }

  function updateComposeStatus() {
    var el = document.getElementById("cd-status");
    if (el && state.compose) el.textContent = state.compose.status || "";
  }

  function renderCompose() {
    var host = document.getElementById("compose-host");
    if (!host) return;
    if (!state.compose) {
      host.innerHTML = "";
      return;
    }
    var c = state.compose;
    var cls = "compose-drawer" + (c.minimized ? " is-min" : "") + (c.maximized ? " is-max" : "");
    var tplOpts = '<option value="">Template...</option>' + state.templates.map(function (t) {
      return '<option value="' + esc(t.id) + '">' + esc(t.label) + "</option>";
    }).join("");
    var attHtml = c.attachments.map(function (a, idx) {
      return '<span class="att-chip"><span>' + esc(a.name) + " (" + fmtSize(a.size || 0) + ')</span><button type="button" data-act="rm-att" data-idx="' + idx + '">&times;</button></span>';
    }).join("");

    host.innerHTML =
      '<section class="' + cls + '" aria-label="Compose message">' +
      '<div class="cd-head" data-act="cd-toggle-min">' +
      "<h3>" + esc(c.title) + "</h3>" +
      '<span id="cd-status" class="cd-status">' + esc(c.status) + "</span>" +
      '<button type="button" data-act="cd-min" title="Minimize">_</button>' +
      '<button type="button" data-act="cd-max" title="Expand">&#9744;</button>' +
      '<button type="button" data-act="cd-close" title="Close">&times;</button>' +
      "</div>" +
      '<div class="cd-body">' +
      renderChipRow("to", "To") +
      (c.showCc ? renderChipRow("cc", "Cc") : "") +
      (c.showBcc ? renderChipRow("bcc", "Bcc") : "") +
      '<div class="cd-row"><label for="cd-subject">Subject</label><input id="cd-subject" class="plain-in" type="text" value="' + esc(c.subject) + '" placeholder="Subject" maxlength="255"></div>' +
      '<textarea id="cd-body" class="cd-editor" placeholder="Write your message... (drop files here to attach)">' + esc(c.body) + "</textarea>" +
      '<div id="cd-dropzone" class="cd-dropzone">' + attHtml + "</div>" +
      "</div>" +
      '<div class="cd-foot">' +
      '<button type="button" class="btn btn-primary" data-act="cd-send"' + (c.sending ? " disabled" : "") + ">" + (c.sending ? "Sending..." : "Send") + "</button>" +
      '<button type="button" class="btn btn-sm" data-act="cd-draft">Save draft</button>' +
      '<label class="btn btn-sm">Attach<input id="cd-file-input" type="file" multiple class="sr"></label>' +
      '<select class="select-sm" data-act="cd-template" aria-label="Apply template">' + tplOpts + "</select>" +
      '<button type="button" class="btn btn-sm btn-danger ml-auto" data-act="cd-discard">Discard</button>' +
      "</div>" +
      "</section>";
  }

  function renderModal() {
    var host = document.getElementById("modal-host");
    if (!host) return;
    if (!state.modal) {
      host.innerHTML = "";
      return;
    }
    var m = state.modal;
    var inner = "";
    if (m.kind === "shortcuts") {
      var list = [
        ["Compose", "c"],
        ["Search mail", "/"],
        ["Next message", "j"],
        ["Previous message", "k"],
        ["Open message", "Enter"],
        ["Archive", "e"],
        ["Move to Trash", "#"],
        ["Star / Unstar", "s"],
        ["Mark unread", "u"],
        ["Reply", "r"],
        ["Reply all", "a"],
        ["Forward", "f"],
        ["Send message", "Ctrl+Enter"],
        ["Close modal", "Esc"]
      ];
      inner =
        '<div class="modal-head"><h2>Keyboard shortcuts</h2><button type="button" class="icon-btn" data-act="close-modal">&times;</button></div>' +
        '<div class="kbd-grid">' +
        list.map(function (row) { return '<div class="kbd-item"><span>' + row[0] + "</span><kbd>" + row[1] + "</kbd></div>"; }).join("") +
        "</div>";
    } else if (m.kind === "settings") {
      var id0 = state.identities[0] || { id: "", email: state.username, name: "", signature: "" };
      var signedCount = state.accounts.filter(function (a) { return a.signed_in; }).length;
      inner =
        '<div class="modal-head"><h2>Account and signature</h2><button type="button" class="icon-btn" data-act="close-modal">&times;</button></div>' +
        '<p class="msg-date">Active mailbox: ' + esc(state.username) + "</p>" +
        '<label class="field"><span>Display name</span><input id="set-name" type="text" value="' + esc(id0.name) + '" maxlength="80" placeholder="Meskd"></label>' +
        '<label class="field"><span>Plain-text signature</span><textarea id="set-sig" placeholder="Best regards,\nMeskd">' + esc(id0.signature) + "</textarea></label>" +
        '<div class="modal-actions">' +
        '<button type="button" class="btn btn-primary" data-act="save-identity" data-id="' + esc(id0.id) + '">Save signature</button>' +
        '<a class="btn" href="/login?add=1">Add account</a>' +
        '<form method="post" action="/logout" class="ml-auto"><input type="hidden" name="csrf" value="' + esc(state.csrf) + '"><button type="submit" class="btn btn-danger">Sign out</button></form>' +
        (signedCount > 1 ? '<form method="post" action="/logout-all"><input type="hidden" name="csrf" value="' + esc(state.csrf) + '"><button type="submit" class="btn btn-danger">Sign out all</button></form>' : "") +
        "</div>";
    } else if (m.kind === "folder") {
      var title = m.op === "rename" ? "Rename folder" : "Create folder";
      inner =
        '<div class="modal-head"><h2>' + title + '</h2><button type="button" class="icon-btn" data-act="close-modal">&times;</button></div>' +
        '<label class="field"><span>Folder name</span><input id="folder-name-in" type="text" value="' + esc(m.name || "") + '" maxlength="64" placeholder="Customers"></label>' +
        '<div class="modal-actions-end">' +
        '<button type="button" class="btn" data-act="close-modal">Cancel</button>' +
        '<button type="button" class="btn btn-primary" data-act="submit-folder" data-op="' + esc(m.op) + '" data-id="' + esc(m.id || "") + '">' + (m.op === "rename" ? "Save name" : "Create folder") + "</button>" +
        "</div>";
    }
    host.innerHTML = '<div class="modal-bg" data-act="modal-bg"><div class="modal">' + inner + "</div></div>";
  }

  function render() {
    var wsCls = "workspace" + (state.activeThread ? " has-thread" : "");
    var railCls = "rail" + (state.mobileNavOpen ? " is-open" : "");
    appEl.innerHTML =
      renderTopbar() +
      '<div class="' + wsCls + '">' +
      '<aside id="rail" class="' + railCls + '" aria-label="Mailboxes and accounts">' + renderRailHtml() + "</aside>" +
      renderListPane() +
      renderReaderPane() +
      "</div>" +
      '<div id="compose-host"></div>' +
      '<div id="modal-host"></div>' +
      '<div id="toast-wrap" class="toast-wrap" aria-live="polite"></div>';
    renderCompose();
    renderModal();
    renderToast();
  }

  appEl.addEventListener("click", function (ev) {
    var extLink = ev.target.closest ? ev.target.closest(".mail-html a[href]") : null;
    if (extLink) {
      var href = extLink.getAttribute("href") || "";
      if (/^(https?:|mailto:)/i.test(href)) {
        if (!window.confirm("Open external link?\n\n" + href)) {
          ev.preventDefault();
        }
        return;
      }
    }

    var el = ev.target.closest ? ev.target.closest("[data-act]") : null;
    if (!el) return;
    var act = el.getAttribute("data-act");

    if (act === "modal-bg") {
      if (ev.target === el) {
        state.modal = null;
        renderModal();
      }
      return;
    }

    if (act === "toggle-select") {
      ev.stopPropagation();
      var sid = el.getAttribute("data-id");
      state.selectedIds[sid] = el.checked;
      render();
      return;
    }
    if (act === "toggle-select-all") {
      var check = el.checked;
      state.selectedIds = {};
      if (check) {
        state.messages.forEach(function (m) { state.selectedIds[m.id] = true; });
      }
      render();
      return;
    }
    if (act === "toggle-nav") {
      state.mobileNavOpen = !state.mobileNavOpen;
      render();
      return;
    }
    if (act === "go-inbox") {
      ev.preventDefault();
      state.view = { mailbox: state.inboxId, tag: "", q: "", page: 0 };
      state.activeThread = null;
      state.activeThreadId = "";
      state.mobileNavOpen = false;
      loadMessages();
      return;
    }
    if (act === "select-mailbox") {
      state.view.mailbox = el.getAttribute("data-id") || "";
      state.view.tag = "";
      state.view.page = 0;
      state.activeThread = null;
      state.activeThreadId = "";
      state.mobileNavOpen = false;
      loadMessages();
      return;
    }
    if (act === "select-tag") {
      state.view.mailbox = "";
      state.view.tag = el.getAttribute("data-tag") || "";
      state.view.page = 0;
      state.activeThread = null;
      state.activeThreadId = "";
      state.mobileNavOpen = false;
      loadMessages();
      return;
    }
    if (act === "toggle-chip") {
      var tag = el.getAttribute("data-tag") || "";
      state.view.tag = state.view.tag === tag ? "" : tag;
      state.view.page = 0;
      loadMessages();
      return;
    }
    if (act === "clear-search") {
      state.view.q = "";
      state.view.page = 0;
      loadMessages();
      return;
    }
    if (act === "refresh") {
      loadBootstrap(true);
      if (state.activeThreadId) loadThread(state.activeThreadId, { links: state.linksEnabled });
      return;
    }
    if (act === "page-prev" && state.view.page > 0) {
      state.view.page -= 1;
      loadMessages();
      return;
    }
    if (act === "page-next") {
      state.view.page += 1;
      loadMessages();
      return;
    }
    if (act === "switch-account") {
      var targetAcct = el.getAttribute("data-account");
      if (!targetAcct || targetAcct.toLowerCase() === state.username.toLowerCase()) return;
      apiFetch("/api/account/switch", { method: "POST", json: { account: targetAcct } }).then(function (data) {
        if (data.needsLogin && data.url) {
          window.location.href = data.url;
          return;
        }
        state.activeThread = null;
        state.activeThreadId = "";
        state.view = { mailbox: "", tag: "", q: "", page: 0 };
        state.mobileNavOpen = false;
        loadBootstrap(false);
        showToast("Switched to " + targetAcct);
      }).catch(function (err) {
        showToast(err.message || "Could not switch account.", { err: true });
      });
      return;
    }
    if (act === "open-row") {
      if (ev.target.closest("input, button")) return;
      var rid = el.getAttribute("data-id");
      var tid = el.getAttribute("data-thread") || rid;
      var isDraft = el.getAttribute("data-draft") === "1";
      state.focusIndex = parseInt(el.getAttribute("data-idx") || "-1", 10);
      if (isDraft) {
        apiFetch("/api/thread/" + encodeURIComponent(rid)).then(function (data) {
          var dm = (data.messages || []).find(function (x) { return x.id === rid; }) || (data.messages || [])[0];
          if (!dm) return;
          openCompose({
            title: "Edit draft",
            draftId: dm.id,
            to: (dm.to || []).map(function (a) { return a.email; }).join(", "),
            cc: (dm.cc || []).map(function (a) { return a.email; }).join(", "),
            subject: dm.subject === "(no subject)" ? "" : dm.subject,
            body: dm.plain_text || ""
          });
        });
        return;
      }
      loadThread(tid);
      return;
    }
    if (act === "row-op") {
      ev.stopPropagation();
      runAction([el.getAttribute("data-id")], el.getAttribute("data-op"));
      return;
    }
    if (act === "bulk") {
      var ids = Object.keys(state.selectedIds).filter(function (k) { return state.selectedIds[k]; });
      runAction(ids, el.getAttribute("data-op"));
      return;
    }
    if (act === "bulk-move") {
      var sel = document.getElementById("bulk-move-sel");
      var ids2 = Object.keys(state.selectedIds).filter(function (k) { return state.selectedIds[k]; });
      if (sel && sel.value) runAction(ids2, "move", { mailbox: sel.value });
      return;
    }
    if (act === "empty-trash") {
      if (!window.confirm("Permanently delete every message in Trash?")) return;
      apiFetch("/api/empty-trash", { method: "POST", json: { mailbox_id: state.view.mailbox } }).then(function (data) {
        if (data.mailboxes) state.mailboxes = data.mailboxes;
        state.activeThread = null;
        state.activeThreadId = "";
        showToast("Trash emptied");
        loadMessages();
      }).catch(function (err) {
        showToast(err.message || "Could not empty Trash.", { err: true });
      });
      return;
    }
    if (act === "close-thread") {
      state.activeThread = null;
      state.activeThreadId = "";
      render();
      return;
    }
    if (act === "thread-op" && state.activeThread) {
      var tids = state.activeThread.messages.map(function (m) { return m.id; });
      runAction(tids, el.getAttribute("data-op"));
      return;
    }
    if (act === "thread-move" && state.activeThread) {
      var msel = document.getElementById("thread-move-sel");
      var tids2 = state.activeThread.messages.map(function (m) { return m.id; });
      if (msel && msel.value) runAction(tids2, "move", { mailbox: msel.value });
      return;
    }
    if (act === "toggle-card") {
      var cid = el.getAttribute("data-id");
      state.collapsedMap[cid] = !state.collapsedMap[cid];
      render();
      return;
    }
    if (act === "toggle-expand-all" && state.activeThread) {
      var anyCollapsed = state.activeThread.messages.some(function (m) { return !!state.collapsedMap[m.id]; });
      state.collapsedMap = {};
      if (!anyCollapsed) {
        for (var k = 0; k < state.activeThread.messages.length - 1; k++) {
          state.collapsedMap[state.activeThread.messages[k].id] = true;
        }
      }
      render();
      return;
    }
    if (act === "show-remote-images") {
      state.remoteFrameIds[el.getAttribute("data-id")] = true;
      render();
      return;
    }
    if (act === "enable-links" && state.activeThreadId) {
      loadThread(state.activeThreadId, { links: true });
      return;
    }
    if (act === "qr-mode") {
      state.quickReplyMode = el.getAttribute("data-mode") || "reply";
      render();
      return;
    }
    if (act === "qr-popout" && state.activeThread) {
      var lastMsg = state.activeThread.messages[state.activeThread.messages.length - 1];
      var rd = buildReplyData(lastMsg, state.quickReplyMode);
      if (state.quickReplyBody.trim()) {
        rd.body = state.quickReplyBody + "\n" + rd.body;
      }
      openCompose(rd);
      return;
    }
    if (act === "qr-send") {
      sendQuickReply();
      return;
    }
    if (act === "open-compose") {
      openCompose({});
      return;
    }
    if (act === "cd-toggle-min") {
      if (ev.target.closest("button")) return;
      if (state.compose) {
        state.compose.minimized = !state.compose.minimized;
        if (state.compose.minimized) state.compose.maximized = false;
        renderCompose();
      }
      return;
    }
    if (act === "cd-min" && state.compose) {
      state.compose.minimized = !state.compose.minimized;
      if (state.compose.minimized) state.compose.maximized = false;
      renderCompose();
      return;
    }
    if (act === "cd-max" && state.compose) {
      state.compose.maximized = !state.compose.maximized;
      state.compose.minimized = false;
      renderCompose();
      return;
    }
    if (act === "cd-close" && state.compose) {
      saveDraftNow(true);
      state.compose = null;
      renderCompose();
      return;
    }
    if (act === "cd-discard" && state.compose) {
      var did = state.compose.draftId;
      clearTimeout(state.draftTimer);
      state.compose = null;
      renderCompose();
      if (did) runAction([did], "destroy", { silent: true });
      showToast("Draft discarded");
      return;
    }
    if (act === "cd-draft") {
      saveDraftNow(false);
      return;
    }
    if (act === "cd-send") {
      sendComposeNow();
      return;
    }
    if (act === "show-cc" && state.compose) {
      state.compose.showCc = true;
      renderCompose();
      return;
    }
    if (act === "show-bcc" && state.compose) {
      state.compose.showBcc = true;
      renderCompose();
      return;
    }
    if (act === "rm-chip" && state.compose) {
      var f = el.getAttribute("data-field");
      var ix = parseInt(el.getAttribute("data-idx") || "-1", 10);
      if (ix >= 0) state.compose[f].splice(ix, 1);
      renderCompose();
      scheduleDraftSave();
      return;
    }
    if (act === "pick-ac" && state.compose) {
      var af = el.getAttribute("data-field");
      var em = el.getAttribute("data-email");
      if (em && state.compose[af].indexOf(em) === -1) state.compose[af].push(em);
      state.compose[af + "Input"] = "";
      state.acField = null;
      state.acQuery = "";
      renderCompose();
      var inp = document.getElementById("cd-" + af + "-input");
      if (inp) inp.focus();
      scheduleDraftSave();
      return;
    }
    if (act === "rm-att" && state.compose) {
      var aix = parseInt(el.getAttribute("data-idx") || "-1", 10);
      if (aix >= 0) state.compose.attachments.splice(aix, 1);
      renderCompose();
      scheduleDraftSave();
      return;
    }
    if (act === "open-shortcuts") {
      state.modal = { kind: "shortcuts" };
      renderModal();
      return;
    }
    if (act === "open-settings") {
      state.modal = { kind: "settings" };
      renderModal();
      return;
    }
    if (act === "new-folder-modal") {
      state.modal = { kind: "folder", op: "create", id: "", name: "" };
      renderModal();
      setTimeout(function () { var fi = document.getElementById("folder-name-in"); if (fi) fi.focus(); }, 20);
      return;
    }
    if (act === "rename-folder-modal") {
      ev.stopPropagation();
      state.modal = { kind: "folder", op: "rename", id: el.getAttribute("data-id"), name: el.getAttribute("data-name") };
      renderModal();
      setTimeout(function () { var fi = document.getElementById("folder-name-in"); if (fi) fi.focus(); }, 20);
      return;
    }
    if (act === "delete-folder") {
      ev.stopPropagation();
      var fname = el.getAttribute("data-name") || "folder";
      if (!window.confirm("Delete folder '" + fname + "'?")) return;
      apiFetch("/api/folder", { method: "POST", json: { op: "delete", id: el.getAttribute("data-id") } }).then(function (data) {
        if (data.mailboxes) state.mailboxes = data.mailboxes;
        showToast("Folder deleted");
        render();
      }).catch(function (err) {
        showToast(err.message || "Could not delete folder.", { err: true });
      });
      return;
    }
    if (act === "submit-folder") {
      var fin = document.getElementById("folder-name-in");
      var nameVal = fin ? fin.value.trim() : "";
      if (!nameVal) return;
      apiFetch("/api/folder", {
        method: "POST",
        json: { op: el.getAttribute("data-op"), id: el.getAttribute("data-id") || "", name: nameVal }
      }).then(function (data) {
        if (data.mailboxes) state.mailboxes = data.mailboxes;
        state.modal = null;
        showToast("Folder saved");
        render();
      }).catch(function (err) {
        showToast(err.message || "Folder change failed.", { err: true });
      });
      return;
    }
    if (act === "save-identity") {
      var idId = el.getAttribute("data-id") || "";
      var nm = document.getElementById("set-name");
      var sg = document.getElementById("set-sig");
      apiFetch("/api/identity", {
        method: "POST",
        json: { id: idId, name: nm ? nm.value : "", signature: sg ? sg.value : "" }
      }).then(function () {
        if (state.identities[0]) {
          state.identities[0].name = nm ? nm.value : "";
          state.identities[0].signature = sg ? sg.value : "";
        }
        state.modal = null;
        renderModal();
        showToast("Signature saved");
      }).catch(function (err) {
        showToast(err.message || "Could not update signature.", { err: true });
      });
      return;
    }
    if (act === "close-modal") {
      state.modal = null;
      renderModal();
      return;
    }
    if (act === "undo-toast" && state.toast && state.toast.undo) {
      var fn = state.toast.undo;
      state.toast = null;
      renderToast();
      fn();
    }
  });

  appEl.addEventListener("change", function (ev) {
    var el = ev.target;
    if (!el) return;
    var act = el.getAttribute("data-act");
    if (act === "thread-ticket" && state.activeThread) {
      var tids = state.activeThread.messages.map(function (m) { return m.id; });
      runAction(tids, el.value);
      return;
    }
    if (act === "cd-template" && state.compose) {
      var tid = el.value;
      var tpl = state.templates.find(function (t) { return t.id === tid; });
      if (tpl) {
        if (!state.compose.subject) state.compose.subject = tpl.subject;
        state.compose.body = tpl.body;
        renderCompose();
        scheduleDraftSave();
      }
      return;
    }
    if (act === "qr-template") {
      var qtid = el.value;
      var qtpl = state.templates.find(function (t) { return t.id === qtid; });
      if (qtpl) {
        state.quickReplyBody = qtpl.body;
        var ta = document.getElementById("qr-textarea");
        if (ta) ta.value = qtpl.body;
      }
      el.value = "";
      return;
    }
    if (el.id === "cd-file-input" && el.files && el.files.length) {
      uploadFiles(el.files);
      el.value = "";
    }
  });

  appEl.addEventListener("input", function (ev) {
    var el = ev.target;
    if (!el) return;
    if (el.id === "search-input") {
      state.view.q = el.value;
      state.view.page = 0;
      clearTimeout(state.searchTimer);
      state.searchTimer = setTimeout(function () {
        loadMessages();
      }, 280);
      return;
    }
    if (el.id === "qr-textarea") {
      state.quickReplyBody = el.value;
      return;
    }
    if (!state.compose) return;
    if (el.id === "cd-subject") {
      state.compose.subject = el.value;
      scheduleDraftSave();
      return;
    }
    if (el.id === "cd-body") {
      state.compose.body = el.value;
      scheduleDraftSave();
      return;
    }
    var cf = el.getAttribute("data-chip-field");
    if (cf) {
      state.compose[cf + "Input"] = el.value;
      if (/[,\s;]$/.test(el.value)) {
        commitChipInput(cf);
        renderCompose();
        var reEl = document.getElementById("cd-" + cf + "-input");
        if (reEl) reEl.focus();
        scheduleDraftSave();
      } else {
        state.acField = cf;
        state.acQuery = el.value.trim();
        renderCompose();
        var reEl2 = document.getElementById("cd-" + cf + "-input");
        if (reEl2) {
          reEl2.focus();
          reEl2.setSelectionRange(reEl2.value.length, reEl2.value.length);
        }
      }
    }
  });

  appEl.addEventListener("keydown", function (ev) {
    var el = ev.target;
    if (el && el.getAttribute && el.getAttribute("data-chip-field") && state.compose) {
      var cf = el.getAttribute("data-chip-field");
      if (ev.key === "Enter" || ev.key === "Tab" || ev.key === ",") {
        if (el.value.trim()) {
          ev.preventDefault();
          commitChipInput(cf);
          renderCompose();
          var inp = document.getElementById("cd-" + cf + "-input");
          if (inp) inp.focus();
          scheduleDraftSave();
        }
      } else if (ev.key === "Backspace" && !el.value && state.compose[cf].length) {
        state.compose[cf].pop();
        renderCompose();
        var inp2 = document.getElementById("cd-" + cf + "-input");
        if (inp2) inp2.focus();
        scheduleDraftSave();
      }
      return;
    }
    if ((ev.ctrlKey || ev.metaKey) && ev.key === "Enter") {
      if (el && el.id === "qr-textarea") {
        ev.preventDefault();
        sendQuickReply();
        return;
      }
      if (state.compose && !state.compose.minimized) {
        ev.preventDefault();
        sendComposeNow();
        return;
      }
    }
  });

  appEl.addEventListener("dragover", function (ev) {
    if (!state.compose) return;
    var dz = ev.target.closest ? ev.target.closest(".compose-drawer") : null;
    if (!dz) return;
    ev.preventDefault();
    var zone = document.getElementById("cd-dropzone");
    if (zone) zone.classList.add("is-over");
  });

  appEl.addEventListener("dragleave", function (ev) {
    var zone = document.getElementById("cd-dropzone");
    if (zone && ev.target === zone) zone.classList.remove("is-over");
  });

  appEl.addEventListener("drop", function (ev) {
    if (!state.compose) return;
    var dz = ev.target.closest ? ev.target.closest(".compose-drawer") : null;
    if (!dz) return;
    ev.preventDefault();
    var zone = document.getElementById("cd-dropzone");
    if (zone) zone.classList.remove("is-over");
    if (ev.dataTransfer && ev.dataTransfer.files && ev.dataTransfer.files.length) {
      uploadFiles(ev.dataTransfer.files);
    }
  });

  document.addEventListener("keydown", function (ev) {
    if (ev.key === "Escape") {
      if (state.modal) {
        state.modal = null;
        renderModal();
        return;
      }
      if (ev.target && /input|textarea|select/i.test(ev.target.tagName)) {
        ev.target.blur();
      }
      return;
    }
    if (ev.metaKey || ev.ctrlKey || ev.altKey) return;
    var tag = ev.target && ev.target.tagName ? ev.target.tagName.toLowerCase() : "";
    if (tag === "input" || tag === "textarea" || tag === "select") return;

    if (ev.key === "?") {
      ev.preventDefault();
      state.modal = { kind: "shortcuts" };
      renderModal();
    } else if (ev.key === "/") {
      ev.preventDefault();
      var s = document.getElementById("search-input");
      if (s) s.focus();
    } else if (ev.key === "c") {
      ev.preventDefault();
      openCompose({});
    } else if (ev.key === "j" || ev.key === "k") {
      if (!state.messages.length) return;
      ev.preventDefault();
      state.focusIndex = ev.key === "j"
        ? Math.min(state.focusIndex + 1, state.messages.length - 1)
        : Math.max(state.focusIndex - 1, 0);
      var m = state.messages[state.focusIndex];
      if (m) loadThread(m.thread_id || m.id);
    } else if (ev.key === "e" && state.activeThread) {
      ev.preventDefault();
      runAction(state.activeThread.messages.map(function (m) { return m.id; }), "archive");
    } else if (ev.key === "#" && state.activeThread) {
      ev.preventDefault();
      runAction(state.activeThread.messages.map(function (m) { return m.id; }), "delete");
    } else if (ev.key === "s" && state.activeThread) {
      ev.preventDefault();
      var last = state.activeThread.messages[state.activeThread.messages.length - 1];
      runAction([last.id], last.starred ? "unstar" : "star");
    } else if (ev.key === "u" && state.activeThread) {
      ev.preventDefault();
      runAction(state.activeThread.messages.map(function (m) { return m.id; }), "mark-unread");
    } else if ((ev.key === "r" || ev.key === "a" || ev.key === "f") && state.activeThread) {
      ev.preventDefault();
      state.quickReplyMode = ev.key === "a" ? "reply-all" : (ev.key === "f" ? "forward" : "reply");
      render();
      var ta = document.getElementById("qr-textarea");
      if (ta) ta.focus();
    }
  });

  loadBootstrap(false);
})();
"##;

pub fn document(title: &str, brand: &str, body: &str) -> String {
    let title = escape_html(title);
    let brand = escape_html(brand);
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex, nofollow">
<meta name="referrer" content="no-referrer">
<title>{title} | {brand}</title>
<link rel="stylesheet" href="/assets/style.css">
</head>
<body>
{body}
</body>
</html>"#
    )
}

pub fn bar(brand: &str, _active: Option<&crate::session::Active>) -> String {
    let brand = escape_html(brand);
    format!(
        "<header class=\"bar\"><div class=\"bar-in\"><a class=\"brand\" href=\"/inbox\"><span class=\"brand-mark\">M</span><b>{brand}</b></a></div></header>"
    )
}

pub fn notice(message: &str, warn: bool) -> String {
    format!(
        "<p class=\"notice{}\">{}</p>",
        if warn { " warn" } else { "" },
        escape_html(message)
    )
}
