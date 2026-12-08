//! A small line scanner: which lines are text, code, raw HTML or table rows, and where the text
//! of a line starts once quote and list markers, a heading's `#`s or block tags are left out.

use std::ops::Range;

use vertigo_cmark::table_spans;

use super::Syntax;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Blank,
    Text,
    /// A line of a code block, its fences included — markup there shows as it is written.
    Code,
    /// A line of a raw HTML block in Markdown.
    Html,
    /// A row of a table, the delimiter row included.
    TableRow,
    /// A thematic break or a setext heading's underline (`---`, `===`).
    Rule,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Line {
    pub start: usize,
    /// The end of the line, before its line break.
    pub end: usize,
    /// The start of the next line.
    pub next: usize,
    pub kind: Kind,
    /// Where the line starts once its indentation and quote or list markers are left out
    /// (Markdown) or its indentation (HTML).
    pub body: usize,
    /// The text proper: without a heading's `#`s (Markdown) or the block tags around it
    /// (HTML), and without spaces at the end.
    pub content_start: usize,
    pub content_end: usize,
}

/// The lines of the text, at least one.
pub(super) fn scan(text: &str, syntax: Syntax) -> Vec<Line> {
    match syntax {
        Syntax::Markdown => markdown(text),
        Syntax::Html => html(text),
    }
}

/// Index of the line with the offset `at`.
pub(super) fn index_of(lines: &[Line], at: usize) -> usize {
    // the last line runs to the end of the text, so past all the others it's the one
    lines
        .partition_point(|line| line.next <= at)
        .min(lines.len() - 1)
}

/// Indexes of the lines the selection touches. A selection that ends at the very start of
/// a line doesn't touch that line.
pub(super) fn touched(lines: &[Line], selection: &Range<usize>) -> Range<usize> {
    let first = index_of(lines, selection.start);
    let mut last = index_of(lines, selection.end);
    if last > first && selection.end == lines[last].start {
        last -= 1;
    }
    first..last + 1
}

/// The lines as `(start, end, next)`; `\r` before `\n` belongs to the line break.
fn split(text: &str) -> Vec<(usize, usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0;
    while let Some(found) = text[start..].find('\n') {
        let newline = start + found;
        let end = match newline > start && text.as_bytes()[newline - 1] == b'\r' {
            true => newline - 1,
            false => newline,
        };
        lines.push((start, end, newline + 1));
        start = newline + 1;
    }
    lines.push((start, text.len(), text.len()));
    lines
}

// --- Markdown ----------------------------------------------------------------------------------

/// What the previous lines left open.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    None,
    Paragraph,
    /// Code between fences: the fence character and length.
    Fence(char, usize),
    /// Raw HTML.
    Html(HtmlEnd),
    /// A GFM table, its rows going on to an empty line.
    Table,
    /// A table whose rows all start with `|` (`table_spans`), ending at this offset.
    PipeTable(usize),
}

fn markdown(text: &str) -> Vec<Line> {
    let raw = split(text);
    let pipe_tables = table_spans::blocks(text);
    let mut lines = Vec::with_capacity(raw.len());
    let mut state = State::None;

    for (index, &(start, end, next)) in raw.iter().enumerate() {
        if matches!(state, State::PipeTable(table_end) if start >= table_end) {
            state = State::None;
        }
        let line = &text[start..end];
        let rest = line.trim_start_matches([' ', '\t']);
        let mut lead = start + (line.len() - rest.len());
        let indent = indent_columns(line);
        let blank = rest.trim_end().is_empty();

        let kind = match state {
            State::Fence(fence, length) => {
                if indent <= 3 && closes_fence(rest, fence, length) {
                    state = State::None;
                }
                Kind::Code
            }
            State::Html(HtmlEnd::Tag(closing)) => {
                if contains_ignore_case(line, closing) {
                    state = State::None;
                }
                Kind::Html
            }
            State::Html(HtmlEnd::Figure) if !blank => {
                match contains_ignore_case(line, FIGURE_END) {
                    true => close_figure(text, start, end, &mut lead, &mut state),
                    false => Kind::Html,
                }
            }
            State::Html(HtmlEnd::Blank) if !blank => Kind::Html,
            State::Table | State::PipeTable(_) if !blank => Kind::TableRow,
            _ if blank => {
                state = State::None;
                Kind::Blank
            }
            _ => {
                let in_paragraph = state == State::Paragraph;
                if indent >= 4 {
                    // code with an indent doesn't break a paragraph
                    match in_paragraph {
                        true => Kind::Text,
                        false => Kind::Code,
                    }
                } else if let Some((fence, length)) = opens_fence(rest) {
                    state = State::Fence(fence, length);
                    Kind::Code
                } else if let Some(html_end) = html_block_start(rest, in_paragraph) {
                    match html_end {
                        // `<pre>…</pre>` on one line
                        HtmlEnd::Tag(closing) if contains_ignore_case(&rest[1..], closing) => {
                            state = State::None;
                            Kind::Html
                        }
                        // a whole figure on one line
                        HtmlEnd::Figure if contains_ignore_case(&rest[1..], FIGURE_END) => {
                            close_figure(text, start, end, &mut lead, &mut state)
                        }
                        _ => {
                            state = State::Html(html_end);
                            Kind::Html
                        }
                    }
                } else if (in_paragraph && is_setext_underline(rest)) || is_thematic_break(rest) {
                    state = State::None;
                    Kind::Rule
                } else if let Some(table) = pipe_tables.iter().find(|table| table.start == start) {
                    // its header may have more rows than one, all above the delimiter row
                    state = State::PipeTable(table.end);
                    Kind::TableRow
                } else if line.contains('|')
                    && raw
                        .get(index + 1)
                        .is_some_and(|&(start, end, _)| is_delimiter_row(&text[start..end]))
                {
                    state = State::Table;
                    Kind::TableRow
                } else {
                    state = match atx_heading(strip_containers(rest)) {
                        Some(_) => State::None,
                        None => State::Paragraph,
                    };
                    Kind::Text
                }
            }
        };

        let (body, content_start, content_end) = match kind {
            Kind::Text => {
                // past `</figure>` when the text goes on right after it
                let rest = &text[lead..end];
                let body = lead + (rest.len() - strip_containers(rest).len());
                let inner = &text[body..end];
                match atx_heading(inner) {
                    Some(range) => (body, body + range.start, body + range.end),
                    None => (body, body, body + inner.trim_end().len()),
                }
            }
            Kind::TableRow => (lead, lead, lead + rest.trim_end().len()),
            _ => (lead, lead, end),
        };

        lines.push(Line {
            start,
            end,
            next,
            kind,
            body,
            content_start,
            content_end,
        });
    }
    lines
}

/// Indentation in columns — a tab goes to the next multiple of four.
pub(super) fn indent_columns(line: &str) -> usize {
    let mut columns = 0;
    for byte in line.bytes() {
        match byte {
            b' ' => columns += 1,
            b'\t' => columns += 4 - columns % 4,
            _ => break,
        }
    }
    columns
}

/// A fence opening code: three or more ``` or ~~~ — the character and the length.
fn opens_fence(content: &str) -> Option<(char, usize)> {
    let fence = content.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let length = content.chars().take_while(|c| *c == fence).count();
    // after ``` the info string may not have a backtick
    let info = &content[length..];
    (length >= 3 && !(fence == '`' && info.contains('`'))).then_some((fence, length))
}

fn closes_fence(content: &str, fence: char, length: usize) -> bool {
    let run = content.chars().take_while(|c| *c == fence).count();
    run >= length && content[run..].trim().is_empty()
}

/// A heading `#` to `######`: the range of its text in the line, without the `#`s on both sides.
pub(super) fn atx_heading(content: &str) -> Option<Range<usize>> {
    let hashes = content.bytes().take_while(|byte| *byte == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &content[hashes..];
    if !(rest.is_empty() || rest.starts_with([' ', '\t'])) {
        return None;
    }
    let start = hashes + (rest.len() - rest.trim_start_matches([' ', '\t']).len());
    let mut end = content.trim_end_matches([' ', '\t']).len().max(start);
    // `## Heading ##` — closing `#`s after a space aren't text
    let text = &content[start..end];
    let without = text.trim_end_matches('#');
    if without.len() < text.len() && (without.is_empty() || without.ends_with([' ', '\t'])) {
        end = start + without.trim_end_matches([' ', '\t']).len();
    }
    Some(start..end)
}

pub(super) fn is_setext_underline(content: &str) -> bool {
    let line = content.trim_end();
    !line.is_empty() && (line.bytes().all(|b| b == b'=') || line.bytes().all(|b| b == b'-'))
}

/// `***`, `- - -`, `___` — a thematic break.
fn is_thematic_break(content: &str) -> bool {
    let Some(mark) = content
        .chars()
        .next()
        .filter(|c| matches!(c, '*' | '-' | '_'))
    else {
        return false;
    };
    let mut count = 0;
    for c in content.chars() {
        match c {
            c if c == mark => count += 1,
            ' ' | '\t' => {}
            _ => return false,
        }
    }
    count >= 3
}

/// `|---|:---:|` — the row under a table's header.
pub(super) fn is_delimiter_row(line: &str) -> bool {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    !line.is_empty()
        && line.split('|').all(|cell| {
            let cell = cell.trim();
            let cell = cell.strip_prefix(':').unwrap_or(cell);
            let cell = cell.strip_suffix(':').unwrap_or(cell);
            !cell.is_empty() && cell.bytes().all(|byte| byte == b'-')
        })
}

/// The length of a quote (`>`) or list (`-`, `1.`) marker at the start of the line.
fn container_marker(content: &str) -> Option<usize> {
    if content.starts_with('>') {
        return Some(1);
    }
    let after_marker = |rest: &str| rest.is_empty() || rest.starts_with([' ', '\t']);
    if let Some(rest) = content.strip_prefix(['-', '*', '+']) {
        return after_marker(rest).then_some(1);
    }
    let digits = content.bytes().take_while(u8::is_ascii_digit).count();
    let marked = (1..=9).contains(&digits)
        && content[digits..]
            .strip_prefix(['.', ')'])
            .is_some_and(after_marker);
    marked.then_some(digits + 1)
}

/// The line without quote and list markers at its start: `> - ## Title` → `## Title`.
fn strip_containers(mut content: &str) -> &str {
    while let Some(marker) = container_marker(content) {
        content = content[marker..].trim_start_matches([' ', '\t']);
    }
    content
}

/// Tags that start a raw HTML block (type 6 in CommonMark).
const HTML_BLOCK_TAGS: &[&str] = &[
    "address",
    "article",
    "aside",
    "base",
    "basefont",
    "blockquote",
    "body",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "frame",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "iframe",
    "legend",
    "li",
    "link",
    "main",
    "menu",
    "menuitem",
    "nav",
    "noframes",
    "ol",
    "optgroup",
    "option",
    "p",
    "param",
    "search",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "track",
    "ul",
];

/// How a raw HTML block ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HtmlEnd {
    /// With the line holding this closing tag (`</pre>`), empty lines or not.
    Tag(&'static str),
    /// At an empty line.
    Blank,
    /// At an empty line or with the line closing the figure, whichever comes first. CommonMark
    /// knows only the empty line, but then a line typed right under an image would be raw HTML
    /// too, with no paragraph and no Markdown — so the image ends its block (see the crate docs).
    Figure,
}

const FIGURE_END: &str = "</figure>";

/// The line closing a figure. When text goes on right after `</figure>`, that text is
/// a paragraph of its own, as a renderer should make it (see the crate docs): the line is text,
/// starting past the tag.
fn close_figure(text: &str, start: usize, end: usize, lead: &mut usize, state: &mut State) -> Kind {
    let line = &text[start..end];
    let closed = find_ignore_case(line, FIGURE_END).map_or(line.len(), |at| at + FIGURE_END.len());
    let rest = line[closed..].trim_start_matches([' ', '\t']);
    if rest.trim_end().is_empty() {
        *state = State::None;
        return Kind::Html;
    }
    *lead = end - rest.len();
    *state = match atx_heading(strip_containers(rest)) {
        Some(_) => State::None,
        None => State::Paragraph,
    };
    Kind::Text
}

/// Whether the line starts a raw HTML block — and if so, what ends it. `in_paragraph` — only
/// block tags break a paragraph.
fn html_block_start(content: &str, in_paragraph: bool) -> Option<HtmlEnd> {
    let rest = content.strip_prefix('<')?;
    if rest.starts_with("!--") {
        return Some(HtmlEnd::Tag("-->"));
    }
    let closing = rest.starts_with('/');
    let name_start = usize::from(closing);
    let name_len = rest[name_start..]
        .bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        .count();
    if name_len == 0 || !rest.as_bytes()[name_start].is_ascii_alphabetic() {
        return None;
    }
    let name = rest[name_start..name_start + name_len].to_ascii_lowercase();
    let after = &rest[name_start + name_len..];
    let ends_name =
        after.is_empty() || after.starts_with([' ', '\t', '>']) || after.starts_with("/>");

    if !closing && ends_name {
        // text in these stays as written up to the closing tag (type 1)
        match name.as_str() {
            "pre" => return Some(HtmlEnd::Tag("</pre>")),
            "script" => return Some(HtmlEnd::Tag("</script>")),
            "style" => return Some(HtmlEnd::Tag("</style>")),
            "textarea" => return Some(HtmlEnd::Tag("</textarea>")),
            "figure" => return Some(HtmlEnd::Figure),
            _ => {}
        }
    }
    if ends_name && HTML_BLOCK_TAGS.contains(&name.as_str()) {
        return Some(HtmlEnd::Blank);
    }
    // any other tag — alone on its line, and not inside a paragraph (type 7)
    if in_paragraph {
        return None;
    }
    let tag_end = tag_length(content)?;
    content[tag_end..]
        .trim()
        .is_empty()
        .then_some(HtmlEnd::Blank)
}

// --- HTML ----------------------------------------------------------------------------------------

/// Tags around a line of text in HTML — a heading's `<h2>`, a paragraph's `<p>`, a cell's `<td>`.
const LINE_BLOCK_TAGS: &[&str] = &[
    "p",
    "li",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "blockquote",
    "div",
    "td",
    "th",
    "dd",
    "dt",
    "figcaption",
    "center",
];

fn html(text: &str) -> Vec<Line> {
    let verbatim = verbatim_ranges(text);
    let overlaps =
        |range: &Range<usize>, start: usize, end: usize| range.start < end && start < range.end;
    // tables written as in Markdown, outside `<pre>` and the like
    let pipe_tables: Vec<Range<usize>> = table_spans::blocks(text)
        .into_iter()
        .filter(|table| {
            !verbatim
                .iter()
                .any(|range| overlaps(range, table.start, table.end))
        })
        .collect();
    split(text)
        .into_iter()
        .map(|(start, end, next)| {
            let line = &text[start..end];
            let rest = line.trim_start_matches([' ', '\t']);
            let lead = start + (line.len() - rest.len());
            let kind = if rest.trim_end().is_empty() {
                Kind::Blank
            } else if verbatim.iter().any(|range| overlaps(range, start, end)) {
                Kind::Code
            } else if pipe_tables
                .iter()
                .any(|table| table.start <= start && end <= table.end)
            {
                Kind::TableRow
            } else {
                Kind::Text
            };

            let (mut content_start, mut content_end) = (lead, lead + rest.trim_end().len());
            if kind == Kind::Text {
                // block tags at the start and at the end of the line aren't its text
                while let Some(length) = tag_length(&text[content_start..content_end])
                    .filter(|_| is_line_block_tag(&text[content_start..content_end], false))
                {
                    content_start += length;
                    content_start += text[content_start..content_end].len()
                        - text[content_start..content_end].trim_start().len();
                }
                while let Some(open) = text[content_start..content_end].rfind("</") {
                    let tail = &text[content_start + open..content_end];
                    if tag_length(tail) != Some(tail.len()) || !is_line_block_tag(tail, true) {
                        break;
                    }
                    content_end = content_start + open;
                    content_end -= text[content_start..content_end].len()
                        - text[content_start..content_end].trim_end().len();
                }
            }

            Line {
                start,
                end,
                next,
                kind,
                body: lead,
                content_start,
                content_end: content_end.max(content_start),
            }
        })
        .collect()
}

fn is_line_block_tag(tag: &str, closing: bool) -> bool {
    let name = match closing {
        true => tag.strip_prefix("</"),
        false => tag.strip_prefix('<'),
    };
    name.is_some_and(|name| {
        let length = name
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric())
            .count();
        LINE_BLOCK_TAGS.contains(&name[..length].to_ascii_lowercase().as_str())
    })
}

/// Where HTML keeps the text as written: `<pre>`, `<script>`, `<style>`, `<textarea>`
/// and comments.
fn verbatim_ranges(text: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut index = 0;
    while let Some(found) = text[index..].find('<') {
        let at = index + found;
        let rest = &text[at..];
        if rest.starts_with("<!--") {
            let end = rest.find("-->").map_or(text.len(), |end| at + end + 3);
            ranges.push(at..end);
            index = end;
            continue;
        }
        let Some(length) = tag_length(rest) else {
            index = at + 1;
            continue;
        };
        let name = tag_name(rest);
        if matches!(name.as_str(), "pre" | "script" | "style" | "textarea") {
            let closing = format!("</{name}");
            let end = find_ignore_case(&text[at + length..], &closing)
                .map(|close| at + length + close)
                .and_then(|close| text[close..].find('>').map(|end| close + end + 1))
                .unwrap_or(text.len());
            ranges.push(at..end);
            index = end;
            continue;
        }
        index = at + length;
    }
    ranges
}

// --- tags -----------------------------------------------------------------------------------------

/// The name of an opening tag at the start of the text, in lowercase; empty when it isn't one.
pub(super) fn tag_name(text: &str) -> String {
    text.strip_prefix('<')
        .map(|rest| {
            rest.bytes()
                .take_while(u8::is_ascii_alphanumeric)
                .map(|byte| char::from(byte.to_ascii_lowercase()))
                .collect()
        })
        .unwrap_or_default()
}

/// The length of an HTML tag (`<a href="…">`, `</a>`, `<!-- … -->`) or a Markdown autolink
/// (`<https://…>`) at the start of the text, `>` included. `None` — not a tag, e.g. "a < b".
pub(super) fn tag_length(text: &str) -> Option<usize> {
    let rest = text.strip_prefix('<')?;
    let first = rest.chars().next()?;
    if !(first.is_ascii_alphabetic() || matches!(first, '/' | '!' | '?')) {
        return None;
    }
    if rest.starts_with("!--") {
        return rest.find("-->").map(|end| 1 + end + 3);
    }
    // `>` in a quoted attribute doesn't end the tag
    let mut quote = None;
    for (index, c) in rest.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(open), c) if c == open => quote = None,
            (None, '>') => return Some(1 + index + 1),
            // another `<` before `>` — it wasn't a tag
            (None, '<') => return None,
            _ => {}
        }
    }
    None
}

pub(super) fn find_ignore_case(haystack: &str, needle: &str) -> Option<usize> {
    let needle = needle.as_bytes();
    haystack
        .as_bytes()
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle))
}

fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    find_ignore_case(haystack, needle).is_some()
}

pub(super) fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len()
        && text.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

pub(super) fn ends_with_ignore_case(text: &str, suffix: &str) -> bool {
    text.len() >= suffix.len()
        && text.as_bytes()[text.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
}
