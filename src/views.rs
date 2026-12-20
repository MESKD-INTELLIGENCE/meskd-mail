use crate::html::escape_html;

pub const CLIENT_JS: &str = r##"
(function () {
  "use strict";
  document.addEventListener("click", function (event) {
    var link = event.target.closest ? event.target.closest(".body a[href]") : null;
    if (!link) return;
    var href = link.getAttribute("href") || "";
    if (!/^(https?:|mailto:)/i.test(href)) return;
    if (!window.confirm("Open this link?\n\n" + href)) {
      event.preventDefault();
    }
  });

  var toggleAll = document.querySelector("[data-select-all]");
  if (toggleAll) {
    toggleAll.addEventListener("change", function () {
      var boxes = document.querySelectorAll("input[name='ids']");
      for (var i = 0; i < boxes.length; i++) {
        boxes[i].checked = toggleAll.checked;
      }
    });
  }

  var rowIndex = -1;
  document.addEventListener("keydown", function (event) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    var tag = event.target && event.target.tagName ? event.target.tagName.toLowerCase() : "";
    if (tag === "input" || tag === "textarea" || tag === "select") {
      if (event.key === "Escape") event.target.blur();
      return;
    }
    if (event.key === "/") {
      var search = document.querySelector("#global-search, #mail-search");
      if (search) {
        event.preventDefault();
        search.focus();
      }
      return;
    }
    if (event.key === "c") {
      var compose = document.querySelector("a[href='/compose']");
      if (compose) {
        event.preventDefault();
        window.location.href = compose.getAttribute("href");
      }
      return;
    }
    if (event.key === "r") {
      var reply = document.querySelector("a[href^='/compose?reply=']");
      if (reply) {
        event.preventDefault();
        window.location.href = reply.getAttribute("href");
      }
      return;
    }
    if (event.key === "j" || event.key === "k") {
      var links = document.querySelectorAll(".rows .row a");
      if (!links.length) return;
      event.preventDefault();
      rowIndex = event.key === "j"
        ? Math.min(rowIndex + 1, links.length - 1)
        : Math.max(rowIndex - 1, 0);
      links[rowIndex].focus();
    }
  });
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
<script src="/assets/client.js" defer></script>
</body>
</html>"#
    )
}

pub fn bar(brand: &str, active: Option<&crate::session::Active>) -> String {
    let brand = escape_html(brand);
    let Some(active) = active else {
        return format!(
            "<header class=\"bar\"><div class=\"bar-in\"><a class=\"brand\" href=\"/inbox\"><b>{brand}</b></a></div></header>"
        );
    };
    let mut names: Vec<String> = active.known.clone();
    for name in &active.accounts {
        if !names.iter().any(|existing| existing.eq_ignore_ascii_case(name)) {
            names.push(name.clone());
        }
    }
    let switcher = if names.len() > 1 {
        let options: String = names
            .iter()
            .map(|name| {
                let selected = if name.eq_ignore_ascii_case(&active.username) {
                    " selected"
                } else {
                    ""
                };
                let signed_in = active
                    .accounts
                    .iter()
                    .any(|item| item.eq_ignore_ascii_case(name));
                let label = if signed_in {
                    name.clone()
                } else {
                    format!("{name} (sign in)")
                };
                format!(
                    "<option value=\"{}\"{}>{}</option>",
                    escape_html(name),
                    selected,
                    escape_html(&label)
                )
            })
            .collect();
        format!(
            "<form class=\"switcher\" method=\"post\" action=\"/account/switch\"><input type=\"hidden\" name=\"csrf\" value=\"{}\"><label class=\"sr\" for=\"account-select\">Account</label><select id=\"account-select\" name=\"account\">{}</select><button class=\"linkish\" type=\"submit\">Switch</button></form>",
            escape_html(&active.csrf),
            options
        )
    } else {
        String::new()
    };
    let sign_out_all = if active.accounts.len() > 1 {
        format!(
            "<form method=\"post\" action=\"/logout-all\"><input type=\"hidden\" name=\"csrf\" value=\"{}\"><button type=\"submit\" class=\"linkish\">Sign out all</button></form>",
            escape_html(&active.csrf)
        )
    } else {
        String::new()
    };
    format!(
        "<header class=\"bar\"><div class=\"bar-in\"><a class=\"brand\" href=\"/inbox\"><b>{brand}</b></a><form class=\"bar-search\" method=\"get\" action=\"/search\"><label class=\"sr\" for=\"global-search\">Search all mail</label><input id=\"global-search\" type=\"search\" name=\"q\" placeholder=\"Search all mail (/)\"><button class=\"linkish\" type=\"submit\">Search</button></form><span class=\"who\">{}</span>{}<a class=\"bar-compose\" href=\"/compose\">Compose</a><a class=\"linkish\" href=\"/login?add=1\">Add account</a><form method=\"post\" action=\"/logout\"><input type=\"hidden\" name=\"csrf\" value=\"{}\"><button type=\"submit\" class=\"linkish\">Sign out</button></form>{}</div></header>",
        escape_html(&active.username),
        switcher,
        escape_html(&active.csrf),
        sign_out_all
    )
}

pub fn notice(message: &str, warn: bool) -> String {
    format!(
        "<p class=\"notice{}\">{}</p>",
        if warn { " warn" } else { "" },
        escape_html(message)
    )
}
