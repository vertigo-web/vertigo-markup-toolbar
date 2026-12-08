//! The browser side of a `<textarea>`: its text and selection, and changes made the way typing
//! makes them — one step of undo, an `input` event, the selection and the scroll position kept.
//!
//! The browser counts positions in UTF-16 units and Rust in bytes; the functions here take and
//! give bytes.

use std::ops::Range;

use vertigo::{DomElementRef, JsJson, get_driver};

/// The text of the field and its selection.
pub fn read(field: &DomElementRef) -> (String, Range<usize>) {
    let text = match field.dom_access().get("value").fetch() {
        JsJson::String(text) => text,
        _ => String::new(),
    };
    let position = |name: &str| match field.dom_access().get(name).fetch() {
        JsJson::Number(number) => byte_index(&text, number.0 as usize),
        _ => 0,
    };
    let (start, end) = (position("selectionStart"), position("selectionEnd"));
    (text, start.min(end)..start.max(end))
}

/// The field's `maxlength`, in UTF-16 units like the browser counts it — `None` without one.
pub fn max_length(field: &DomElementRef) -> Option<usize> {
    match field.dom_access().get("maxLength").fetch() {
        JsJson::Number(number) if number.0 >= 0.0 => Some(number.0 as usize),
        _ => None,
    }
}

/// `with` in place of `range` of the field's `text`, through `document.execCommand`: Ctrl+Z
/// takes it back and the field gets an `input` event. A browser without the command gets the
/// new text without undo and without the event. Afterwards `select` — in the new text — is
/// selected, or with `None` the caret goes back where it was. Gives the field's new text.
pub fn replace(
    field: &DomElementRef,
    text: &str,
    range: Range<usize>,
    with: &str,
    select: Option<Range<usize>>,
) -> String {
    let caret = field.dom_access().get("selectionStart").fetch();
    let scroll = field.dom_access().get("scrollTop").fetch();
    let from = utf16_len(&text[..range.start]);
    let to = utf16_len(&text[..range.end]);

    // the toolbar stands right by the field, so the page doesn't need to scroll to it
    let no_scroll = JsJson::from(vec![("preventScroll", JsJson::True)]);
    field.dom_access().call("focus", vec![no_scroll]).exec();
    field
        .dom_access()
        .call("setSelectionRange", vec![from.into(), to.into()])
        .exec();
    // `insertText` with nothing to insert doesn't delete everywhere — `delete` does
    let command = match with.is_empty() {
        true => vec!["delete".into()],
        false => vec!["insertText".into(), false.into(), with.into()],
    };
    let done = get_driver()
        .dom_access()
        .root("document")
        .call("execCommand", command)
        .fetch();
    if done != JsJson::True {
        field
            .dom_access()
            .call(
                "setRangeText",
                vec![with.into(), from.into(), to.into(), "end".into()],
            )
            .exec();
    }

    let new_text = [&text[..range.start], with, &text[range.end..]].concat();
    let (selection_start, selection_end) = match select {
        Some(select) => (
            utf16_len(&new_text[..select.start]).into(),
            utf16_len(&new_text[..select.end]).into(),
        ),
        None => (caret.clone(), caret),
    };
    field
        .dom_access()
        .call("setSelectionRange", vec![selection_start, selection_end])
        .exec();
    field.dom_access().set("scrollTop", scroll).exec();

    match field.dom_access().get("value").fetch() {
        JsJson::String(value) => value,
        _ => new_text,
    }
}

/// Selects `range` of the field's `text` and brings it into view: the field takes the focus
/// and scrolls to the selection, and the page scrolls to the field.
pub fn select(field: &DomElementRef, text: &str, range: Range<usize>) {
    let from = utf16_len(&text[..range.start]);
    let to = utf16_len(&text[..range.end]);
    // a browser scrolls a field to its selection when the field takes the focus, not when
    // the selection changes in a focused one — so the focus goes away for a moment
    field.dom_access().call("blur", vec![]).exec();
    field
        .dom_access()
        .call("setSelectionRange", vec![from.into(), to.into()])
        .exec();
    field.dom_access().call("focus", vec![]).exec();
}

/// A position in the text in bytes, from a position in the field in UTF-16 units.
pub fn byte_index(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    for (index, c) in text.char_indices() {
        if units >= utf16 {
            return index;
        }
        units += c.len_utf16();
    }
    text.len()
}

/// The length of the text in UTF-16 units.
pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// How long a beginning and an end the two texts share, on character boundaries — so that only
/// the changed middle needs replacing.
pub fn common_ends(old: &str, new: &str) -> (usize, usize) {
    let prefix = old
        .char_indices()
        .zip(new.chars())
        .find(|((_, a), b)| a != b)
        .map_or(old.len().min(new.len()), |((index, _), _)| index);
    let suffix = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    (prefix, suffix)
}

/// What one change made of a text: `old[start..old_end]` became `new[start..new_end]`, and the
/// rest stayed — so that what points into the old text can follow it into the new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub start: usize,
    pub old_end: usize,
    pub new_end: usize,
}

impl Change {
    /// The change from `old` to `new`, as small as the shared beginning and end make it.
    pub fn between(old: &str, new: &str) -> Self {
        let (prefix, suffix) = common_ends(old, new);
        Self {
            start: prefix,
            old_end: old.len() - suffix,
            new_end: new.len() - suffix,
        }
    }

    /// Where a part of the old text is in the new one. `None` when the change touches it — even
    /// only at its edge, as a letter typed right after a word makes another word of it.
    pub fn follow(&self, range: Range<usize>) -> Option<Range<usize>> {
        if range.end < self.start {
            return Some(range);
        }
        if range.start > self.old_end {
            let moved = |at: usize| at - self.old_end + self.new_end;
            return Some(moved(range.start)..moved(range.end));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_follow_the_change() {
        let old = "Ala ma kota i psa.";
        // „kota” → „kotka”: the part before stays, the one after moves, the changed one goes
        let change = Change::between(old, "Ala ma kotka i psa.");
        assert_eq!(change.follow(0..3), Some(0..3));
        assert_eq!(change.follow(14..17), Some(15..18));
        assert_eq!(change.follow(7..11), None);
        // typed right at the end of a word: a different word now
        let change = Change::between(old, "Ala mam kota i psa.");
        assert_eq!(change.follow(4..6), None);
        assert_eq!(change.follow(0..3), Some(0..3));
        // a part deleted from the middle
        let change = Change::between(old, "Ala ma i psa.");
        assert_eq!(change.follow(14..17), Some(9..12));
        assert_eq!(change.follow(7..11), None);
        // nothing changed
        assert_eq!(Change::between(old, old).follow(7..11), Some(7..11));
    }

    #[test]
    fn positions_in_utf16() {
        let text = "aż 😀 b";
        assert_eq!(byte_index(text, 0), 0);
        assert_eq!(byte_index(text, 2), 3);
        // an emoji takes two UTF-16 units
        assert_eq!(byte_index(text, 5), 8);
        assert_eq!(byte_index(text, 99), text.len());
        assert_eq!(utf16_len(text), 7);
    }

    #[test]
    fn changed_middle() {
        assert_eq!(common_ends("ab ćd ef", "ab ĆD ef"), (3, 3));
        assert_eq!(common_ends("abc", "abc"), (3, 0));
        // ß → SS makes the text longer
        assert_eq!(common_ends("x ß y", "x SS y"), (2, 2));
    }
}
