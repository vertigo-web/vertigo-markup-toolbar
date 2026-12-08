//! Bold, italic, strikethrough, underline and colour: markers around the selected text of every
//! line, which a second click takes away.

use std::ops::Range;

use super::{
    Color, Edit, Problem, Syntax,
    lines::{self, Kind, Line, ends_with_ignore_case, starts_with_ignore_case, tag_length},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mark {
    Bold,
    Italic,
    Strikethrough,
    Underline,
}

impl Mark {
    /// The Markdown delimiter — Markdown has none for underline.
    fn delimiter(self) -> Option<&'static str> {
        match self {
            Self::Bold => Some("**"),
            Self::Italic => Some("*"),
            Self::Strikethrough => Some("~~"),
            Self::Underline => None,
        }
    }

    /// The HTML tag, also in Markdown where a delimiter wouldn't work.
    fn tag(self) -> &'static str {
        match self {
            Self::Bold => "strong",
            Self::Italic => "em",
            Self::Strikethrough => "del",
            Self::Underline => "u",
        }
    }

    /// Tags meaning the same, which a second click takes away too.
    fn other_tags(self) -> &'static [&'static str] {
        match self {
            Self::Bold => &["b"],
            Self::Italic => &["i"],
            Self::Strikethrough => &["s", "strike"],
            Self::Underline => &[],
        }
    }
}

/// A piece of an edit: `range` of the old text becomes `insert`, of which `inner` ends up
/// selected.
pub(super) struct Change {
    pub range: Range<usize>,
    pub insert: String,
    pub inner: Range<usize>,
}

impl Change {
    /// The text stays as it is.
    fn keep(text: &str, range: Range<usize>) -> Self {
        let insert = text[range.clone()].to_string();
        Self {
            inner: 0..insert.len(),
            range,
            insert,
        }
    }

    fn wrap(text: &str, range: Range<usize>, open: &str, close: &str) -> Self {
        let inner = open.len()..open.len() + range.len();
        Self {
            insert: format!("{open}{}{close}", &text[range.clone()]),
            range,
            inner,
        }
    }

    /// The markers at `open` and `close` taken away from what's between them.
    fn unwrap(text: &str, open: Range<usize>, close: Range<usize>) -> Self {
        let insert = text[open.end..close.start].to_string();
        Self {
            range: open.start..close.end,
            inner: 0..insert.len(),
            insert,
        }
    }
}

/// One edit made of changes in the order of the text; what's between them stays, and the
/// selection runs from the first change's inner text to the last one's.
pub(super) fn combine(text: &str, changes: Vec<Change>) -> Edit {
    let start = changes.first().map_or(0, |change| change.range.start);
    let end = changes.last().map_or(start, |change| change.range.end);
    let mut insert = String::new();
    let mut copied = start;
    let mut select: Option<Range<usize>> = None;
    for change in changes {
        insert.push_str(&text[copied..change.range.start]);
        let base = start + insert.len();
        let inner = base + change.inner.start..base + change.inner.end;
        select = Some(match select {
            None => inner,
            Some(first) => first.start..inner.end,
        });
        insert.push_str(&change.insert);
        copied = change.range.end;
    }
    Edit {
        range: start..end,
        insert,
        select: select.unwrap_or(start..start),
    }
}

/// Bold, italic, strikethrough or underline on the selection — or off, when all of it has
/// the mark already.
pub(super) fn toggle(
    mark: Mark,
    syntax: Syntax,
    text: &str,
    selection: Range<usize>,
) -> Result<Edit, Problem> {
    let lines = lines::scan(text, syntax);
    if selection.is_empty() {
        return pair_at_caret(mark, syntax, text, &lines, selection.start);
    }

    let segments = segments(text, &lines, &selection)?;
    let marked: Vec<Option<Marked>> = segments
        .iter()
        .map(|segment| find_marked(mark, syntax, text, segment))
        .collect();
    let all_marked = marked.iter().all(Option::is_some);
    let changes = segments
        .into_iter()
        .zip(marked)
        .map(|(segment, marked)| match (marked, all_marked) {
            (Some(marked), true) => Change::unwrap(text, marked.open, marked.close),
            (Some(_), false) => Change::keep(text, segment),
            (None, _) => {
                let (open, close) = markers(mark, syntax, text, &segment);
                Change::wrap(text, segment, &open, &close)
            }
        })
        .collect();
    Ok(combine(text, changes))
}

/// Without a selection: the markers with the caret between them, to type into — or, when the
/// caret stands in such an empty pair already, the pair goes away.
fn pair_at_caret(
    mark: Mark,
    syntax: Syntax,
    text: &str,
    lines: &[Line],
    at: usize,
) -> Result<Edit, Problem> {
    match lines[lines::index_of(lines, at)].kind {
        Kind::Code => return Err(Problem::InCode),
        Kind::Html => return Err(Problem::InHtml),
        _ => {}
    }
    let (open, close, empty_pair) = match (syntax, mark.delimiter()) {
        (Syntax::Markdown, Some(delimiter)) => {
            let c = delimiter.as_bytes()[0];
            let empty = run_back(text, at, c) == delimiter.len()
                && run_forward(text, at, c) == delimiter.len();
            (delimiter.to_string(), delimiter.to_string(), empty)
        }
        _ => {
            let (open, close) = (format!("<{}>", mark.tag()), format!("</{}>", mark.tag()));
            let empty = text[..at].ends_with(&open) && text[at..].starts_with(&close);
            (open, close, empty)
        }
    };
    if empty_pair {
        let start = at - open.len();
        return Ok(Edit {
            range: start..at + close.len(),
            insert: String::new(),
            select: start..start,
        });
    }
    let caret = at + open.len();
    Ok(Edit {
        range: at..at,
        insert: format!("{open}{close}"),
        select: caret..caret,
    })
}

/// The selected text of every line the selection touches: without the line's block markers
/// (`> `, `- `, `## `, `<p>`), with spaces left outside — `** x**` is no emphasis — and without
/// code, raw HTML blocks and the borders of table cells.
fn segments(
    text: &str,
    lines: &[Line],
    selection: &Range<usize>,
) -> Result<Vec<Range<usize>>, Problem> {
    let mut segments = Vec::new();
    let (mut code, mut html) = (false, false);
    for line in &lines[lines::touched(lines, selection)] {
        match line.kind {
            Kind::Code => {
                code = true;
                continue;
            }
            Kind::Html => {
                html = true;
                continue;
            }
            Kind::Text | Kind::TableRow => {}
            _ => continue,
        }
        let start = selection.start.max(line.content_start);
        let end = selection.end.min(line.content_end);
        if start >= end {
            continue;
        }
        let segment = outside_tags(text, line, trim(text, start..end));
        let cells = line.kind == Kind::TableRow
            && (text[segment.clone()].contains('|')
                || lines::is_delimiter_row(&text[line.start..line.end]));
        if !segment.is_empty() && !cells {
            segments.push(segment);
        }
    }
    match (segments.is_empty(), code, html) {
        (false, ..) => Ok(segments),
        (true, true, _) => Err(Problem::InCode),
        (true, false, true) => Err(Problem::InHtml),
        (true, false, false) => Err(Problem::NoSelection),
    }
}

/// The segment with its ends moved out of the tags they fall into — a marker inside
/// `<a href="…">` would break the tag.
fn outside_tags(text: &str, line: &Line, segment: Range<usize>) -> Range<usize> {
    let from = line.content_start.min(segment.start);
    let tag_around = |at: usize| {
        let open = from + text[from..at].rfind('<')?;
        let end = open + tag_length(&text[open..line.end])?;
        (end > at).then_some(open..end)
    };
    let start = tag_around(segment.start).map_or(segment.start, |tag| tag.start);
    let end = tag_around(segment.end).map_or(segment.end, |tag| tag.end);
    start..end
}

/// The range without white space at its ends.
fn trim(text: &str, range: Range<usize>) -> Range<usize> {
    let part = &text[range.clone()];
    let start = range.start + (part.len() - part.trim_start().len());
    let end = range.end - (part.len() - part.trim_end().len());
    start..end.max(start)
}

/// Markers of a mark found around a segment or at its edges.
struct Marked {
    open: Range<usize>,
    close: Range<usize>,
}

fn find_marked(mark: Mark, syntax: Syntax, text: &str, segment: &Range<usize>) -> Option<Marked> {
    if syntax == Syntax::Markdown
        && let Some(delimiter) = mark.delimiter()
        && let Some(marked) = delimited(delimiter, text, segment)
    {
        return Some(marked);
    }
    std::iter::once(mark.tag())
        .chain(mark.other_tags().iter().copied())
        .find_map(|tag| tagged(tag, text, segment))
}

/// `**…**`, `*…*` or `~~…~~` right around the segment or at its edges.
fn delimited(delimiter: &str, text: &str, segment: &Range<usize>) -> Option<Marked> {
    let c = delimiter.as_bytes()[0];
    let wanted = delimiter.len();

    let before = run_back(text, segment.start, c);
    let after = run_forward(text, segment.end, c);
    if let Some(take) = matching(c, wanted, before, after) {
        return Some(Marked {
            open: segment.start - take..segment.start,
            close: segment.end..segment.end + take,
        });
    }

    let length = segment.len();
    let first = run_forward(text, segment.start, c).min(length);
    let last = run_back(text, segment.end, c).min(length);
    if first + last < length
        && let Some(take) = matching(c, wanted, first, last)
    {
        return Some(Marked {
            open: segment.start..segment.start + take,
            close: segment.end - take..segment.end,
        });
    }
    None
}

/// How many characters of the runs `before` and `after` the text to mark to take away, if they
/// mark it: an odd run of `*` is italic (also the one in `***`), two or more — bold; `~` and `~~`
/// both strike through, the same on both sides.
fn matching(c: u8, wanted: usize, before: usize, after: usize) -> Option<usize> {
    match (c, wanted) {
        (b'*', 1) => (before % 2 == 1 && after % 2 == 1).then_some(1),
        (b'*', _) => (before >= 2 && after >= 2).then_some(2),
        _ => {
            let take = before.min(2);
            (take > 0 && after.min(2) == take).then_some(take)
        }
    }
}

fn run_back(text: &str, at: usize, c: u8) -> usize {
    text.as_bytes()[..at]
        .iter()
        .rev()
        .take_while(|byte| **byte == c)
        .count()
}

fn run_forward(text: &str, at: usize, c: u8) -> usize {
    text.as_bytes()[at..]
        .iter()
        .take_while(|byte| **byte == c)
        .count()
}

/// `<tag>…</tag>` right around the segment or at its edges.
fn tagged(tag: &str, text: &str, segment: &Range<usize>) -> Option<Marked> {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    if ends_with_ignore_case(&text[..segment.start], &open)
        && starts_with_ignore_case(&text[segment.end..], &close)
    {
        return Some(Marked {
            open: segment.start - open.len()..segment.start,
            close: segment.end..segment.end + close.len(),
        });
    }
    let inside = &text[segment.clone()];
    (inside.len() >= open.len() + close.len()
        && starts_with_ignore_case(inside, &open)
        && ends_with_ignore_case(inside, &close))
    .then(|| Marked {
        open: segment.start..segment.start + open.len(),
        close: segment.end - close.len()..segment.end,
    })
}

/// The markers for a segment: Markdown's delimiter when it would work there, the HTML tag
/// otherwise.
fn markers(mark: Mark, syntax: Syntax, text: &str, segment: &Range<usize>) -> (String, String) {
    match mark.delimiter() {
        Some(delimiter) if syntax == Syntax::Markdown && flanks(text, segment) => {
            (delimiter.to_string(), delimiter.to_string())
        }
        _ => (format!("<{}>", mark.tag()), format!("</{}>", mark.tag())),
    }
}

/// Whether delimiters around the segment would open and close emphasis by CommonMark's flanking
/// rules: next to punctuation inside, a delimiter needs white space or punctuation outside —
/// `a**„b”**` isn't bold.
fn flanks(text: &str, segment: &Range<usize>) -> bool {
    let inside = &text[segment.clone()];
    let (Some(first), Some(last)) = (inside.chars().next(), inside.chars().next_back()) else {
        return false;
    };
    let free = |c: Option<char>| c.is_none_or(|c| c.is_whitespace() || is_punctuation(c));
    (!is_punctuation(first) || free(text[..segment.start].chars().next_back()))
        && (!is_punctuation(last) || free(text[segment.end..].chars().next()))
}

/// Punctuation the way CommonMark counts it, near enough: neither a letter, a digit nor space.
fn is_punctuation(c: char) -> bool {
    !c.is_alphanumeric() && !c.is_whitespace()
}

// --- colour ---------------------------------------------------------------------------------------

/// `<span style="color: #…">` around the selection of every line — another colour in place of
/// one there was, and `None` takes the colour away.
pub(super) fn color(
    color: Option<&Color>,
    syntax: Syntax,
    text: &str,
    selection: Range<usize>,
) -> Result<Edit, Problem> {
    if selection.is_empty() {
        return Err(Problem::NoSelection);
    }
    let lines = lines::scan(text, syntax);
    let mut changes = Vec::new();
    let mut changed = false;
    for segment in segments(text, &lines, &selection)? {
        // a whole link gets the colour inside, or the site's colour of links would win
        let segment = link_text(syntax, text, &segment).unwrap_or(segment);
        let change = match (color_span(text, &segment), color) {
            (Some(span), Some(color)) if span.color == color.as_str() => {
                Change::keep(text, segment)
            }
            (Some(span), Some(color)) => {
                let open = open_tag(color);
                let inner = &text[span.open.end..span.close.start];
                Change {
                    range: span.open.start..span.close.end,
                    inner: open.len()..open.len() + inner.len(),
                    insert: format!("{open}{inner}{SPAN_CLOSE}"),
                }
            }
            (Some(span), None) => Change::unwrap(text, span.open, span.close),
            (None, Some(color)) => Change::wrap(text, segment, &open_tag(color), SPAN_CLOSE),
            (None, None) => Change::keep(text, segment),
        };
        changed |= change.insert != text[change.range.clone()];
        changes.push(change);
    }
    match changed {
        true => Ok(combine(text, changes)),
        false => Err(Problem::NothingToChange),
    }
}

const SPAN_CLOSE: &str = "</span>";

fn open_tag(color: &Color) -> String {
    format!("<span style=\"color: {color}\">")
}

struct ColorSpan {
    open: Range<usize>,
    close: Range<usize>,
    color: String,
}

/// `<span style="color: …">` right around the segment or at its edges.
fn color_span(text: &str, segment: &Range<usize>) -> Option<ColorSpan> {
    if starts_with_ignore_case(&text[segment.end..], SPAN_CLOSE)
        && let Some(open_start) = text[..segment.start].rfind('<')
    {
        let tag = &text[open_start..segment.start];
        if tag_length(tag) == Some(tag.len())
            && let Some(color) = span_color(tag)
        {
            return Some(ColorSpan {
                open: open_start..segment.start,
                close: segment.end..segment.end + SPAN_CLOSE.len(),
                color,
            });
        }
    }
    let inside = &text[segment.clone()];
    let open = tag_length(inside)?;
    let color = span_color(&inside[..open])?;
    (inside.len() >= open + SPAN_CLOSE.len() && ends_with_ignore_case(inside, SPAN_CLOSE)).then(
        || ColorSpan {
            open: segment.start..segment.start + open,
            close: segment.end - SPAN_CLOSE.len()..segment.end,
            color,
        },
    )
}

/// The colour of a `<span style="color: #…">` tag — `None` for any other tag.
fn span_color(tag: &str) -> Option<String> {
    let value = tag
        .strip_prefix("<span style=\"color:")?
        .strip_suffix("\">")?
        .trim_start();
    if !value.starts_with('#') {
        return None;
    }
    Color::parse(value).map(|color| color.0)
}

/// The text of a link that is the whole segment: `[text](url)` or `<a href="…">text</a>`.
fn link_text(syntax: Syntax, text: &str, segment: &Range<usize>) -> Option<Range<usize>> {
    let inside = &text[segment.clone()];
    match syntax {
        Syntax::Markdown => {
            if !inside.starts_with('[') || !inside.ends_with(')') {
                return None;
            }
            let middle = inside.find("](")?;
            let url = &inside[middle + 2..inside.len() - 1];
            (middle > 1 && !url.contains([' ', '[', ']']))
                .then(|| segment.start + 1..segment.start + middle)
        }
        Syntax::Html => {
            if !starts_with_ignore_case(inside, "<a ") || !ends_with_ignore_case(inside, "</a>") {
                return None;
            }
            let open = tag_length(inside)?;
            (open + 4 < inside.len()).then(|| segment.start + open..segment.end - 4)
        }
    }
}
