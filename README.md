# vertigo-markup-toolbar

A formatting toolbar for a `<textarea>` with Markdown or HTML, for [Vertigo](https://github.com/vertigo-web/vertigo).

[![crates.io](https://img.shields.io/crates/v/vertigo-markup-toolbar)](https://crates.io/crates/vertigo-markup-toolbar)
[![Documentation](https://docs.rs/vertigo-markup-toolbar/badge.svg)](https://docs.rs/vertigo-markup-toolbar)
![MIT or Apache 2.0 licensed](https://img.shields.io/crates/l/vertigo-markup-toolbar.svg)
[![CI](https://github.com/vertigo-web/vertigo-markup-toolbar/actions/workflows/pipeline.yaml/badge.svg)](https://github.com/vertigo-web/vertigo-markup-toolbar/actions/workflows/pipeline.yaml)

See [Changelog](https://github.com/vertigo-web/vertigo-markup-toolbar/blob/master/CHANGES.md) for recent features.

The buttons don't hide the markup behind a visual editor: they write it into the field, the way
a person would type it - bold, italic, underline, strikethrough, headings, quotation marks
(nested ones inside a quotation) and other pairs of marks, text colour, links, tables with merged
cells, code blocks, block quotes and images with a width, an alignment and a caption. Every change
goes in as one step of the browser's undo history, so Ctrl+Z takes it back.

## Example

Dependencies:

```toml
vertigo = "0.15"
vertigo-markup-toolbar = "0.1"
```

```rust
use vertigo::{dom, dom_element};
use vertigo_markup_toolbar::{Config, Toolbar, edit::Syntax};

let field = dom_element! { <textarea name="content" /> };
let toolbar = Toolbar::new(field.get_ref(), Syntax::Markdown, Config::default())
    .on_change(|text| vertigo::log::info!("{} characters", text.len()));
// replacements while typing (`EditOptions::replacements`), if the configuration has any
let field = field.on_key_down(toolbar.on_key_down());

let editor = dom! {
    <div>
        {toolbar.render()}
        {field}
    </div>
};
```

The toolbar needs JavaScript, so in server-side rendering it comes out hidden
(`hidden="hidden"`) and shows up once the page runs in the browser.

## Layers

- `edit` - what a button does to the text: a plain function from the text, the selection and
  the tool to an `edit::Edit`. It touches no DOM, so every case is tested with `cargo test`.
- `textarea` - reading the selection of a `<textarea>`, selecting a part of its text and
  replacing it through `document.execCommand("insertText")`, which keeps undo and fires `input`.
- `marks` - marks over parts of the text of a field, f. ex. spelling mistakes, in a layer that
  scrolls with the field's text.
- `Toolbar` - the Vertigo component: the buttons, small panels for colour, link, image, table and
  a quotation to paste, a line for messages, and a page's own buttons (`Button::Custom`). A page
  can add its own way to find an image to the image panel (`Toolbar::on_find_image`), f. ex.
  a window with the images on its server, and learn what each button did (`Toolbar::on_tool`).

Texts, the set of buttons, quotation marks, the colour palette, image classes and the look
(`ToolbarStyle`) come from `Config`. `Config::default()` is English, `Config::polish()` Polish.

## Tables

Tables are written as [vertigo-cmark](https://github.com/vertigo-web/vertigo-cmark)'s
`table_spans` reads them: a GFM table whose every row starts with `|`, with `||` joining a cell
to the one on its left, `^^` joining it to the one above, and the rows above the delimiter row as
the header. The table panel merges and splits cells in a grid, and lines copied from
a spreadsheet, selected, become a table at once.
