//! A formatting toolbar for a `<textarea>` with Markdown or HTML, for [Vertigo](https://docs.rs/vertigo).
//!
//! The buttons don't hide the markup behind a visual editor: they write it into the field,
//! the way a person would type it — bold, italic, underline, strikethrough, headings,
//! quotation marks (nested ones inside a quotation) and other pairs of marks, such as `»«`, text
//! colour, links, tables with merged cells, code blocks, block quotes and images with a width,
//! an alignment and a caption. Every change goes in as one step of the
//! browser's undo history, so Ctrl+Z takes it back.
//!
//! The crate has three layers:
//!
//! - [`edit`] — what a button does to the text: a plain function from the text, the selection
//!   and the tool to an [`edit::Edit`]. It touches no DOM, so every case is tested with
//!   `cargo test`.
//! - [`textarea`] — reading the selection of a `<textarea>`, selecting a part of its text and
//!   replacing it through `document.execCommand("insertText")`, which keeps undo and fires
//!   `input`; and following a change of the text with what points into it.
//! - [`marks`] — marks over parts of the text of a field, f. ex. spelling mistakes, in a layer
//!   that scrolls with the field's text.
//! - [`Toolbar`] — the Vertigo component: the buttons, small panels for colour, link, image,
//!   table and a quotation to paste, and a line for messages; a page's own buttons too
//!   ([`Button::Custom`]), which can read the text, put another in its place as one step of
//!   undo and say something in that line; a page's own way to find an image for the image panel
//!   ([`Toolbar::on_find_image`]), f. ex. a window with the images on its server, and what each
//!   button did to the text ([`Toolbar::on_tool`]); and, on the field's `on_key_down`, words replaced as they
//!   are typed (`--` and a space giving a dash, with [`edit::EditOptions::replacements`]). Texts, the set of buttons, quotation marks, the colour palette,
//!   image classes and the look ([`ToolbarStyle`], like `CMarkStyle` in vertigo-cmark) come from
//!   [`Config`].
//!
//! ```rust,no_run
//! use vertigo::{dom, dom_element};
//! use vertigo_markup_toolbar::{Config, Toolbar, edit::Syntax};
//!
//! let field = dom_element! { <textarea name="content" /> };
//! let toolbar = Toolbar::new(field.get_ref(), Syntax::Markdown, Config::default())
//!     .on_change(|text| vertigo::log::info!("{} characters", text.len()));
//! // replacements while typing (`EditOptions::replacements`), if the configuration has any
//! let field = field.on_key_down(toolbar.on_key_down());
//!
//! let editor = dom! {
//!     <div>
//!         {toolbar.render()}
//!         {field}
//!     </div>
//! };
//! ```
//!
//! The toolbar needs JavaScript, so in server-side rendering it comes out hidden
//! (`hidden="hidden"`) and shows up once the page runs in the browser.
//!
//! # Images in Markdown
//!
//! An image is a `<figure>` block of raw HTML. CommonMark ends such a block only at an empty
//! line, so a line typed right under the image — or right after `</figure>` on the same line —
//! would become a part of it: raw HTML, with no paragraph and no Markdown. The toolbar puts the
//! image between empty lines and the caret past the one under it, and when it reads the text,
//! it takes `</figure>` for the end of the block: the text after it is a paragraph, and
//! formatting works on it. A renderer should split there as well, e.g. by putting an empty
//! line after `</figure>` before it parses the text.
//!
//! # Tables
//!
//! Tables are written as vertigo-cmark's `table_spans` reads them — in Markdown and in HTML
//! alike, as the readable way in both: a GFM table whose every row starts with `|`, with `||`
//! joining a cell to the one on its left, `^^` joining it to the one above, and the rows above
//! the delimiter row as the header. The table panel sets how many columns, header rows and rows
//! there are, and merges and splits cells in a grid; with the caret in a table it opens with
//! that table and writes it back, the columns lined up. Lines copied from a spreadsheet,
//! selected, become a table at once.
//!
//! In Markdown `vertigo_cmark::table_spans::events` renders such tables. Text of another kind
//! needs a renderer of its own, e.g. with `table_spans::blocks` and `Table::to_html`.

pub mod edit;
pub mod marks;
pub mod textarea;
mod toolbar;

pub use toolbar::{Button, ButtonText, Config, ImagePanel, Swatch, Texts, Toolbar, ToolbarStyle};
