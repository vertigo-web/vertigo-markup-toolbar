//! Tables: where one is in the text, and the [`Grid`] the table panel edits.
//!
//! The syntax is vertigo-cmark's [`table_spans`](vertigo_cmark::table_spans) — GFM tables
//! with `||` joining a cell to the one on its left, `^^` to the one above, and any number of
//! header rows — so the preview renders what the toolbar writes.

use std::ops::Range;

pub use vertigo_cmark::table_spans::{Align, Cell, Table};

use super::{
    Syntax, escape_text,
    lines::{self, Kind, Line},
};

/// What the table button finds under the selection.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TableAt {
    /// Selected lines with tab-separated cells, copied from a spreadsheet — the first one
    /// as the header.
    Pasted(Table),
    /// The table the caret stands in.
    Existing(Table),
    New,
}

/// The table the selection makes or stands in.
pub fn table_at(syntax: Syntax, text: &str, selection: Range<usize>) -> TableAt {
    let selection = super::on_boundaries(text, selection);
    let lines = lines::scan(text, syntax);
    if let Some((_, table)) = pasted(syntax, text, &lines, &selection) {
        return TableAt::Pasted(table);
    }
    match existing(text, &lines, selection.start) {
        Some((_, table)) => TableAt::Existing(table),
        None => TableAt::New,
    }
}

/// The selected lines as a table, when they have tab-separated cells: the lines and the table.
pub(super) fn pasted(
    syntax: Syntax,
    text: &str,
    lines: &[Line],
    selection: &Range<usize>,
) -> Option<(Range<usize>, Table)> {
    if selection.is_empty() {
        return None;
    }
    let touched = lines::touched(lines, selection);
    let range = lines[touched.start].start..lines[touched.end - 1].end;
    if !text[range.clone()].contains('\t') {
        return None;
    }
    let rows: Vec<Vec<Cell>> = text[range.clone()]
        .split('\n')
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            line.split('\t')
                .enumerate()
                .map(|(column, cell)| {
                    let cell = cell.trim();
                    // a spreadsheet gives plain text
                    let cell = match syntax {
                        Syntax::Markdown => cell.to_string(),
                        Syntax::Html => escape_text(cell),
                    };
                    Cell::new(column, cell)
                })
                .collect()
        })
        .collect();
    let table = Table {
        head_rows: 1,
        rows,
        align: Vec::new(),
    };
    Some((range, Grid::from_table(&table).to_table()))
}

/// The table with the line holding `at`: its range and the table.
pub(super) fn existing(text: &str, lines: &[Line], at: usize) -> Option<(Range<usize>, Table)> {
    let line = lines[lines::index_of(lines, at)];
    if line.kind != Kind::TableRow {
        return None;
    }
    vertigo_cmark::table_spans::blocks(text)
        .into_iter()
        .find(|block| block.start <= line.start && line.end <= block.end)
        .and_then(|block| Table::parse(&text[block.clone()]).map(|table| (block, table)))
}

/// Where the text of the first cell is in a table [`Table::write`] wrote.
pub(super) fn first_cell(table: &Table, written: &str) -> Range<usize> {
    // without a header the delimiter row comes first
    let line = usize::from(table.head_rows == 0);
    let start: usize = written
        .split('\n')
        .take(line)
        .map(|line| line.len() + 1)
        .sum::<usize>()
        + "| ".len();
    let length = table
        .rows
        .first()
        .and_then(|row| row.first())
        .map_or(0, |cell| cell.text.replace('|', "\\|").len());
    start..start + length
}

/// A rectangle of the grid.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Area {
    pub rows: Range<usize>,
    pub columns: Range<usize>,
}

impl Area {
    /// The rectangle with these places — `(row, column)` — in its corners.
    pub fn between(one: (usize, usize), other: (usize, usize)) -> Self {
        Self {
            rows: one.0.min(other.0)..one.0.max(other.0) + 1,
            columns: one.1.min(other.1)..one.1.max(other.1) + 1,
        }
    }

    pub fn contains(&self, row: usize, column: usize) -> bool {
        self.rows.contains(&row) && self.columns.contains(&column)
    }

    fn union(&self, other: &Self) -> Self {
        Self {
            rows: self.rows.start.min(other.rows.start)..self.rows.end.max(other.rows.end),
            columns: self.columns.start.min(other.columns.start)
                ..self.columns.end.max(other.columns.end),
        }
    }
}

/// Why the grid didn't change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TableProblem {
    /// Header cells don't merge with the cells under the header.
    AcrossHeader,
    /// Merging needs two cells or more.
    OneCell,
    /// There's no merged cell to split.
    NothingMerged,
    /// A table keeps at least one row.
    LastRow,
    /// A table keeps at least one column.
    LastColumn,
}

/// A place of the grid: where a cell starts, or one it spans over.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Slot {
    Cell {
        text: String,
        rowspan: usize,
        colspan: usize,
    },
    Covered,
}

impl Slot {
    fn empty(text: &str) -> Self {
        Self::Cell {
            text: text.to_string(),
            rowspan: 1,
            colspan: 1,
        }
    }
}

/// A cell as the panel shows it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GridCell<'g> {
    pub row: usize,
    pub column: usize,
    pub rowspan: usize,
    pub colspan: usize,
    pub text: &'g str,
    /// In a header row.
    pub head: bool,
}

/// A table to edit: every place of every row, at least one row and one column. Merging and
/// splitting cells, adding and removing rows and columns keep the cells that span over
/// the change whole.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Grid {
    head_rows: usize,
    slots: Vec<Vec<Slot>>,
    align: Vec<Align>,
}

impl Grid {
    /// An empty table; the header's cells say `header`.
    pub fn new(columns: usize, head_rows: usize, body_rows: usize, header: &str) -> Self {
        let columns = columns.max(1);
        let rows = (head_rows + body_rows).max(1);
        Self {
            head_rows: head_rows.min(rows),
            slots: (0..rows)
                .map(|row| {
                    let text = if row < head_rows { header } else { "" };
                    vec![Slot::empty(text); columns]
                })
                .collect(),
            align: Vec::new(),
        }
    }

    pub fn from_table(table: &Table) -> Self {
        let columns = table.columns().max(1);
        let rows = table.rows.len().max(1);
        let mut slots = vec![vec![None; columns]; rows];
        for (row, cells) in table.rows.iter().enumerate() {
            for cell in cells {
                let rowspan = cell.rowspan.clamp(1, rows - row);
                let colspan = cell.colspan.clamp(1, columns - cell.column);
                let area = Area {
                    rows: row..row + rowspan,
                    columns: cell.column..cell.column + colspan,
                };
                // a cell over another one's place would break the grid
                let free = area.rows.clone().all(|row| {
                    area.columns
                        .clone()
                        .all(|column| slots[row][column].is_none())
                });
                if !free {
                    continue;
                }
                for (row, column) in places(&area) {
                    slots[row][column] = Some(Slot::Covered);
                }
                slots[row][cell.column] = Some(Slot::Cell {
                    text: cell.text.clone(),
                    rowspan,
                    colspan,
                });
            }
        }
        Self {
            head_rows: table.head_rows.min(rows),
            slots: slots
                .into_iter()
                .map(|row| {
                    row.into_iter()
                        .map(|slot| slot.unwrap_or_else(|| Slot::empty("")))
                        .collect()
                })
                .collect(),
            align: table.align.clone(),
        }
    }

    pub fn to_table(&self) -> Table {
        Table {
            head_rows: self.head_rows,
            rows: self
                .slots
                .iter()
                .map(|row| {
                    row.iter()
                        .enumerate()
                        .filter_map(|(column, slot)| match slot {
                            Slot::Cell {
                                text,
                                rowspan,
                                colspan,
                            } => Some(Cell {
                                column,
                                colspan: *colspan,
                                rowspan: *rowspan,
                                text: text.clone(),
                            }),
                            Slot::Covered => None,
                        })
                        .collect()
                })
                .collect(),
            align: self.align.clone(),
        }
    }

    pub fn columns(&self) -> usize {
        self.slots[0].len()
    }

    pub fn rows(&self) -> usize {
        self.slots.len()
    }

    pub fn head_rows(&self) -> usize {
        self.head_rows
    }

    pub fn body_rows(&self) -> usize {
        self.rows() - self.head_rows
    }

    /// The cells starting in the row, left to right.
    pub fn cells(&self, row: usize) -> Vec<GridCell<'_>> {
        self.slots[row]
            .iter()
            .enumerate()
            .filter_map(|(column, slot)| match slot {
                Slot::Cell {
                    text,
                    rowspan,
                    colspan,
                } => Some(GridCell {
                    row,
                    column,
                    rowspan: *rowspan,
                    colspan: *colspan,
                    text,
                    head: row < self.head_rows,
                }),
                Slot::Covered => None,
            })
            .collect()
    }

    /// The area grown to whole cells — a merged cell it cuts through is all in.
    pub fn expand(&self, area: Area) -> Area {
        let mut area = Area {
            rows: area.rows.start.min(self.rows() - 1)..area.rows.end.min(self.rows()),
            columns: area.columns.start.min(self.columns() - 1)
                ..area.columns.end.min(self.columns()),
        };
        loop {
            let grown = places(&area).fold(area.clone(), |grown, (row, column)| {
                grown.union(&self.cell_area(row, column))
            });
            if grown == area {
                return area;
            }
            area = grown;
        }
    }

    /// One cell of the whole area: the text of its cells joined, without repeats.
    pub fn merge(&mut self, area: Area) -> Result<Area, TableProblem> {
        let area = self.expand(area);
        if self.cell_area(area.rows.start, area.columns.start) == area {
            return Err(TableProblem::OneCell);
        }
        if area.rows.start < self.head_rows && self.head_rows < area.rows.end {
            return Err(TableProblem::AcrossHeader);
        }
        let mut texts: Vec<String> = Vec::new();
        for (row, column) in places(&area) {
            if let Slot::Cell { text, .. } = &self.slots[row][column]
                && !text.is_empty()
                && !texts.contains(text)
            {
                texts.push(text.clone());
            }
            self.slots[row][column] = Slot::Covered;
        }
        self.slots[area.rows.start][area.columns.start] = Slot::Cell {
            text: texts.join(" "),
            rowspan: area.rows.len(),
            colspan: area.columns.len(),
        };
        Ok(area)
    }

    /// Every merged cell of the area as single cells; the text stays in the first.
    pub fn split(&mut self, area: Area) -> Result<(), TableProblem> {
        let area = self.expand(area);
        let merged: Vec<Area> = places(&area)
            .filter_map(|(row, column)| match &self.slots[row][column] {
                Slot::Cell {
                    rowspan, colspan, ..
                } if rowspan * colspan > 1 => Some(self.cell_area(row, column)),
                _ => None,
            })
            .collect();
        if merged.is_empty() {
            return Err(TableProblem::NothingMerged);
        }
        for cell in merged {
            for (row, column) in places(&cell) {
                match &mut self.slots[row][column] {
                    Slot::Cell {
                        rowspan, colspan, ..
                    } => (*rowspan, *colspan) = (1, 1),
                    slot => *slot = Slot::empty(""),
                }
            }
        }
        Ok(())
    }

    /// A row under the area, in the header when the area is in it.
    pub fn insert_row(&mut self, area: Area, header: &str) {
        let area = self.expand(area);
        let head = area.rows.end <= self.head_rows;
        self.insert_row_at(area.rows.end, head, header);
    }

    pub fn delete_rows(&mut self, area: Area) -> Result<(), TableProblem> {
        let area = self.expand(area);
        if area.rows.len() >= self.rows() {
            return Err(TableProblem::LastRow);
        }
        for row in area.rows.rev() {
            self.delete_row_at(row);
        }
        Ok(())
    }

    /// A column right of the area; its header cells say `header`.
    pub fn insert_column(&mut self, area: Area, header: &str) {
        let area = self.expand(area);
        self.insert_column_at(area.columns.end, header);
    }

    pub fn delete_columns(&mut self, area: Area) -> Result<(), TableProblem> {
        let area = self.expand(area);
        if area.columns.len() >= self.columns() {
            return Err(TableProblem::LastColumn);
        }
        for column in area.columns.rev() {
            self.delete_column_at(column);
        }
        Ok(())
    }

    /// The table this big — rows and columns come and go at the end of the header, the body
    /// and the rows. New header cells say `header`. At least one row and one column stay.
    pub fn resize(&mut self, columns: usize, head_rows: usize, body_rows: usize, header: &str) {
        let columns = columns.max(1);
        while self.columns() < columns {
            self.insert_column_at(self.columns(), header);
        }
        while self.columns() > columns {
            self.delete_column_at(self.columns() - 1);
        }
        while self.head_rows < head_rows {
            self.insert_row_at(self.head_rows, true, header);
        }
        while self.head_rows > head_rows && self.rows() > 1 {
            self.delete_row_at(self.head_rows - 1);
        }
        while self.body_rows() < body_rows {
            self.insert_row_at(self.rows(), false, header);
        }
        while self.body_rows() > body_rows && self.rows() > 1 {
            self.delete_row_at(self.rows() - 1);
        }
    }

    /// Where the cell taking this place starts.
    fn owner(&self, row: usize, column: usize) -> (usize, usize) {
        for start_row in (0..=row).rev() {
            for start_column in (0..=column).rev() {
                if let Slot::Cell {
                    rowspan, colspan, ..
                } = self.slots[start_row][start_column]
                    && start_row + rowspan > row
                    && start_column + colspan > column
                {
                    return (start_row, start_column);
                }
            }
        }
        (row, column)
    }

    /// The area of the cell taking this place.
    fn cell_area(&self, row: usize, column: usize) -> Area {
        let (start_row, start_column) = self.owner(row, column);
        match self.slots[start_row][start_column] {
            Slot::Cell {
                rowspan, colspan, ..
            } => Area {
                rows: start_row..start_row + rowspan,
                columns: start_column..start_column + colspan,
            },
            Slot::Covered => Area::between((row, column), (row, column)),
        }
    }

    fn span_mut(&mut self, (row, column): (usize, usize)) -> Option<(&mut usize, &mut usize)> {
        match &mut self.slots[row][column] {
            Slot::Cell {
                rowspan, colspan, ..
            } => Some((rowspan, colspan)),
            Slot::Covered => None,
        }
    }

    /// A row at `index`; a cell spanning over the place gets longer instead.
    fn insert_row_at(&mut self, index: usize, head: bool, header: &str) {
        let text = if head { header } else { "" };
        let mut longer = Vec::new();
        let row = (0..self.columns())
            .map(|column| {
                if index > 0 && index < self.rows() {
                    let (start_row, start_column) = self.owner(index, column);
                    if start_row < index {
                        if start_column == column {
                            longer.push((start_row, start_column));
                        }
                        return Slot::Covered;
                    }
                }
                Slot::empty(text)
            })
            .collect();
        for start in longer {
            if let Some((rowspan, _)) = self.span_mut(start) {
                *rowspan += 1;
            }
        }
        self.slots.insert(index, row);
        if head {
            self.head_rows += 1;
        }
    }

    fn delete_row_at(&mut self, index: usize) {
        for column in 0..self.columns() {
            match self.slots[index][column].clone() {
                // the cell goes on from the row under
                Slot::Cell {
                    text,
                    rowspan,
                    colspan,
                } if rowspan > 1 => {
                    self.slots[index + 1][column] = Slot::Cell {
                        text,
                        rowspan: rowspan - 1,
                        colspan,
                    };
                }
                Slot::Cell { .. } => {}
                Slot::Covered => {
                    let start = self.owner(index, column);
                    if start.0 < index
                        && start.1 == column
                        && let Some((rowspan, _)) = self.span_mut(start)
                    {
                        *rowspan -= 1;
                    }
                }
            }
        }
        self.slots.remove(index);
        if index < self.head_rows {
            self.head_rows -= 1;
        }
    }

    /// A column at `index`; a cell spanning over the place gets wider instead.
    fn insert_column_at(&mut self, index: usize, header: &str) {
        let mut wider = Vec::new();
        let mut inserted = Vec::with_capacity(self.rows());
        for row in 0..self.rows() {
            if index > 0 && index < self.columns() {
                let (start_row, start_column) = self.owner(row, index);
                if start_column < index {
                    if start_row == row {
                        wider.push((start_row, start_column));
                    }
                    inserted.push(Slot::Covered);
                    continue;
                }
            }
            inserted.push(Slot::empty(if row < self.head_rows { header } else { "" }));
        }
        for start in wider {
            if let Some((_, colspan)) = self.span_mut(start) {
                *colspan += 1;
            }
        }
        for (row, slot) in inserted.into_iter().enumerate() {
            self.slots[row].insert(index, slot);
        }
        if index < self.align.len() {
            self.align.insert(index, Align::None);
        }
    }

    fn delete_column_at(&mut self, index: usize) {
        for row in 0..self.rows() {
            match self.slots[row][index].clone() {
                // the cell goes on from the column on the right
                Slot::Cell {
                    text,
                    rowspan,
                    colspan,
                } if colspan > 1 => {
                    self.slots[row][index + 1] = Slot::Cell {
                        text,
                        rowspan,
                        colspan: colspan - 1,
                    };
                }
                Slot::Cell { .. } => {}
                Slot::Covered => {
                    let start = self.owner(row, index);
                    if start.1 < index
                        && start.0 == row
                        && let Some((_, colspan)) = self.span_mut(start)
                    {
                        *colspan -= 1;
                    }
                }
            }
        }
        for row in &mut self.slots {
            row.remove(index);
        }
        if index < self.align.len() {
            self.align.remove(index);
        }
    }
}

/// The places of the area, row by row.
fn places(area: &Area) -> impl Iterator<Item = (usize, usize)> + use<> {
    let columns = area.columns.clone();
    area.rows
        .clone()
        .flat_map(move |row| columns.clone().map(move |column| (row, column)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> Grid {
        Grid::from_table(&Table::parse(text).unwrap())
    }

    fn written(grid: &Grid) -> String {
        grid.to_table().write()
    }

    fn area(rows: Range<usize>, columns: Range<usize>) -> Area {
        Area { rows, columns }
    }

    #[test]
    fn new_table_with_a_header() {
        let grid = Grid::new(2, 1, 2, "Nagłówek");
        assert_eq!(
            written(&grid),
            "| Nagłówek | Nagłówek |\n\
             | -------- | -------- |\n\
             |          |          |\n\
             |          |          |"
        );
        assert_eq!(written(&Grid::new(0, 0, 0, "x")), "| --- |\n|     |");
    }

    #[test]
    fn merging_takes_whole_cells_and_joins_texts() {
        let mut grid = Grid::new(3, 1, 1, "Nagłówek");
        assert_eq!(grid.merge(area(0..1, 0..3)), Ok(area(0..1, 0..3)));
        assert_eq!(
            written(&grid),
            "| Nagłówek      |||\n| --- | --- | --- |\n|     |     |     |"
        );
        // a click in the merged cell and under it: both rows, all three columns
        let mut grid = parsed("| a || b |\n| c | d | e |\n|---|---|---|\n| 1 | 2 | 3 |");
        assert_eq!(grid.expand(area(0..2, 1..2)), area(0..2, 0..2));
        assert_eq!(grid.merge(area(0..2, 1..2)), Ok(area(0..2, 0..2)));
        assert_eq!(
            grid.to_table().rows[0][0],
            Cell {
                column: 0,
                colspan: 2,
                rowspan: 2,
                text: "a c d".to_string()
            }
        );
        assert_eq!(
            grid.merge(area(1..3, 2..3)),
            Err(TableProblem::AcrossHeader)
        );
        assert_eq!(grid.merge(area(1..2, 1..2)), Err(TableProblem::OneCell));
    }

    #[test]
    fn splitting_leaves_the_text_in_the_first_cell() {
        let mut grid = parsed("| a || b |\n| ^^ || c |\n|---|---|---|");
        assert_eq!(grid.split(area(1..2, 1..2)), Ok(()));
        assert_eq!(
            written(&grid),
            "| a   |     | b   |\n|     |     | c   |\n| --- | --- | --- |"
        );
        assert_eq!(
            grid.split(area(0..1, 0..1)),
            Err(TableProblem::NothingMerged)
        );
    }

    #[test]
    fn rows_through_merged_cells() {
        let mut grid = parsed("| a | b |\n|---|---|\n| 1 | 2 |\n| ^^ | 3 |\n| 4 | 5 |");
        // inside the cell spanning two rows it gets longer
        grid.insert_row(area(1..2, 1..2), "");
        assert_eq!(
            written(&grid),
            "| a   | b   |\n| --- | --- |\n| 1   | 2   |\n| ^^  |     |\n| ^^  | 3   |\n| 4   | 5   |"
        );
        // the row where it starts goes — it starts in the next one
        grid.delete_rows(area(1..2, 1..2)).unwrap();
        assert_eq!(
            written(&grid),
            "| a   | b   |\n| --- | --- |\n| 1   |     |\n| ^^  | 3   |\n| 4   | 5   |"
        );
        grid.delete_rows(area(2..3, 1..2)).unwrap();
        assert_eq!(
            written(&grid),
            "| a   | b   |\n| --- | --- |\n| 1   |     |\n| 4   | 5   |"
        );
        // a header row in the header, with the header's text
        grid.insert_row(area(0..1, 0..1), "Nagłówek");
        assert_eq!(grid.head_rows(), 2);
        assert_eq!(
            grid.delete_rows(area(0..4, 0..1)),
            Err(TableProblem::LastRow)
        );
    }

    #[test]
    fn columns_through_merged_cells() {
        let mut grid = parsed("| T ||\n|---|---|\n| 1 | 2 |");
        grid.insert_column(area(1..2, 0..1), "Nagłówek");
        assert_eq!(
            written(&grid),
            "| T             |||\n| --- | --- | --- |\n| 1   |     | 2   |"
        );
        grid.delete_columns(area(1..2, 0..1)).unwrap();
        assert_eq!(
            written(&grid),
            "| T        ||\n| --- | --- |\n|     | 2   |"
        );
        assert_eq!(
            grid.delete_columns(area(0..1, 0..2)),
            Err(TableProblem::LastColumn)
        );
        // at the edge a new column is a column of its own, with the header's text
        grid.insert_column(area(1..2, 1..2), "Nagłówek");
        assert_eq!(
            written(&grid),
            "| T        || Nagłówek |\n| --- | --- | -------- |\n|     | 2   |          |"
        );
    }

    #[test]
    fn resized_at_the_ends() {
        let mut grid = parsed("| a || b |\n|:-:|---|---|\n| 1 | 2 | 3 |");
        grid.resize(2, 2, 2, "N");
        assert_eq!(
            written(&grid),
            "| a        ||\n| N   | N   |\n| :-: | --- |\n| 1   | 2   |\n|     |     |"
        );
        grid.resize(2, 0, 0, "N");
        assert_eq!((grid.head_rows(), grid.rows()), (0, 1));
    }

    #[test]
    fn a_broken_table_still_makes_a_grid() {
        let table = Table {
            head_rows: 5,
            rows: vec![
                vec![Cell {
                    column: 0,
                    colspan: 9,
                    rowspan: 1,
                    text: "a".to_string(),
                }],
                vec![Cell::new(1, "b")],
            ],
            align: Vec::new(),
        };
        let grid = Grid::from_table(&table);
        assert_eq!((grid.rows(), grid.columns(), grid.head_rows()), (2, 9, 2));
        assert_eq!(grid.cells(1).len(), 9);
    }
}
