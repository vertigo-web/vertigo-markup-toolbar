//! The component: a row of buttons, a panel under it for a colour, a link, an image, a table or
//! a quotation, and a line for messages.

mod config;
mod style;
mod table;
mod texts;

use std::rc::Rc;

use vertigo::{
    ClickEvent, Css, DomElement, DomElementRef, DomNode, KeyDownEvent, Value, dom, dom_element,
    get_driver, transaction,
};

pub use config::{Button, Config, Swatch};
pub use style::ToolbarStyle;
pub use texts::{ButtonText, Texts};

use crate::{
    edit::{self, Align, Color, Image, Syntax, Tool},
    textarea,
};

/// Called with the toolbar and the label of the [`Button::Custom`] clicked.
type OnCustom = Rc<dyn Fn(&Toolbar, &'static str)>;

/// Called with what a button or a panel has just done to the text.
type OnTool = Rc<dyn Fn(&Tool)>;

/// The open image panel, for [`Toolbar::on_find_image`]: the page puts the image it finds into
/// the panel's fields, and the person inserts it from there, with a width and a position.
#[derive(Clone)]
pub struct ImagePanel {
    url: Value<String>,
    caption: Value<String>,
}

impl ImagePanel {
    /// `url` in the field of the address, instead of what is there.
    pub fn set_url(&self, url: impl Into<String>) {
        self.url.set(url.into());
    }

    /// `caption` in the field of the caption, instead of what is there.
    pub fn set_caption(&self, caption: impl Into<String>) {
        self.caption.set(caption.into());
    }
}

/// Formatting buttons for a `<textarea>` — see the crate's description.
#[derive(Clone)]
pub struct Toolbar {
    field: DomElementRef,
    syntax: Syntax,
    config: Rc<Config>,
    on_change: Option<Rc<dyn Fn(String)>>,
    on_custom: Option<OnCustom>,
    on_find_image: Option<Rc<dyn Fn(ImagePanel)>>,
    on_tool: Option<OnTool>,
    /// The line for messages — of the buttons and of the page ([`Toolbar::say`]).
    message: Value<Option<String>>,
}

impl Toolbar {
    /// Buttons for the text of `field`, written in `syntax`.
    pub fn new(field: DomElementRef, syntax: Syntax, config: Config) -> Self {
        Self {
            field,
            syntax,
            config: Rc::new(config),
            on_change: None,
            on_custom: None,
            on_find_image: None,
            on_tool: None,
            message: Value::default(),
        }
    }

    /// Called when a [`Button::Custom`] is clicked, with the toolbar — to read the text, put
    /// another in its place or say something ([`Toolbar::text`], [`Toolbar::set_text`],
    /// [`Toolbar::say`]) — and the button's label.
    pub fn on_custom(mut self, on_custom: impl Fn(&Toolbar, &'static str) + 'static) -> Self {
        self.on_custom = Some(Rc::new(on_custom));
        self
    }

    /// A page's own way to find an image, f. ex. a window with the images on its server: the
    /// image panel gets a button by the address ([`Texts::image_find`]), and a click on it calls
    /// `on_find_image` with the panel, to put the address of the image found in it
    /// ([`ImagePanel::set_url`]).
    pub fn on_find_image(mut self, on_find_image: impl Fn(ImagePanel) + 'static) -> Self {
        self.on_find_image = Some(Rc::new(on_find_image));
        self
    }

    /// Called with what a button or a panel has just done to the text, after
    /// [`Toolbar::on_change`] — f. ex. to note the images put in ([`Tool::Image`]).
    pub fn on_tool(mut self, on_tool: impl Fn(&Tool) + 'static) -> Self {
        self.on_tool = Some(Rc::new(on_tool));
        self
    }

    /// The whole text of the field.
    pub fn text(&self) -> String {
        textarea::read(&self.field).0
    }

    /// `text` in the field instead of what is there: only the changed middle is replaced, as
    /// one step of undo, the caret stays where it was, and [`Toolbar::on_change`] follows.
    pub fn set_text(&self, text: &str) {
        let (old, _) = textarea::read(&self.field);
        if old == text {
            return;
        }
        let (prefix, suffix) = textarea::common_ends(&old, text);
        let new_text = textarea::replace(
            &self.field,
            &old,
            prefix..old.len() - suffix,
            &text[prefix..text.len() - suffix],
            None,
        );
        if let Some(on_change) = &self.on_change {
            on_change(new_text);
        }
    }

    /// `message` in the toolbar's line for messages; `None` clears it.
    pub fn say(&self, message: Option<String>) {
        self.message.set(message);
    }

    /// Called with the whole new text of the field after every change a button makes — e.g. for
    /// a preview. The field gets an `input` event too, though not in a browser without
    /// `document.execCommand`.
    pub fn on_change(mut self, on_change: impl Fn(String) + 'static) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// For the field's `on_key_down`: what typing does besides putting the key in — for now
    /// [`EditOptions::replacements`](crate::edit::EditOptions::replacements), as one step of
    /// undo, followed by [`Toolbar::on_change`]. Gives `true` when the toolbar typed the key
    /// itself, so the browser doesn't. The keys of an input method, f. ex. a space choosing
    /// a word written in Chinese, are left to it.
    pub fn on_key_down(&self) -> impl Fn(KeyDownEvent) -> bool + use<> {
        let toolbar = self.clone();
        move |event: KeyDownEvent| {
            // only a space can do anything — reading the field on every key would copy its whole
            // text each time
            if event.key != " "
                || event.is_composing
                || event.ctrl_key
                || event.alt_key
                || event.meta_key
                || toolbar.config.edit.replacements.is_empty()
            {
                return false;
            }
            let field = &toolbar.field;
            let (text, selection) = textarea::read(field);
            let Some(edit) = edit::typed(
                &event.key,
                toolbar.syntax,
                &toolbar.config.edit,
                &text,
                selection,
            ) else {
                return false;
            };
            let new_text =
                textarea::replace(field, &text, edit.range, &edit.insert, Some(edit.select));
            if let Some(on_change) = &toolbar.on_change {
                on_change(new_text);
            }
            true
        }
    }

    pub fn render(&self) -> DomNode {
        self.state().render()
    }

    /// What the toolbar keeps while it's on the page: the panel open and its fields.
    fn state(&self) -> Rc<State> {
        Rc::new(State {
            toolbar: self.clone(),
            panel: Value::default(),
            color: Value::default(),
            link_url: Value::default(),
            link_text: Value::default(),
            image_url: Value::default(),
            image_caption: Value::default(),
            image_width: Value::new(self.config.edit.image.default_width),
            image_align: Value::default(),
            table: Value::new(table::TableEdit::default()),
            quotation: Value::default(),
        })
    }
}

/// The panel open under the buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Panel {
    Color,
    Link,
    Image,
    Table,
    BlockQuote,
}

struct State {
    toolbar: Toolbar,
    panel: Value<Option<Panel>>,
    color: Value<String>,
    link_url: Value<String>,
    link_text: Value<String>,
    image_url: Value<String>,
    image_caption: Value<String>,
    image_width: Value<u32>,
    image_align: Value<Align>,
    /// The table the table panel builds.
    table: Value<table::TableEdit>,
    quotation: Value<String>,
}

impl State {
    fn config(&self) -> &Config {
        &self.toolbar.config
    }

    fn texts(&self) -> &Texts {
        &self.toolbar.config.texts
    }

    fn style(&self) -> &ToolbarStyle {
        &self.toolbar.config.style
    }

    /// What the tool does to the field, or a message why it does nothing. `true` — it changed
    /// the text.
    fn run(&self, tool: Tool) -> bool {
        let field = &self.toolbar.field;
        let (text, selection) = textarea::read(field);
        let syntax = self.toolbar.syntax;
        let edit = match edit::apply(&tool, syntax, &self.config().edit, &text, selection) {
            Ok(edit) => edit,
            Err(problem) => {
                self.say(self.texts().problem(problem));
                return false;
            }
        };
        let length = textarea::utf16_len(&text) - textarea::utf16_len(&text[edit.range.clone()])
            + textarea::utf16_len(&edit.insert);
        if textarea::max_length(field).is_some_and(|max| length > max) {
            self.say(self.texts().too_long);
            return false;
        }

        let new_text = textarea::replace(field, &text, edit.range, &edit.insert, Some(edit.select));
        self.toolbar.say(None);
        if let Some(on_change) = &self.toolbar.on_change {
            on_change(new_text);
        }
        if let Some(on_tool) = &self.toolbar.on_tool {
            on_tool(&tool);
        }
        true
    }

    /// The page's way to find an image, with the image panel to put it in.
    fn find_image(&self) {
        if let Some(on_find_image) = &self.toolbar.on_find_image {
            on_find_image(ImagePanel {
                url: self.image_url.clone(),
                caption: self.image_caption.clone(),
            });
        }
    }

    /// The tool from a panel — the panel closes once it has changed the text.
    fn finish(&self, tool: Tool) {
        if self.run(tool) {
            self.panel.set(None);
        }
    }

    fn say(&self, message: &str) {
        self.toolbar.say(Some(message.to_string()));
    }

    fn press(&self, button: Button) {
        let tool = match button {
            Button::Bold => Tool::Bold,
            Button::Italic => Tool::Italic,
            Button::Strikethrough => Tool::Strikethrough,
            Button::Underline => Tool::Underline,
            Button::Heading => Tool::Heading,
            Button::Quote => Tool::Quote,
            Button::Code => Tool::Code,
            Button::Table => return self.open_table(),
            Button::Color => return self.toggle(Panel::Color),
            Button::Link => return self.toggle(Panel::Link),
            Button::Image => return self.toggle(Panel::Image),
            Button::BlockQuote => return self.toggle(Panel::BlockQuote),
            Button::Insert { text, .. } => Tool::Insert(text.to_string()),
            Button::Wrap { open, close, .. } => Tool::Wrap { open, close },
            Button::Custom { label, .. } => {
                self.panel.set(None);
                self.toolbar.say(None);
                if let Some(on_custom) = &self.toolbar.on_custom {
                    on_custom(&self.toolbar, label);
                }
                return;
            }
        };
        self.panel.set(None);
        self.run(tool);
    }

    /// Opens the panel, filled in from the selection — or closes it when it's open.
    fn toggle(&self, panel: Panel) {
        if transaction(|context| self.panel.get(context)) == Some(panel) {
            self.panel.set(None);
            return;
        }
        let (text, selection) = textarea::read(&self.toolbar.field);
        let selected = text[selection].trim().to_string();
        match panel {
            Panel::Color | Panel::Table => {}
            Panel::Link => {
                let (url, label) = match edit::parse_link(self.toolbar.syntax, &selected) {
                    Some(link) => link,
                    None if looks_like_url(&selected) => (selected, String::new()),
                    None => (String::new(), selected),
                };
                self.link_url.set(url);
                self.link_text.set(label);
            }
            Panel::Image => {
                self.image_url.set(match looks_like_url(&selected) {
                    true => selected,
                    false => String::new(),
                });
                self.image_caption.set(String::new());
            }
            // the selected words, to quote them
            Panel::BlockQuote => self.quotation.set(selected),
        }
        self.toolbar.say(None);
        self.panel.set(Some(panel));
    }

    fn render(self: &Rc<Self>) -> DomNode {
        let style = self.style();
        let buttons = self
            .config()
            .buttons
            .iter()
            .map(|button| self.button(*button));
        let panel = self.panel.render_value_option({
            let state = self.clone();
            move |panel| {
                panel.map(|panel| match panel {
                    Panel::Color => state.color_panel(),
                    Panel::Link => state.link_panel(),
                    Panel::Image => state.image_panel(),
                    Panel::Table => state.table_panel(),
                    Panel::BlockQuote => state.block_quote_panel(),
                })
            }
        });
        let message = self
            .toolbar
            .message
            .render_value_option(|message| message.map(|text| dom! { <span>{text}</span> }));

        let toolbar = dom_element! {
            <div class="markup-toolbar" css={style.container.clone()}>
                <div
                    class="markup-toolbar-buttons"
                    role="toolbar"
                    aria-label={self.texts().toolbar}
                    css={style.buttons.clone()}
                >
                    {..buttons}
                </div>
                {panel}
                <span class="markup-toolbar-status" role="status" css={style.status.clone()}>
                    {message}
                </span>
            </div>
        };
        // without JavaScript the buttons would do nothing — they show up once the page runs
        match get_driver().is_server() {
            true => toolbar.attr("hidden", "hidden").into(),
            false => toolbar.into(),
        }
    }

    fn button(self: &Rc<Self>, button: Button) -> DomNode {
        let texts = self.texts();
        let named = |text: ButtonText| (text.label.to_string(), text.title);
        let ((label, title), look) = match button {
            Button::Bold => (named(texts.bold), "font-weight: bold;"),
            Button::Italic => (named(texts.italic), "font-style: italic;"),
            Button::Strikethrough => (named(texts.strikethrough), "text-decoration: line-through;"),
            Button::Underline => (named(texts.underline), "text-decoration: underline;"),
            Button::Heading => (
                (
                    format!("H{}", self.config().edit.heading_level),
                    texts.heading,
                ),
                "font-weight: bold;",
            ),
            Button::Quote => {
                let (open, close) = self.config().edit.quotes.outer;
                ((format!("{open}{close}"), texts.quote), "")
            }
            Button::Color => (named(texts.color), ""),
            Button::Link => (named(texts.link), ""),
            Button::Table => (named(texts.table), ""),
            Button::Code => (named(texts.code), "font-family: monospace;"),
            Button::Image => (named(texts.image), ""),
            Button::BlockQuote => (named(texts.block_quote), ""),
            Button::Insert { text, title } => ((text.to_string(), title), ""),
            Button::Wrap { open, close, title } => ((format!("{open}{close}"), title), ""),
            Button::Custom { label, title } => ((label.to_string(), title), ""),
        };
        let on_click = {
            let state = self.clone();
            move |_| state.press(button)
        };
        dom! {
            <button
                type="button"
                class="markup-toolbar-button"
                title={title}
                css={self.style().button.clone().push_str(look)}
                on_click={on_click}
            >
                {label}
            </button>
        }
    }

    fn color_panel(self: &Rc<Self>) -> DomNode {
        let style = self.style();
        let texts = self.texts();
        let swatches = self.config().palette.iter().map(|swatch| {
            let tool = Tool::Color(Some(swatch.color.clone()));
            let on_click = {
                let state = self.clone();
                move |_| state.finish(tool.clone())
            };
            let css = style
                .swatch
                .clone()
                .extend(Css::string(format!("background: {};", swatch.color)));
            dom! {
                <button
                    type="button"
                    class="markup-toolbar-swatch"
                    title={swatch.name}
                    aria-label={swatch.name}
                    css={css}
                    on_click={on_click}
                />
            }
        });
        let typed: Rc<dyn Fn()> = {
            let state = self.clone();
            Rc::new(move || {
                let number = transaction(|context| state.color.get(context));
                match Color::parse(&number) {
                    Some(color) => state.finish(Tool::Color(Some(color))),
                    None => state.say(state.texts().bad_color),
                }
            })
        };
        let no_color = {
            let state = self.clone();
            move |_| state.finish(Tool::Color(None))
        };

        dom! {
            <div class="markup-toolbar-panel" css={style.panel.clone()}>
                <div class="markup-toolbar-swatches" css={style.buttons.clone()}>{..swatches}</div>
                {self.text_field(texts.color_number, &self.color, texts.color_placeholder, typed.clone())}
                {self.confirm_button(texts.apply, move |_| typed())}
                {self.panel_button(texts.no_color, no_color)}
            </div>
        }
    }

    fn link_panel(self: &Rc<Self>) -> DomNode {
        let texts = self.texts();
        let insert: Rc<dyn Fn()> = {
            let state = self.clone();
            Rc::new(move || {
                let (url, text) = transaction(|context| {
                    (state.link_url.get(context), state.link_text.get(context))
                });
                state.finish(Tool::Link { url, text });
            })
        };

        dom! {
            <div class="markup-toolbar-panel" css={self.style().panel.clone()}>
                {self.text_field(texts.link_url, &self.link_url, "https://", insert.clone())}
                {self.text_field(texts.link_text, &self.link_text, "", insert.clone())}
                {self.confirm_button(texts.insert, move |_| insert())}
                {self.close_button()}
            </div>
        }
    }

    fn image_panel(self: &Rc<Self>) -> DomNode {
        let texts = self.texts();
        let options = &self.config().edit.image;
        let insert: Rc<dyn Fn()> = {
            let state = self.clone();
            Rc::new(move || {
                let image = transaction(|context| Image {
                    url: state.image_url.get(context),
                    width: state.image_width.get(context),
                    align: state.image_align.get(context),
                    caption: state.image_caption.get(context),
                });
                state.finish(Tool::Image(image));
            })
        };

        let chosen_width = transaction(|context| self.image_width.get(context));
        let widths = options.widths.iter().map(|width| {
            (
                width.to_string(),
                format!("{width} px"),
                *width == chosen_width,
            )
        });
        let width = {
            let value = self.image_width.clone();
            let default = options.default_width;
            self.select(texts.image_width, widths, move |chosen: String| {
                value.set(chosen.parse().unwrap_or(default))
            })
        };

        let chosen_align = transaction(|context| self.image_align.get(context));
        let aligns = [
            (Align::Left, texts.align_left),
            (Align::Center, texts.align_center),
            (Align::Right, texts.align_right),
        ];
        let align = {
            let value = self.image_align.clone();
            let options = aligns.iter().map(|(align, label)| {
                (
                    align_name(*align).to_string(),
                    label.to_string(),
                    *align == chosen_align,
                )
            });
            self.select(texts.image_align, options, move |chosen: String| {
                value.set(align_from(&chosen))
            })
        };

        let find = self.toolbar.on_find_image.is_some().then(|| {
            let state = self.clone();
            self.panel_button(texts.image_find.label, move |_| state.find_image())
                .attr("title", texts.image_find.title)
        });

        dom! {
            <div class="markup-toolbar-panel" css={self.style().panel.clone()}>
                {self.text_field(texts.image_url, &self.image_url, "https://", insert.clone())}
                {..find}
                {self.text_field(texts.image_caption, &self.image_caption, "", insert.clone())}
                {width}
                {align}
                {self.confirm_button(texts.insert, move |_| insert())}
                {self.close_button()}
                <p class="markup-toolbar-hint" css={self.style().hint.clone()}>{texts.image_hint}</p>
            </div>
        }
    }

    /// A field for a quotation of several lines, as long as
    /// [`EditOptions::block_quote_max_chars`](crate::edit::EditOptions::block_quote_max_chars)
    /// allows. Enter starts a new line in it, so Ctrl+Enter puts the quotation in.
    fn block_quote_panel(self: &Rc<Self>) -> DomNode {
        let texts = self.texts();
        let style = self.style();
        let insert: Rc<dyn Fn()> = {
            let state = self.clone();
            Rc::new(move || {
                let quotation = transaction(|context| state.quotation.get(context));
                state.finish(Tool::BlockQuote(quotation));
            })
        };
        let on_input = {
            let value = self.quotation.clone();
            move |text: String| value.set(text)
        };
        let on_key_down = {
            let (state, insert) = (self.clone(), insert.clone());
            move |event: KeyDownEvent| match event.key.as_str() {
                _ if event.is_composing => false,
                "Enter" if event.ctrl_key || event.meta_key => {
                    insert();
                    true
                }
                "Escape" => {
                    state.panel.set(None);
                    true
                }
                _ => false,
            }
        };
        let current = transaction(|context| self.quotation.get(context));
        let field = dom_element! {
            <textarea
                rows="5"
                css={style.input.clone().push_str("resize: vertical;")}
                on_input={on_input}
                on_key_down={on_key_down}
            >
                {current}
            </textarea>
        };
        let field = match self.config().edit.block_quote_max_chars {
            Some(max) => field.attr("maxlength", max.to_string()),
            None => field,
        };

        dom! {
            <div class="markup-toolbar-panel" css={style.panel.clone()}>
                <label class="markup-toolbar-field" css={style.field.clone().push_str("flex-basis: 100%;")}>
                    {texts.block_quote_text}
                    {field}
                </label>
                {self.confirm_button(texts.insert, move |_| insert())}
                {self.close_button()}
            </div>
        }
    }

    /// A text field of a panel. Enter does what the panel is for — instead of sending the form
    /// the toolbar stands in — and Esc closes the panel. No `name`, so the form doesn't send it.
    /// It follows `value`, which the page may change too ([`ImagePanel`]).
    fn text_field(
        self: &Rc<Self>,
        label: &'static str,
        value: &Value<String>,
        placeholder: &'static str,
        on_enter: Rc<dyn Fn()>,
    ) -> DomNode {
        let current = value.to_computed();
        let on_input = {
            let value = value.clone();
            move |text: String| value.set(text)
        };
        let on_key_down = self.panel_keys(on_enter);
        let style = self.style();
        dom! {
            <label class="markup-toolbar-field" css={style.field.clone()}>
                {label}
                <input
                    type="text"
                    value={current}
                    placeholder={placeholder}
                    css={style.input.clone()}
                    on_input={on_input}
                    on_key_down={on_key_down}
                />
            </label>
        }
    }

    /// Keys in a field of a panel: Enter does what the panel is for — instead of sending the form
    /// the toolbar stands in — and Esc closes the panel. The keys of an input method, f. ex. Enter
    /// confirming a word written in Japanese or Esc dropping it, are left to it.
    fn panel_keys(
        self: &Rc<Self>,
        on_enter: Rc<dyn Fn()>,
    ) -> impl Fn(KeyDownEvent) -> bool + use<> {
        let state = self.clone();
        move |event: KeyDownEvent| match event.key.as_str() {
            _ if event.is_composing => false,
            "Enter" => {
                on_enter();
                true
            }
            "Escape" => {
                state.panel.set(None);
                true
            }
            _ => false,
        }
    }

    /// A list to choose from: `(value, label, chosen)`.
    fn select(
        &self,
        label: &'static str,
        options: impl Iterator<Item = (String, String, bool)>,
        on_change: impl Fn(String) + 'static,
    ) -> DomNode {
        let style = self.style();
        let field = dom_element! { <select css={style.input.clone()} on_change={on_change} /> };
        for (value, text, chosen) in options {
            let option = dom_element! { <option value={value}>{text}</option> };
            field.add_child(match chosen {
                true => option.attr("selected", "selected"),
                false => option,
            });
        }
        dom! {
            <label class="markup-toolbar-field" css={style.field.clone()}>
                {label}
                {field}
            </label>
        }
    }

    fn panel_button(
        &self,
        label: &'static str,
        on_click: impl Fn(ClickEvent) + 'static,
    ) -> DomElement {
        dom_element! {
            <button
                type="button"
                class="markup-toolbar-button"
                css={self.style().button.clone()}
                on_click={on_click}
            >
                {label}
            </button>
        }
    }

    /// The button that does what the panel is for — [`ToolbarStyle::confirm`] on top of the look
    /// of the other buttons.
    fn confirm_button(
        &self,
        label: &'static str,
        on_click: impl Fn(ClickEvent) + 'static,
    ) -> DomNode {
        let style = self.style();
        dom! {
            <button
                type="button"
                class="markup-toolbar-button markup-toolbar-confirm"
                css={style.button.clone().extend(style.confirm.clone())}
                on_click={on_click}
            >
                {label}
            </button>
        }
    }

    fn close_button(self: &Rc<Self>) -> DomNode {
        let state = self.clone();
        self.panel_button(self.texts().cancel, move |_| state.panel.set(None))
            .into()
    }
}

/// An address rather than text: the link or image panel takes it for the address.
fn looks_like_url(text: &str) -> bool {
    !text.contains(char::is_whitespace)
        && (["http://", "https://", "www."]
            .iter()
            .any(|start| text.to_ascii_lowercase().starts_with(start))
            || (text.starts_with('/') && !text.starts_with("//")))
}

fn align_name(align: Align) -> &'static str {
    match align {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
    }
}

fn align_from(name: &str) -> Align {
    match name {
        "left" => Align::Left,
        "right" => Align::Right,
        _ => Align::Center,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use vertigo::{KeyboardEvent, dom_element};

    use super::*;

    fn key(key: &str, is_composing: bool) -> KeyboardEvent {
        KeyboardEvent {
            key: key.to_string(),
            is_composing,
            ..KeyboardEvent::default()
        }
    }

    #[test]
    fn the_page_puts_the_image_it_finds_in_the_image_panel() {
        let found = Rc::new(std::cell::RefCell::new(None));
        let field = dom_element! { <textarea /> };
        let toolbar = Toolbar::new(field.get_ref(), Syntax::Markdown, Config::default())
            .on_find_image({
                let found = found.clone();
                move |panel| *found.borrow_mut() = Some(panel)
            });
        let state = toolbar.state();
        state.find_image();

        let panel = found
            .borrow_mut()
            .take()
            .expect("the page was asked to find an image");
        panel.set_url("/images/cat.jpg");
        panel.set_caption("A cat");
        let fields = transaction(|context| {
            (
                state.image_url.get(context),
                state.image_caption.get(context),
            )
        });
        assert_eq!(fields, ("/images/cat.jpg".to_string(), "A cat".to_string()));
    }

    #[test]
    fn without_a_way_to_find_images_nothing_is_asked() {
        let field = dom_element! { <textarea /> };
        let state = Toolbar::new(field.get_ref(), Syntax::Markdown, Config::default()).state();
        // no callback, no panic, the fields as they were
        state.find_image();
        assert_eq!(transaction(|context| state.image_url.get(context)), "");
    }

    #[test]
    fn a_panel_leaves_the_keys_of_an_input_method_to_it() {
        let field = dom_element! { <textarea /> };
        let state = Toolbar::new(field.get_ref(), Syntax::Markdown, Config::default()).state();
        state.panel.set(Some(Panel::Link));
        let entered = Rc::new(Cell::new(0));
        let keys = state.panel_keys(Rc::new({
            let entered = entered.clone();
            move || entered.set(entered.get() + 1)
        }));
        let panel = || transaction(|context| state.panel.get(context));

        // Enter confirming a word, Esc dropping it
        assert!(!keys(key("Enter", true)));
        assert!(!keys(key("Escape", true)));
        assert_eq!((entered.get(), panel()), (0, Some(Panel::Link)));

        assert!(keys(key("Enter", false)));
        assert_eq!(entered.get(), 1);
        assert!(keys(key("Escape", false)));
        assert_eq!(panel(), None);
    }
}
