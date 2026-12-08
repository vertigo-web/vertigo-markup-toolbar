use super::{Texts, ToolbarStyle};
use crate::edit::{Color, EditOptions};

/// A button of the toolbar.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Button {
    Bold,
    Italic,
    Strikethrough,
    Underline,
    Heading,
    Quote,
    /// Opens the panel with colours.
    Color,
    /// Opens the panel with the address and text of a link.
    Link,
    Table,
    Code,
    /// Opens the panel with the address, size, position and caption of an image.
    Image,
    /// Types `text` in place of the selection — a character the keyboard lacks, such as
    /// a dash. The button shows `text`, and `title` says what it is.
    Insert {
        text: &'static str,
        title: &'static str,
    },
    /// Puts `open` and `close` round the selection — a pair of marks the keyboard lacks, such
    /// as `»«` — and a second click takes them away. The button shows both, and `title` says
    /// what they are.
    Wrap {
        open: char,
        close: char,
        title: &'static str,
    },
    /// Opens the panel to paste a quotation into, which goes in as a block quote.
    BlockQuote,
    /// A button of the page's own, e.g. one that sends the text to a server: the toolbar shows
    /// `label`, with `title` as its tooltip, and calls [`Toolbar::on_custom`](crate::Toolbar::on_custom)
    /// with `label` when it's clicked.
    Custom {
        label: &'static str,
        title: &'static str,
    },
}

impl Button {
    /// All the buttons that need no settings, in the usual order — without [`Button::Insert`],
    /// [`Button::Wrap`] and [`Button::Custom`].
    pub const ALL: [Self; 12] = [
        Self::Bold,
        Self::Italic,
        Self::Underline,
        Self::Strikethrough,
        Self::Heading,
        Self::Quote,
        Self::BlockQuote,
        Self::Color,
        Self::Link,
        Self::Table,
        Self::Code,
        Self::Image,
    ];
}

/// A colour to pick in the colour panel.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Swatch {
    pub name: &'static str,
    pub color: Color,
}

impl Swatch {
    /// Panics when `color` isn't `#rgb` or `#rrggbb` — palettes are written in the code.
    pub fn new(name: &'static str, color: &str) -> Self {
        Self {
            name,
            color: Color::parse(color).expect("a colour number: #rgb or #rrggbb"),
        }
    }
}

/// What the toolbar has, says and looks like.
#[derive(Clone)]
pub struct Config {
    /// The buttons, in this order.
    pub buttons: Vec<Button>,
    pub texts: Texts,
    pub edit: EditOptions,
    pub palette: Vec<Swatch>,
    pub style: ToolbarStyle,
}

impl Default for Config {
    /// All the buttons, English texts and quotation marks.
    fn default() -> Self {
        Self {
            buttons: Button::ALL.to_vec(),
            texts: Texts::english(),
            edit: EditOptions::default(),
            palette: palette(["black", "grey", "red", "orange", "green", "blue", "purple"]),
            style: ToolbarStyle::default(),
        }
    }
}

impl Config {
    /// All the buttons, Polish texts and quotation marks (`„…»…«…”`).
    ///
    /// Every field is set here rather than taken from [`Config::default`]: building the English
    /// configuration only to replace it would keep all its texts in the WASM binary.
    pub fn polish() -> Self {
        Self {
            buttons: Button::ALL.to_vec(),
            texts: Texts::polish(),
            edit: EditOptions::polish(),
            palette: palette([
                "czarny",
                "szary",
                "czerwony",
                "pomarańczowy",
                "zielony",
                "niebieski",
                "fioletowy",
            ]),
            style: ToolbarStyle::default(),
        }
    }
}

/// Basic colours that read well on white, with these names.
fn palette(names: [&'static str; 7]) -> Vec<Swatch> {
    let colors = [
        "#000000", "#666666", "#d40000", "#e65c00", "#008000", "#0000cc", "#800080",
    ];
    names
        .into_iter()
        .zip(colors)
        .map(|(name, color)| Swatch::new(name, color))
        .collect()
}
