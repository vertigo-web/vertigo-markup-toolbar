//! Replacements made while typing ([`super::typed`]): a word standing alone gives way to
//! another when a space follows it, like `--` becoming a dash in a word processor. In code
//! — a code block, a code span, `<code>` — the text stays as it is written, and table rows
//! too, where `--` may belong to the delimiter row.

use super::{
    Edit, Syntax,
    lines::{self, Kind},
};

/// The space typed at `caret` after a word from `replacements`: the word and the space give
/// way to its replacement and the space, the caret after them.
pub(super) fn replacement(
    replacements: &[(String, String)],
    syntax: Syntax,
    text: &str,
    caret: usize,
) -> Option<Edit> {
    if replacements.is_empty() {
        return None;
    }
    let lines = lines::scan(text, syntax);
    let line = &lines[lines::index_of(&lines, caret)];
    if matches!(line.kind, Kind::Code | Kind::TableRow) {
        return None;
    }
    let before = &text[line.start..caret];
    if in_code_span(before, syntax) {
        return None;
    }
    replacements.iter().find_map(|(from, to)| {
        let rest = before.strip_suffix(from.as_str())?;
        if !rest.chars().next_back().is_none_or(char::is_whitespace) {
            return None;
        }
        let start = caret - from.len();
        let insert = format!("{to} ");
        let after = start + insert.len();
        Some(Edit {
            range: start..caret,
            insert,
            select: after..after,
        })
    })
}

/// Whether the end of `before` — the line up to the caret — is inside inline code.
fn in_code_span(before: &str, syntax: Syntax) -> bool {
    match syntax {
        // a code span opened by a run of backticks that no run of the same length closed yet
        Syntax::Markdown => {
            let mut open: Option<usize> = None;
            let mut chars = before.chars().peekable();
            while let Some(c) = chars.next() {
                if c != '`' {
                    continue;
                }
                let mut run = 1;
                while chars.next_if_eq(&'`').is_some() {
                    run += 1;
                }
                open = match open {
                    Some(length) if length == run => None,
                    Some(length) => Some(length),
                    None => Some(run),
                };
            }
            open.is_some()
        }
        Syntax::Html => {
            let lower = before.to_ascii_lowercase();
            lower
                .rfind("<code")
                .is_some_and(|opened| lower.rfind("</code").is_none_or(|closed| closed < opened))
        }
    }
}
