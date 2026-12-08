//! Links: `[text](url)` in Markdown, `<a href="url">text</a>` in HTML.

use std::ops::Range;

use super::{
    Edit, Problem, Syntax, escape_attribute, escape_text,
    lines::{
        self, Kind, ends_with_ignore_case, find_ignore_case, starts_with_ignore_case, tag_length,
    },
};

/// Schemes a link may have; anything else, `javascript:` above all, doesn't pass.
const SCHEMES: &[&str] = &["http", "https", "mailto"];

/// The address the way a link may have it: `www.example.com` and `example.com/page` get
/// `https://`, and besides `http(s)` and `mailto:` only addresses on the site (`/…`, `#…`, `?…`)
/// pass. `None` — not an address for a link.
pub fn normalize_url(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    if url.starts_with(['#', '?']) || (url.starts_with('/') && !url.starts_with("//")) {
        return Some(url.to_string());
    }
    if let Some(rest) = url.strip_prefix("//") {
        return looks_like_host(rest).then(|| format!("https://{rest}"));
    }
    if let Some((scheme, _)) = url.split_once(':')
        && is_scheme(scheme)
    {
        return SCHEMES
            .contains(&scheme.to_ascii_lowercase().as_str())
            .then(|| url.to_string());
    }
    looks_like_host(url).then(|| format!("https://{url}"))
}

/// A scheme: a letter, then letters, digits, `+` or `-` (a dot would make it a host with a port).
fn is_scheme(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-'))
}

/// `example.com/…` — a host name with a dot, before the path.
fn looks_like_host(url: &str) -> bool {
    let host = url.split(['/', '?', '#']).next().unwrap_or_default();
    host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '.' | ':'))
}

/// The address and the text of a link that is the whole of `selected`: `[text](url)`
/// in Markdown, `<a href="url">text</a>` in HTML — as written.
pub fn parse_link(syntax: Syntax, selected: &str) -> Option<(String, String)> {
    let selected = selected.trim();
    match syntax {
        Syntax::Markdown => {
            let inner = selected.strip_prefix('[')?.strip_suffix(')')?;
            let middle = inner.find("](")?;
            let url = &inner[middle + 2..];
            let url = url
                .strip_prefix('<')
                .and_then(|url| url.strip_suffix('>'))
                .unwrap_or(url);
            (!url.contains(char::is_whitespace))
                .then(|| (url.to_string(), inner[..middle].to_string()))
        }
        Syntax::Html => {
            if !starts_with_ignore_case(selected, "<a ") || !ends_with_ignore_case(selected, "</a>")
            {
                return None;
            }
            let open = tag_length(selected)?;
            let href = href(&selected[..open])?;
            Some((
                href.to_string(),
                selected[open..selected.len() - 4].to_string(),
            ))
        }
    }
}

/// The `href` of an `<a>` tag, in quotes.
fn href(tag: &str) -> Option<&str> {
    let at = find_ignore_case(tag, "href=")? + "href=".len();
    let rest = &tag[at..];
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let rest = &rest[1..];
    rest.find(quote).map(|end| &rest[..end])
}

/// A link to `url` in place of the selection. Its text: `label` when typed, otherwise the
/// selected text — or the text of the link selected whole, which gets the new address.
pub(super) fn link(
    url: &str,
    label: &str,
    syntax: Syntax,
    text: &str,
    selection: Range<usize>,
) -> Result<Edit, Problem> {
    let url = normalize_url(url).ok_or(Problem::BadUrl)?;
    let lines = lines::scan(text, syntax);
    let touched = &lines[lines::touched(&lines, &selection)];
    if touched.iter().any(|line| line.kind == Kind::Code) {
        return Err(Problem::InCode);
    }
    // `[text](url)` would show as it is written there
    if touched.iter().any(|line| line.kind == Kind::Html) {
        return Err(Problem::InHtml);
    }
    // a double click also selects the space after a word — it stays outside the link
    let raw = &text[selection.clone()];
    let selected = raw.trim();
    let start = selection.start + (raw.len() - raw.trim_start().len());
    let range = start..start + selected.len();
    if selected.contains('\n') {
        return Err(Problem::SeveralParagraphs);
    }

    let written = match parse_link(syntax, selected) {
        Some((_, written)) => written,
        None => selected.to_string(),
    };
    let typed = label.trim();
    let link = match syntax {
        Syntax::Markdown => markdown_link(&url, typed, &written),
        Syntax::Html => html_link(&url, typed, &written),
    };
    let end = range.start + link.len();
    Ok(Edit {
        range,
        insert: link,
        select: end..end,
    })
}

fn markdown_link(url: &str, typed: &str, written: &str) -> String {
    let label = if !typed.is_empty() && typed != written {
        escape_label(typed)
    } else if !written.is_empty() {
        written.to_string()
    } else if is_absolute(url) && !url.contains(char::is_whitespace) {
        // nothing to show but the address — an autolink
        return format!("<{url}>");
    } else {
        escape_label(url)
    };
    format!("[{label}]({})", destination(url))
}

fn html_link(url: &str, typed: &str, written: &str) -> String {
    let label = if !typed.is_empty() && typed != written {
        escape_text(typed)
    } else if !written.is_empty() {
        written.to_string()
    } else {
        escape_text(url)
    };
    format!("<a href=\"{}\">{label}</a>", escape_attribute(url))
}

fn is_absolute(url: &str) -> bool {
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| starts_with_ignore_case(url, scheme))
}

/// Typed text of a link, its brackets as text.
fn escape_label(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '[' | ']') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The address as a Markdown destination: white space and `<`, `>` encoded, and parentheses
/// too, unless they pair up as in Wikipedia's addresses.
fn destination(url: &str) -> String {
    let mut depth = 0i32;
    let mut balanced = true;
    for c in url.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        balanced &= depth >= 0;
    }
    balanced &= depth == 0;

    let mut out = String::with_capacity(url.len());
    for c in url.chars() {
        match c {
            c if c.is_whitespace() => out.push_str("%20"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            '(' if !balanced => out.push_str("%28"),
            ')' if !balanced => out.push_str("%29"),
            c => out.push(c),
        }
    }
    out
}
