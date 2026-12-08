//! Quotation marks — „…” around the selection, and »…« inside a quotation. One button does
//! both: it counts the quotations open in the paragraph before the selection. Another pair of
//! marks, chosen by the button, goes round the selection as it is ([`wrap`]).

use std::ops::Range;

use super::{
    Edit, Problem, Quotes, Syntax,
    lines::{self, Kind},
};

pub(super) fn quote(
    quotes: &Quotes,
    syntax: Syntax,
    text: &str,
    selection: Range<usize>,
) -> Result<Edit, Problem> {
    let lines = lines::scan(text, syntax);
    let touched = lines::touched(&lines, &selection);
    in_one_paragraph(&lines[touched.clone()])?;

    // a second click takes the marks away — and the inner marks inside become outer ones again
    if let Some(edit) = unwrap(quotes.outer, Some(quotes), text, &selection)
        .or_else(|| unwrap(quotes.inner, None, text, &selection))
    {
        return Ok(edit);
    }

    // the paragraph starts after the last empty line before the selection
    let first = (0..touched.start)
        .rev()
        .find(|index| lines[*index].kind == Kind::Blank)
        .map_or(0, |index| index + 1);
    let before = &text[lines[first].start..selection.start];
    let selected = &text[selection.clone()];
    let ((open, close), inside) = match depth(before, quotes) {
        // a quotation inside the selection becomes one inside a quotation
        0 => (
            quotes.outer,
            swap_pairs(selected, quotes.outer, quotes.inner, quotes.outer_alt_close),
        ),
        _ => (quotes.inner, selected.to_string()),
    };
    let start = selection.start + open.len_utf8();
    Ok(Edit {
        range: selection,
        select: start..start + inside.len(),
        insert: format!("{open}{inside}{close}"),
    })
}

/// `marks` round the selection — or taken away when they're there already, as by [`quote`].
/// Without nesting: the marks are the ones of the button.
pub(super) fn wrap(
    marks: (char, char),
    syntax: Syntax,
    text: &str,
    selection: Range<usize>,
) -> Result<Edit, Problem> {
    let lines = lines::scan(text, syntax);
    in_one_paragraph(&lines[lines::touched(&lines, &selection)])?;
    if let Some(edit) = unwrap(marks, None, text, &selection) {
        return Ok(edit);
    }
    let (open, close) = marks;
    let selected = &text[selection.clone()];
    let start = selection.start + open.len_utf8();
    Ok(Edit {
        range: selection,
        select: start..start + selected.len(),
        insert: format!("{open}{selected}{close}"),
    })
}

/// Marks go round text within one paragraph, and not in code.
fn in_one_paragraph(touched: &[lines::Line]) -> Result<(), Problem> {
    if touched.iter().any(|line| line.kind == Kind::Code) {
        return Err(Problem::InCode);
    }
    if touched.len() > 1 && touched.iter().any(|line| line.kind == Kind::Blank) {
        return Err(Problem::SeveralParagraphs);
    }
    Ok(())
}

/// `marks` right around the selection or at its edges, taken away. `unnest` — the inner marks
/// inside become the outer ones of these quotes.
fn unwrap(
    (open, close): (char, char),
    unnest: Option<&Quotes>,
    text: &str,
    selection: &Range<usize>,
) -> Option<Edit> {
    let selected = &text[selection.clone()];
    let (whole, inner) =
        if text[..selection.start].ends_with(open) && text[selection.end..].starts_with(close) {
            (
                selection.start - open.len_utf8()..selection.end + close.len_utf8(),
                selection.clone(),
            )
        } else if selected.len() >= open.len_utf8() + close.len_utf8()
            && selected.starts_with(open)
            && selected.ends_with(close)
        {
            (
                selection.clone(),
                selection.start + open.len_utf8()..selection.end - close.len_utf8(),
            )
        } else {
            return None;
        };
    let inside = match unnest {
        Some(quotes) => swap_pairs(&text[inner], quotes.inner, quotes.outer, None),
        None => text[inner].to_string(),
    };
    let start = whole.start;
    Some(Edit {
        range: whole,
        select: start..start + inside.len(),
        insert: inside,
    })
}

/// How many quotations are open at the end of `before`.
fn depth(before: &str, quotes: &Quotes) -> usize {
    before.chars().fold(0, |depth, c| {
        if c == quotes.outer.0 {
            depth + 1
        } else if c == quotes.outer.1 || Some(c) == quotes.outer_alt_close {
            depth.saturating_sub(1)
        } else {
            depth
        }
    })
}

/// Pairs of `from` marks in `text` as `to` marks; a mark without its pair stays.
fn swap_pairs(text: &str, from: (char, char), to: (char, char), alt_close: Option<char>) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    let mut open = Vec::new();
    for index in 0..chars.len() {
        let c = chars[index];
        if c == from.0 {
            open.push(index);
        } else if (c == from.1 || Some(c) == alt_close)
            && let Some(start) = open.pop()
        {
            chars[start] = to.0;
            chars[index] = to.1;
        }
    }
    chars.into_iter().collect()
}
