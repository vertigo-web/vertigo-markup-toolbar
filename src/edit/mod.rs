//! What the toolbar buttons do to the text — plain functions from the text, the selection
//! and a [`Tool`] to an [`Edit`].
//!
//! The text is Markdown ([`Syntax::Markdown`]: CommonMark with tables and strikethrough, with
//! raw HTML for what Markdown has no syntax for — underline, colour, images with a size)
//! or HTML ([`Syntax::Html`], e.g. posts from WordPress's text editor). Tables are written
//! the same way in both: with merged cells, as vertigo-cmark's `table_spans` reads them
//! ([`table`]). Blocks — code, raw HTML, tables — are told apart by a small line scanner rather
//! than a Markdown parser, so the crate stays light in WebAssembly.
//!
//! Offsets are in bytes of the text and always fall on character boundaries.

use std::{fmt, ops::Range, rc::Rc};

mod block;
mod inline;
mod lines;
mod link;
mod quote;
pub mod table;
#[cfg(test)]
mod tests;
mod typing;

pub use link::{normalize_url, parse_link};
pub use table::{Table, TableAt, table_at};

/// Markup of the edited text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Syntax {
    /// CommonMark with tables and `~~strikethrough~~`; raw HTML where Markdown has no syntax.
    /// A `<figure>` block ends with the line closing it (see the crate docs).
    Markdown,
    /// HTML, where line breaks and empty lines may still mean something (WordPress adds
    /// paragraphs at render time).
    Html,
}

/// What a button does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Tool {
    Bold,
    Italic,
    Strikethrough,
    Underline,
    /// The lines of the selection become headings of [`EditOptions::heading_level`].
    Heading,
    /// Quotation marks around the selection — nested ones inside a quotation ([`Quotes`]).
    Quote,
    /// Text colour; `None` takes it away.
    Color(Option<Color>),
    /// A link to `url`; `text` — what it says, the selection when empty.
    Link {
        url: String,
        text: String,
    },
    /// The table in place of the selected tab-separated lines (copied from a spreadsheet) or of
    /// the table with the caret — or a new one after the paragraph. [`table_at`] tells which
    /// table is there.
    Table(Table),
    /// A code block, shown as it is written.
    Code,
    Image(Image),
    /// This text in place of the selection, with the caret after it — characters a keyboard
    /// lacks, such as dashes.
    Insert(String),
    /// `open` and `close` round the selection, or taken away when they're round it already —
    /// a pair of marks a keyboard lacks, such as `»«`.
    Wrap {
        open: char,
        close: char,
    },
    /// This quotation as a block quote in place of the selection, or after the paragraph with
    /// the caret — set apart from the text that answers it.
    BlockQuote(String),
}

/// A change of the text: `range` of the old text gives way to `insert`, and `select` — in the
/// new text — is selected afterwards.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Edit {
    pub range: Range<usize>,
    pub insert: String,
    pub select: Range<usize>,
}

impl Edit {
    /// The text after the change.
    pub fn apply_to(&self, text: &str) -> String {
        [
            &text[..self.range.start],
            &self.insert,
            &text[self.range.end..],
        ]
        .concat()
    }
}

/// Why a button changed nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem {
    /// The tool needs selected text.
    NoSelection,
    /// The selection is in a code block, where markup would show as it is written.
    InCode,
    /// The selection is in a block of raw HTML in Markdown, where Markdown shows as it is
    /// written — e.g. an image's caption.
    InHtml,
    /// The selection spans paragraphs, and the tool works within one (quotation marks, a link).
    SeveralParagraphs,
    /// A link may not lead to this address.
    BadUrl,
    /// An image has to come from `https://` or from the site itself (`/…`).
    BadImageUrl,
    /// Everything is as the tool would make it.
    NothingToChange,
    /// The block quote panel is empty.
    NoQuotation,
    /// The quotation is longer than [`EditOptions::block_quote_max_chars`].
    QuotationTooLong,
}

/// A text colour, as `#rrggbb` in lowercase.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Color(String);

impl Color {
    /// `#rgb` or `#rrggbb`, the `#` may be left out.
    pub fn parse(input: &str) -> Option<Self> {
        let input = input.trim();
        let digits = input.strip_prefix('#').unwrap_or(input);
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let digits = match digits.len() {
            3 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
            6 => digits.to_string(),
            _ => return None,
        };
        Some(Self(format!("#{}", digits.to_ascii_lowercase())))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An image to put in the text.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Image {
    /// `https://…` or a path on the site (`/images/a.jpg`).
    pub url: String,
    /// Width in pixels, one of [`ImageOptions::widths`]; the height follows the image.
    pub width: u32,
    pub align: Align,
    /// Shown under the image and used as its `alt`; may be empty.
    pub caption: String,
}

/// Where an image stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Align {
    /// On the left, with the text flowing round it on the right.
    Left,
    #[default]
    Center,
    Right,
}

/// Opening and closing quotation marks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Quotes {
    /// A quotation.
    pub outer: (char, char),
    /// A quotation inside a quotation.
    pub inner: (char, char),
    /// Another mark that closes a quotation, as `“` after `„` often does in Polish texts.
    pub outer_alt_close: Option<char>,
}

impl Quotes {
    /// „quotation »inside« quotation”
    pub const POLISH: Self = Self {
        outer: ('„', '”'),
        inner: ('»', '«'),
        outer_alt_close: Some('“'),
    };

    /// “quotation ‘inside’ quotation”
    pub const ENGLISH: Self = Self {
        outer: ('“', '”'),
        inner: ('‘', '’'),
        outer_alt_close: None,
    };
}

/// How images are written: `<figure class="{class} {class}-{width} {align}">`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ImageOptions {
    /// Class of every image's `<figure>`; the width class is this one with `-{width}` added,
    /// so the stylesheet decides how wide `figure-600` is and what happens on a narrow screen.
    pub class: String,
    /// Widths to choose from, in pixels.
    pub widths: Vec<u32>,
    pub default_width: u32,
    pub align_left: String,
    pub align_center: String,
    pub align_right: String,
}

impl Default for ImageOptions {
    /// `figure`, widths 600, 400, 350 and 300 px, and WordPress's alignment classes.
    fn default() -> Self {
        Self {
            class: "figure".to_string(),
            widths: vec![600, 400, 350, 300],
            default_width: 600,
            align_left: "alignleft".to_string(),
            align_center: "aligncenter".to_string(),
            align_right: "alignright".to_string(),
        }
    }
}

/// Changes a new heading's text, e.g. to capital letters. Gets the text and its syntax.
pub type HeadingText = Rc<dyn Fn(&str, Syntax) -> String>;

/// Settings of the tools.
#[derive(Clone)]
pub struct EditOptions {
    pub quotes: Quotes,
    /// Level of the headings made by [`Tool::Heading`], 1 to 6.
    pub heading_level: u8,
    pub heading_text: Option<HeadingText>,
    pub image: ImageOptions,
    /// The text of the header cells of a new table, to type over.
    pub table_header: String,
    /// Replacements made while typing ([`typed`]): `(from, to)` — `from` standing alone, at the
    /// start of a line or after a space, becomes `to` when a space is typed after it, like `--`
    /// becoming a dash in a word processor. None by default.
    pub replacements: Vec<(String, String)>,
    /// The longest quotation [`Tool::BlockQuote`] takes, in characters; `None` — any.
    pub block_quote_max_chars: Option<usize>,
}

impl Default for EditOptions {
    fn default() -> Self {
        Self {
            quotes: Quotes::ENGLISH,
            heading_level: 2,
            heading_text: None,
            image: ImageOptions::default(),
            table_header: "Header".to_string(),
            replacements: Vec::new(),
            block_quote_max_chars: None,
        }
    }
}

impl EditOptions {
    /// Polish quotation marks and placeholders. Every field is set here, as in
    /// [`Config::polish`](crate::Config::polish), so the English ones don't reach the binary.
    pub fn polish() -> Self {
        Self {
            quotes: Quotes::POLISH,
            heading_level: 2,
            heading_text: None,
            image: ImageOptions::default(),
            table_header: "Nagłówek".to_string(),
            replacements: Vec::new(),
            block_quote_max_chars: None,
        }
    }
}

impl fmt::Debug for EditOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EditOptions")
            .field("quotes", &self.quotes)
            .field("heading_level", &self.heading_level)
            .field("heading_text", &self.heading_text.is_some())
            .field("image", &self.image)
            .field("table_header", &self.table_header)
            .field("replacements", &self.replacements)
            .field("block_quote_max_chars", &self.block_quote_max_chars)
            .finish()
    }
}

/// What `tool` does to `text` with `selection` selected.
pub fn apply(
    tool: &Tool,
    syntax: Syntax,
    options: &EditOptions,
    text: &str,
    selection: Range<usize>,
) -> Result<Edit, Problem> {
    let selection = on_boundaries(text, selection);
    match tool {
        Tool::Bold => inline::toggle(inline::Mark::Bold, syntax, text, selection),
        Tool::Italic => inline::toggle(inline::Mark::Italic, syntax, text, selection),
        Tool::Strikethrough => inline::toggle(inline::Mark::Strikethrough, syntax, text, selection),
        Tool::Underline => inline::toggle(inline::Mark::Underline, syntax, text, selection),
        Tool::Color(color) => inline::color(color.as_ref(), syntax, text, selection),
        Tool::Heading => block::heading(syntax, options, text, selection),
        Tool::Quote => quote::quote(&options.quotes, syntax, text, selection),
        Tool::Link { url, text: label } => link::link(url, label, syntax, text, selection),
        Tool::Table(table) => block::table(table, syntax, text, selection),
        Tool::Code => block::code(syntax, text, selection),
        Tool::Image(image) => block::image(image, &options.image, syntax, text, selection),
        Tool::Insert(insert) => {
            let caret = selection.start + insert.len();
            Ok(Edit {
                range: selection,
                insert: insert.clone(),
                select: caret..caret,
            })
        }
        Tool::Wrap { open, close } => quote::wrap((*open, *close), syntax, text, selection),
        Tool::BlockQuote(quotation) => block::block_quote(
            quotation,
            options.block_quote_max_chars,
            syntax,
            text,
            selection,
        ),
    }
}

/// What typing `key` (named as `KeyboardEvent.key` names it) with `selection` selected does
/// besides putting it in: for now a space after one of [`EditOptions::replacements`]. `None` —
/// the key goes in as usual.
pub fn typed(
    key: &str,
    syntax: Syntax,
    options: &EditOptions,
    text: &str,
    selection: Range<usize>,
) -> Option<Edit> {
    let selection = on_boundaries(text, selection);
    match key {
        " " if selection.is_empty() => {
            typing::replacement(&options.replacements, syntax, text, selection.start)
        }
        _ => None,
    }
}

/// The selection within the text and on character boundaries, start before end.
pub(crate) fn on_boundaries(text: &str, selection: Range<usize>) -> Range<usize> {
    let fix = |mut index: usize| {
        index = index.min(text.len());
        while !text.is_char_boundary(index) {
            index -= 1;
        }
        index
    };
    let (start, end) = (fix(selection.start), fix(selection.end));
    start.min(end)..start.max(end)
}

/// `&`, `<` and `>` as entities.
pub(crate) fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

/// A value for an attribute in double quotes.
pub(crate) fn escape_attribute(text: &str) -> String {
    escape_text(text).replace('"', "&quot;")
}
