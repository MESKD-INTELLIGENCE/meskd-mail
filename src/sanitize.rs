use std::collections::{HashMap, HashSet};

use ammonia::{Builder, UrlRelative};

use crate::html::escape_attr;

pub fn sanitize_mail_html(raw: &str) -> String {
    let tags: HashSet<&str> = [
        "a",
        "abbr",
        "b",
        "blockquote",
        "br",
        "caption",
        "center",
        "code",
        "col",
        "colgroup",
        "dd",
        "del",
        "div",
        "dl",
        "dt",
        "em",
        "figcaption",
        "figure",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "hr",
        "i",
        "img",
        "ins",
        "kbd",
        "li",
        "mark",
        "ol",
        "p",
        "pre",
        "q",
        "s",
        "samp",
        "small",
        "span",
        "strike",
        "strong",
        "sub",
        "sup",
        "table",
        "tbody",
        "td",
        "tfoot",
        "th",
        "thead",
        "tr",
        "tt",
        "u",
        "ul",
        "var",
        "wbr",
    ]
    .into_iter()
    .collect();
    let mut tag_attributes: HashMap<&str, HashSet<&str>> = HashMap::new();
    tag_attributes.insert("a", ["href", "title"].into_iter().collect());
    tag_attributes.insert(
        "img",
        ["src", "alt", "title", "width", "height"]
            .into_iter()
            .collect(),
    );
    for tag in ["table", "td", "th", "tr", "col", "colgroup"] {
        tag_attributes.insert(
            tag,
            [
                "align",
                "width",
                "height",
                "bgcolor",
                "valign",
                "colspan",
                "rowspan",
                "border",
                "cellpadding",
                "cellspacing",
            ]
            .into_iter()
            .collect(),
        );
    }
    let generic: HashSet<&str> = ["style", "class", "id", "title", "lang", "dir", "align"]
        .into_iter()
        .collect();
    let schemes: HashSet<&str> = ["http", "https", "mailto"].into_iter().collect();
    let style_properties: HashSet<&str> = [
        "color",
        "background-color",
        "background",
        "font",
        "font-family",
        "font-size",
        "font-weight",
        "font-style",
        "font-variant",
        "text-align",
        "text-decoration",
        "text-transform",
        "text-indent",
        "line-height",
        "letter-spacing",
        "margin",
        "margin-top",
        "margin-right",
        "margin-bottom",
        "margin-left",
        "padding",
        "padding-top",
        "padding-right",
        "padding-bottom",
        "padding-left",
        "border",
        "border-top",
        "border-right",
        "border-bottom",
        "border-left",
        "border-color",
        "border-style",
        "border-width",
        "border-collapse",
        "border-spacing",
        "width",
        "height",
        "max-width",
        "min-width",
        "max-height",
        "display",
        "vertical-align",
        "float",
        "list-style",
        "list-style-type",
        "table-layout",
        "white-space",
    ]
    .into_iter()
    .collect();
    Builder::new()
        .tags(tags)
        .tag_attributes(tag_attributes)
        .generic_attributes(generic)
        .url_schemes(schemes)
        .url_relative(UrlRelative::Deny)
        .link_rel(Some("noopener noreferrer nofollow"))
        .id_prefix(Some("mail-"))
        .strip_comments(true)
        .filter_style_properties(style_properties)
        .clean(raw)
        .to_string()
}

pub fn is_local_url(url: &str) -> bool {
    let url = url.trim_start();
    url.starts_with("data:image/")
        || url.starts_with('#')
        || (url.starts_with('/') && !url.starts_with("//"))
}

pub fn resolve_cid(html: &str, cid_urls: &HashMap<String, String>) -> String {
    let mut out = html.to_string();
    for (cid, url) in cid_urls.iter().take(64) {
        let safe = !cid.is_empty()
            && cid.len() <= 128
            && cid
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '@' | '.' | '_' | '-' | '+'));
        if safe {
            out = out.replace(&format!("src=\"cid:{cid}\""), &format!("src=\"{url}\""));
        }
    }
    out
}

pub fn block_images(html: &str) -> String {
    rewrite_images(html)
}

pub fn block_links(html: &str) -> String {
    rewrite_links(html)
}

pub fn strip_inline_styles(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(pos) = rest.find(" style=\"") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 8..];
        if let Some(end) = after.find('"') {
            rest = &after[end + 1..];
        } else {
            rest = after;
            break;
        }
    }
    out.push_str(rest);
    out
}

fn rewrite_images(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<img") {
        let end = match rest[start..].find('>') {
            Some(offset) => start + offset,
            None => break,
        };
        out.push_str(&rest[..start]);
        let tag = &rest[start..=end];
        match attribute(tag, "src") {
            Some(src) if is_local_url(&src) => out.push_str(tag),
            Some(_) => {
                let alt = attribute(tag, "alt").unwrap_or_default();
                let label = if alt.is_empty() {
                    "Remote image blocked".to_string()
                } else {
                    format!("Remote image blocked: {}", truncate(&alt, 80))
                };
                out.push_str(&format!(
                    "<span class=\"blocked-img\" role=\"note\">{}</span>",
                    escape_attr(&label)
                ));
            }
            None => out.push_str(tag),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn rewrite_links(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<a ") {
        let end = match rest[start..].find('>') {
            Some(offset) => start + offset,
            None => break,
        };
        out.push_str(&rest[..start]);
        let tag = &rest[start..=end];
        match attribute(tag, "href") {
            Some(href) if is_local_url(&href) => out.push_str(tag),
            Some(href) => out.push_str(&format!(
                "<a class=\"blocked-link\" data-href=\"{}\" rel=\"noopener noreferrer nofollow\" title=\"Link is disabled until you confirm it\">",
                escape_attr(&href)
            )),
            None => out.push_str(tag),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let prefix = format!("{name}=\"");
    let start = tag.find(&prefix)? + prefix.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    text.chars().take(max).collect::<String>() + "..."
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_scripts_and_event_handlers() {
        let clean = sanitize_mail_html(
            r#"<p onclick="x()">Hi</p><script>alert(1)</script><a href="javascript:x()">bad</a>"#,
        );
        assert!(clean.contains("<p>Hi</p>"));
        assert!(!clean.contains("script"));
        assert!(!clean.contains("onclick"));
        assert!(!clean.contains("javascript:"));
    }

    #[test]
    fn keeps_mail_formatting() {
        let clean = sanitize_mail_html(
            r#"<table><tr><td style="color: red; position: fixed">Cell</td></tr></table>"#,
        );
        assert!(clean.contains("color: red") || clean.contains("color:red"));
        assert!(!clean.contains("position"));
        assert!(clean.contains("table"));
    }

    #[test]
    fn blocks_remote_images_but_keeps_local_ones() {
        let html = r#"<img src="https://tracker.example/pixel.gif"><img src="data:image/gif;base64,R0lGOD"><img src="/blob/abc">"#;
        let blocked = block_images(html);
        assert!(blocked.contains("Remote image blocked"));
        assert_eq!(blocked.matches("<img").count(), 2);
        assert!(!blocked.contains("tracker.example"));
    }

    #[test]
    fn rewrites_cid_images_to_local_urls() {
        let mut cid = HashMap::new();
        cid.insert(
            "logo@x".to_string(),
            "/jmap/download/a/b/logo.png".to_string(),
        );
        let resolved = resolve_cid(r#"<img src="cid:logo@x">"#, &cid);
        assert!(resolved.contains("/jmap/download/a/b/logo.png"));
        assert!(block_images(&resolved).contains("<img"));
    }

    #[test]
    fn disables_remote_links_until_confirmed() {
        let blocked = block_links(r##"<a href="https://example.com">x</a><a href="#top">y</a>"##);
        assert!(blocked.contains("data-href=\"https://example.com\""));
        assert!(!blocked.contains("<a href=\"https://example.com\""));
        assert!(blocked.contains("<a href=\"#top\""));
    }
}
