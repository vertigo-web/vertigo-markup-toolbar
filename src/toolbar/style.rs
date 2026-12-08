use vertigo::Css;

/// The look of the toolbar, part by part — like `CMarkStyle` in vertigo-cmark. Every element has
/// a fixed class too (`markup-toolbar`, `markup-toolbar-button`, …) for the page's stylesheet.
#[derive(Clone)]
pub struct ToolbarStyle {
    /// The whole toolbar: the buttons, the open panel and the message.
    pub container: Css,
    /// The row of buttons.
    pub buttons: Css,
    pub button: Css,
    /// Comes on top of [`ToolbarStyle::button`] for the button that does what the panel is for:
    /// puts the link, the image, the table or the quotation in, or applies the colour.
    pub confirm: Css,
    /// The panel under the buttons — colours, a link, an image or a table.
    pub panel: Css,
    /// A label with its field in a panel.
    pub field: Css,
    pub input: Css,
    /// A colour to pick; its own colour comes on top.
    pub swatch: Css,
    pub hint: Css,
    pub status: Css,
    /// Around the grid of the table panel — it scrolls sideways when too wide.
    pub grid: Css,
    pub grid_table: Css,
    /// A cell of the grid (`<td>`) and the button in it; the button's text is cut short
    /// at 160 px for each column of the cell.
    pub grid_cell: Css,
    pub grid_button: Css,
    /// Comes on top of [`ToolbarStyle::grid_cell`] for a header cell.
    pub grid_head: Css,
    /// Comes on top of [`ToolbarStyle::grid_cell`] for a selected cell.
    pub grid_selected: Css,
}

impl Default for ToolbarStyle {
    fn default() -> Self {
        Self {
            container: Css::str("margin: 0 0 6px;"),
            buttons: Css::str("display: flex; flex-wrap: wrap; gap: 4px;"),
            button: Css::str(
                "min-width: 30px; padding: 3px 8px; border: 1px solid #b4b4b4; \
                border-radius: 3px; background: #fff; color: #222; font: inherit; \
                font-size: 14px; line-height: 1.3; cursor: pointer; \
                :hover { background: #eee; };",
            ),
            confirm: Css::str("font-weight: bold;"),
            panel: Css::str(
                "display: flex; flex-wrap: wrap; align-items: flex-end; gap: 8px 12px; \
                margin-top: 6px; padding: 8px 10px; border: 1px solid #ccc; \
                background: #f7f7f7;",
            ),
            field: Css::str(
                "display: flex; flex: 1 1 160px; flex-direction: column; gap: 2px; \
                min-width: 0; font-size: 13px;",
            ),
            // 16 px on a phone — iOS zooms into a smaller field
            input: Css::str(
                "box-sizing: border-box; width: 100%; min-width: 0; padding: 3px 6px; \
                font: inherit; font-size: 14px; \
                @media (max-width: 767px) { font-size: 16px; };",
            ),
            swatch: Css::str(
                "width: 26px; height: 26px; padding: 0; border: 1px solid #888; \
                border-radius: 3px; cursor: pointer;",
            ),
            hint: Css::str("flex-basis: 100%; margin: 0; color: #555; font-size: 12px;"),
            status: Css::str("display: block; margin-top: 4px; color: #555; font-size: 13px;"),
            grid: Css::str("flex-basis: 100%; max-width: 100%; overflow-x: auto;"),
            grid_table: Css::str("border-collapse: collapse; background: #fff;"),
            grid_cell: Css::str("padding: 0; border: 1px solid #b4b4b4;"),
            // the text cut short — the grid shows the layout, the text is in the field
            grid_button: Css::str(
                "display: block; box-sizing: border-box; width: 100%; min-width: 56px; \
                min-height: 28px; padding: 3px 6px; border: 0; background: transparent; \
                color: #222; font: inherit; font-size: 13px; text-align: left; \
                white-space: nowrap; overflow: hidden; text-overflow: ellipsis; \
                cursor: pointer; :hover { background: rgba(0, 0, 0, 0.06); };",
            ),
            grid_head: Css::str("background: #e6e6e6; font-weight: bold;"),
            grid_selected: Css::str(
                "background: #cfe0ee; outline: 2px solid #333; outline-offset: -2px;",
            ),
        }
    }
}
