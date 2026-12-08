//! The table panel: how many columns and rows the table has, a grid of its cells to merge
//! and split, and rows and columns to add and remove.

use std::rc::Rc;

use vertigo::{Css, DomNode, dom, dom_element, transaction};

use super::{Panel, State};
use crate::{
    edit::{
        Tool,
        table::{Area, Grid, TableAt, TableProblem, table_at},
    },
    textarea,
};

/// The cells selected in the grid: the place clicked first and the one clicked last.
type Selection = Option<((usize, usize), (usize, usize))>;

/// The table in the panel.
#[derive(Clone, PartialEq)]
pub(super) struct TableEdit {
    grid: Grid,
    selection: Selection,
    /// The table with the caret, rather than a new one.
    existing: bool,
}

impl Default for TableEdit {
    fn default() -> Self {
        Self {
            grid: Grid::new(1, 0, 1, ""),
            selection: None,
            existing: false,
        }
    }
}

/// A new table: columns, header rows and rows.
const NEW: (usize, usize, usize) = (2, 1, 2);

/// How wide the text of a cell of the grid gets, in pixels, before it's cut short — a merged
/// cell has as much for each of its columns.
const CELL_WIDTH: usize = 160;

const MAX_COLUMNS: usize = 20;
const MAX_HEAD_ROWS: usize = 5;
const MAX_ROWS: usize = 200;

/// A change of the grid with the selected area and the text for new header cells. Afterwards
/// nothing is selected, so the next click starts a new selection.
type GridChange = fn(&mut Grid, Area, &str) -> Result<(), TableProblem>;

/// How many columns, header rows and other rows.
type Size = (usize, usize, usize);

impl State {
    /// The table button: lines copied from a spreadsheet become a table at once, while the table
    /// with the caret — or a new one — opens in the panel.
    pub(super) fn open_table(&self) {
        if transaction(|context| self.panel.get(context)) == Some(Panel::Table) {
            self.panel.set(None);
            return;
        }
        let (text, selection) = textarea::read(&self.toolbar.field);
        let (grid, existing) = match table_at(self.toolbar.syntax, &text, selection) {
            TableAt::Pasted(table) => {
                self.panel.set(None);
                self.run(Tool::Table(table));
                return;
            }
            TableAt::Existing(table) => (Grid::from_table(&table), true),
            TableAt::New => {
                let (columns, head_rows, rows) = NEW;
                let header = &self.config().edit.table_header;
                (Grid::new(columns, head_rows, rows, header), false)
            }
        };
        self.table.set(TableEdit {
            grid,
            selection: None,
            existing,
        });
        self.toolbar.say(None);
        self.panel.set(Some(Panel::Table));
    }

    /// What new header cells say: the placeholder in a new table, nothing in one already
    /// written, which has its own header.
    fn header_text(&self, edit: &TableEdit) -> String {
        match edit.existing {
            true => String::new(),
            false => self.config().edit.table_header.clone(),
        }
    }

    pub(super) fn table_panel(self: &Rc<Self>) -> DomNode {
        let texts = self.texts();
        let style = self.style();
        let insert: Rc<dyn Fn()> = {
            let state = self.clone();
            Rc::new(move || {
                let edit = transaction(|context| state.table.get(context));
                state.finish(Tool::Table(edit.grid.to_table()));
            })
        };

        let columns = self.number_field(
            texts.table_columns,
            1..=MAX_COLUMNS,
            |(columns, ..)| columns,
            |(_, head_rows, rows), columns| (columns, head_rows, rows),
            insert.clone(),
        );
        let head_rows = self.number_field(
            texts.table_head_rows,
            0..=MAX_HEAD_ROWS,
            |(_, head_rows, _)| head_rows,
            |(columns, _, rows), head_rows| (columns, head_rows, rows),
            insert.clone(),
        );
        let rows = self.number_field(
            texts.table_rows,
            0..=MAX_ROWS,
            |(.., rows)| rows,
            |(columns, head_rows, _), rows| (columns, head_rows, rows),
            insert.clone(),
        );

        let grid = {
            let state = self.clone();
            self.table
                .render_value(move |edit| state.grid(&edit.grid, edit.selection))
        };

        let changes: [(&'static str, GridChange); 6] = [
            (texts.table_merge, |grid, area, _| {
                grid.merge(area).map(drop)
            }),
            (texts.table_split, |grid, area, _| grid.split(area)),
            (texts.table_add_row, |grid, area, header| {
                grid.insert_row(area, header);
                Ok(())
            }),
            (texts.table_remove_row, |grid, area, _| {
                grid.delete_rows(area)
            }),
            (texts.table_add_column, |grid, area, header| {
                grid.insert_column(area, header);
                Ok(())
            }),
            (texts.table_remove_column, |grid, area, _| {
                grid.delete_columns(area)
            }),
        ];
        let changes = changes.into_iter().map(|(label, change)| {
            let state = self.clone();
            self.panel_button(label, move |_| state.change_grid(change))
        });

        let label = match transaction(|context| self.table.get(context)).existing {
            true => texts.table_change,
            false => texts.insert,
        };

        dom! {
            <div class="markup-toolbar-panel" css={style.panel.clone()}>
                {columns}
                {head_rows}
                {rows}
                {grid}
                <div
                    class="markup-toolbar-table-changes"
                    css={style.buttons.clone().push_str("flex-basis: 100%;")}
                >
                    {..changes}
                </div>
                {self.confirm_button(label, move |_| insert())}
                {self.close_button()}
                <p class="markup-toolbar-hint" css={style.hint.clone()}>{texts.table_hint}</p>
            </div>
        }
    }

    /// A field with a number of the table's size: `get` it out of the size and `set` it in.
    /// No `name`, so the form doesn't send it.
    fn number_field(
        self: &Rc<Self>,
        label: &'static str,
        range: std::ops::RangeInclusive<usize>,
        get: fn(Size) -> usize,
        set: fn(Size, usize) -> Size,
        on_enter: Rc<dyn Fn()>,
    ) -> DomNode {
        let value = self
            .table
            .map(move |edit| get(size(&edit.grid)).to_string());
        let (min, max) = (*range.start(), *range.end());
        let on_input = {
            let state = self.clone();
            move |typed: String| {
                // e.g. an empty field on the way to another number
                let Ok(number) = typed.trim().parse::<usize>() else {
                    return;
                };
                let mut edit = transaction(|context| state.table.get(context));
                let (columns, head_rows, rows) = set(size(&edit.grid), number.clamp(min, max));
                if head_rows + rows == 0 {
                    return;
                }
                let header = state.header_text(&edit);
                edit.grid.resize(columns, head_rows, rows, &header);
                edit.selection = None;
                state.table.set(edit);
            }
        };
        let style = self.style();
        dom! {
            <label class="markup-toolbar-field" css={style.field.clone()}>
                {label}
                <input
                    type="number"
                    min={min.to_string()}
                    max={max.to_string()}
                    value={value}
                    css={style.input.clone()}
                    on_input={on_input}
                    on_key_down={self.panel_keys(on_enter)}
                />
            </label>
        }
    }

    /// The cells as a table of buttons, with their merges; the selected ones marked.
    fn grid(self: &Rc<Self>, grid: &Grid, selection: Selection) -> DomNode {
        let style = self.style();
        let texts = self.texts();
        let selected = selection.map(|(one, other)| grid.expand(Area::between(one, other)));
        let table = dom_element! { <table css={style.grid_table.clone()} /> };
        for row in 0..grid.rows() {
            let line = dom_element! { <tr /> };
            for cell in grid.cells(row) {
                let chosen = selected
                    .as_ref()
                    .is_some_and(|area| area.contains(cell.row, cell.column));
                // the colour on the cell, which a merged cell fills as a whole
                let mut css = style.grid_cell.clone();
                if cell.head {
                    css = css.extend(style.grid_head.clone());
                }
                if chosen {
                    css = css.extend(style.grid_selected.clone());
                }
                let button_css = style.grid_button.clone().extend(Css::string(format!(
                    "max-width: {}px;",
                    CELL_WIDTH * cell.colspan
                )));
                let mut name = format!(
                    "{} {}, {} {}",
                    texts.table_row,
                    cell.row + 1,
                    texts.table_column,
                    cell.column + 1
                );
                if !cell.text.is_empty() {
                    name = format!("{name}: {}", cell.text);
                }
                let place = (cell.row, cell.column);
                let on_click = {
                    let state = self.clone();
                    move |_| state.click_cell(place)
                };
                let mut slot = dom_element! {
                    <td css={css}>
                        <button
                            type="button"
                            class="markup-toolbar-cell"
                            title={cell.text}
                            aria-label={name}
                            aria-pressed={chosen.to_string()}
                            css={button_css}
                            on_click={on_click}
                        >
                            {cell.text}
                        </button>
                    </td>
                };
                if cell.colspan > 1 {
                    slot = slot.attr("colspan", cell.colspan.to_string());
                }
                if cell.rowspan > 1 {
                    slot = slot.attr("rowspan", cell.rowspan.to_string());
                }
                line.add_child(slot);
            }
            table.add_child(line);
        }
        dom! {
            <div
                class="markup-toolbar-grid"
                role="group"
                aria-label={texts.table_grid}
                css={style.grid.clone()}
            >
                {table}
            </div>
        }
    }

    /// A click selects the cell; a click on another cell then selects all the cells between
    /// the two, and one on the only selected cell takes the selection away.
    fn click_cell(&self, place: (usize, usize)) {
        self.table.change(|edit| {
            edit.selection = match edit.selection {
                Some((one, other)) if one == other && one == place => None,
                Some((one, other)) if one == other => Some((one, place)),
                _ => Some((place, place)),
            }
        });
        self.toolbar.say(None);
    }

    fn change_grid(&self, change: GridChange) {
        let mut edit = transaction(|context| self.table.get(context));
        let Some((one, other)) = edit.selection else {
            self.say(self.texts().table_no_cell);
            return;
        };
        let header = self.header_text(&edit);
        match change(&mut edit.grid, Area::between(one, other), &header) {
            Ok(()) => {
                edit.selection = None;
                self.table.set(edit);
                self.toolbar.say(None);
            }
            Err(problem) => self.say(self.texts().table_problem(problem)),
        }
    }
}

fn size(grid: &Grid) -> Size {
    (grid.columns(), grid.head_rows(), grid.body_rows())
}
