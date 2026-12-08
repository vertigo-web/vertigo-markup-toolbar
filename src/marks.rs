//! Marks over parts of the text of a `<textarea>` — f. ex. what a spell checker found — drawn in
//! a layer over the field, which scrolls with the field's text.
//!
//! The layer holds a copy of the text, transparent, with the marked parts in `<mark>`s, which the
//! page's style underlines (`text-decoration`). It lies over the field and lets the pointer
//! through, so the field works as before — the caret, the selection, undo — and screen readers
//! skip it (`aria-hidden`).
//!
//! For the copy to break its lines where the field does, the layer needs the field's font, line
//! height, padding and border widths: the page's style gives them to the class of the layer,
//! best with the same rule as the field's. The rest comes from here: lines wrapped as in a field,
//! transparent border, background and text, and room for a scroll bar in both, which the field
//! takes once its text grows longer than it is (`scrollbar-gutter: stable`).
//!
//! The marks come in positions of the text they are drawn with. When the text changes, they have
//! to follow it — [`crate::textarea::Change`] moves them past the changed part and drops the ones
//! it touched.
//!
//! ```rust
//! use vertigo::{Value, dom_element};
//! use vertigo_markup_toolbar::marks::{self, Mark};
//!
//! let text = Value::new("Ala ma kotta.".to_string());
//! let found = Value::new(vec![Mark { range: 7..12, class: "typo".to_string(), id: 1 }]);
//! let field = dom_element! { <textarea>"Ala ma kotta."</textarea> }.on_input({
//!     let text = text.clone();
//!     move |new: String| text.set(new)
//! });
//! let marked = marks::marked(field, text.to_computed(), found.to_computed(), "layer");
//! ```

use std::ops::Range;

use vertigo::{
    Computed, DomElement, DomElementRef, DomNode, DomText, JsJson, ScrollEvent, Value, css, dom,
    dom_element,
};

/// The layer over the field, at the same place and size. Only what lets the field work and
/// keeps the copy transparent — the page gives the font, the padding and the border widths.
const LAYER_STYLE: &str = "position: absolute; inset: 0; overflow: hidden; pointer-events: none; \
     white-space: pre-wrap; overflow-wrap: break-word; scrollbar-gutter: stable; resize: none; \
     color: transparent; background: transparent; border-color: transparent;";

/// A `<mark>` is yellow with black text by default — here only its underline is to show.
const MARK_STYLE: &str = "color: transparent; background: none;";

/// A marked part of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    /// Where, in bytes of the text it's drawn with.
    pub range: Range<usize>,
    /// The class of its `<mark>`, f. ex. the kind of the mistake.
    pub class: String,
    /// Tells it apart: its `<mark>` has it in `data-mark`, where [`Layer::rect`] finds it.
    pub id: u64,
}

/// A field in a box, with the layer of marks over it.
pub struct Marked {
    /// The box — goes into the page in place of the field. It's the reference for
    /// [`Layer::rect`], so whatever is to show by a mark can go into it too, positioned
    /// absolutely.
    pub element: DomElement,
    pub layer: Layer,
}

/// The layer of marks of a field, to find where a mark is drawn.
#[derive(Clone)]
pub struct Layer(DomElementRef);

/// Where a mark is drawn, in CSS pixels from the top left corner of the box ([`Marked::element`]).
/// A mark broken across lines spans all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MarkRect {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
    /// Width of the box, to tell how much room there is to the right of the mark.
    pub box_width: f64,
}

/// `field` with the layer of `marks` over it. `text` is the field's text as it is now: the
/// layer copies it, so it has to follow the field, and `marks` with it. `class` — the class of
/// the layer, which the page gives the field's font, line height, padding and border widths.
pub fn marked(
    field: DomElement,
    text: Computed<String>,
    marks: Computed<Vec<Mark>>,
    class: &'static str,
) -> Marked {
    let scroll = Value::new((0.0, 0.0));
    let field = field.css(css! {"scrollbar-gutter: stable;"}).on_scroll({
        let scroll = scroll.clone();
        move |event: ScrollEvent| scroll.set((event.scroll_left, event.scroll_top))
    });
    // the copy moves the other way than the text scrolls, so the same parts are one over another
    let shift =
        scroll.map(|(left, top)| format!("transform: translate({}, {});", px(-left), px(-top)));
    let parts = Computed::from(move |context| parts(&text.get(context), &marks.get(context)));
    let copy = parts.render_value(|parts| {
        let nodes = parts.into_iter().map(|part| -> DomNode {
            match part {
                Part::Text(text) => DomText::new(text).into(),
                Part::Mark { text, class, id } => dom! {
                    <mark class={class} data-mark={id.to_string()} style={MARK_STYLE}>{text}</mark>
                },
            }
        });
        dom! { <span>{..nodes}</span> }
    });
    let layer = dom_element! {
        <div class={class} style={LAYER_STYLE} aria-hidden="true">
            <div style={shift}>{copy}</div>
        </div>
    };
    let layer_ref = layer.get_ref();
    // a grid makes the field a block, without the gap under an inline one, so the layer
    // (`inset: 0`) has the field's size
    let element = dom_element! {
        <div style="position: relative; display: grid;">
            {field}
            {layer}
        </div>
    };
    Marked {
        element,
        layer: Layer(layer_ref),
    }
}

impl Layer {
    /// Where the mark `id` is drawn — `None` when the layer doesn't draw it, f. ex. because it
    /// overlaps the one before.
    pub fn rect(&self, id: u64) -> Option<MarkRect> {
        let selector = JsJson::from(format!("mark[data-mark=\"{id}\"]"));
        // counted first: measuring a missing one would be an error in the browser's console
        let count = self
            .0
            .dom_access()
            .call("querySelectorAll", vec![selector.clone()])
            .get("length")
            .fetch();
        if !matches!(count, JsJson::Number(count) if count.0 > 0.0) {
            return None;
        }
        let mark = rect(
            self.0
                .dom_access()
                .call("querySelector", vec![selector])
                .call("getBoundingClientRect", vec![])
                .call("toJSON", vec![])
                .fetch(),
        )?;
        let layer = rect(
            self.0
                .dom_access()
                .call("getBoundingClientRect", vec![])
                .call("toJSON", vec![])
                .fetch(),
        )?;
        Some(MarkRect {
            left: mark.left - layer.left,
            right: mark.right - layer.left,
            top: mark.top - layer.top,
            bottom: mark.bottom - layer.top,
            box_width: layer.right - layer.left,
        })
    }
}

/// A `DOMRect` as `toJSON` gives it, in the page's coordinates.
fn rect(json: JsJson) -> Option<MarkRect> {
    let JsJson::Object(object) = json else {
        return None;
    };
    let number = |name: &str| match object.get(name) {
        Some(JsJson::Number(number)) => Some(number.0),
        _ => None,
    };
    Some(MarkRect {
        left: number("left")?,
        right: number("right")?,
        top: number("top")?,
        bottom: number("bottom")?,
        box_width: 0.0,
    })
}

/// CSS pixels to a hundredth, which a page zoomed in or out scrolls by. Without `f64`'s `Display`,
/// whose code is a few dozen kilobytes of wasm.
fn px(value: f64) -> String {
    let hundredths = (value * 100.0).round() as i64;
    let sign = if hundredths < 0 { "-" } else { "" };
    let hundredths = hundredths.unsigned_abs();
    format!("{sign}{}.{:02}px", hundredths / 100, hundredths % 100)
}

/// A piece of the copy of the text.
#[derive(Clone, Debug, PartialEq)]
enum Part {
    Text(String),
    Mark {
        text: String,
        class: String,
        id: u64,
    },
}

/// The text up to the end of the last mark, in pieces: the text between marks and the marks.
/// The rest of the text has nothing to show. A mark that overlaps the one before it, or that
/// doesn't fit the text, is left out.
fn parts(text: &str, marks: &[Mark]) -> Vec<Part> {
    let mut marks: Vec<&Mark> = marks
        .iter()
        .filter(|mark| mark.range.start < mark.range.end && text.get(mark.range.clone()).is_some())
        .collect();
    marks.sort_unstable_by_key(|mark| (mark.range.start, mark.range.end));

    let mut parts = Vec::new();
    let mut done = 0;
    for mark in marks {
        if mark.range.start < done {
            continue;
        }
        if mark.range.start > done {
            parts.push(Part::Text(text[done..mark.range.start].to_string()));
        }
        parts.push(Part::Mark {
            text: text[mark.range.clone()].to_string(),
            class: mark.class.clone(),
            id: mark.id,
        });
        done = mark.range.end;
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(range: Range<usize>, id: u64) -> Mark {
        Mark {
            range,
            class: "typo".to_string(),
            id,
        }
    }

    fn marked_text(id: u64, text: &str) -> Part {
        Part::Mark {
            text: text.to_string(),
            class: "typo".to_string(),
            id,
        }
    }

    #[test]
    fn text_between_marks_up_to_the_last_one() {
        let text = "Ala ma kotta i pssa.";
        assert_eq!(
            parts(text, &[mark(15..19, 2), mark(7..12, 1)]),
            [
                Part::Text("Ala ma ".to_string()),
                marked_text(1, "kotta"),
                Part::Text(" i ".to_string()),
                marked_text(2, "pssa"),
            ]
        );
        assert_eq!(parts(text, &[]), []);
    }

    #[test]
    fn marks_that_dont_fit_are_left_out() {
        let text = "Zażółć gęślą jaźń";
        assert_eq!(
            parts(
                text,
                &[
                    // in the middle of „ż”
                    mark(3..5, 1),
                    // past the end
                    mark(20..40, 2),
                    // empty
                    mark(0..0, 3),
                    mark(0..8, 4),
                    // overlaps the one before
                    mark(6..10, 5),
                ]
            ),
            [marked_text(4, "Zażół")]
        );
    }

    #[test]
    fn pixels_to_a_hundredth() {
        assert_eq!(px(0.0), "0.00px");
        assert_eq!(px(-120.5), "-120.50px");
        assert_eq!(px(33.333), "33.33px");
        assert_eq!(px(-0.004), "0.00px");
        assert_eq!(px(-0.25), "-0.25px");
    }

    #[test]
    fn rect_from_a_dom_rect() {
        let json = JsJson::Object(
            [
                ("left", 10.0),
                ("right", 50.0),
                ("top", 20.0),
                ("bottom", 41.0),
            ]
            .into_iter()
            .map(|(name, value)| (name.to_string(), JsJson::from(value)))
            .collect(),
        );
        assert_eq!(
            rect(json),
            Some(MarkRect {
                left: 10.0,
                right: 50.0,
                top: 20.0,
                bottom: 41.0,
                box_width: 0.0,
            })
        );
        assert_eq!(rect(JsJson::Null), None);
    }
}
