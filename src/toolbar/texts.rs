use crate::edit::{Problem, table::TableProblem};

/// The label of a button and its tooltip.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ButtonText {
    pub label: &'static str,
    pub title: &'static str,
}

/// What the toolbar says: labels, tooltips, panel fields and messages.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Texts {
    /// The name of the row of buttons, for screen readers.
    pub toolbar: &'static str,
    pub bold: ButtonText,
    pub italic: ButtonText,
    pub strikethrough: ButtonText,
    pub underline: ButtonText,
    /// The tooltip of the heading button; its label is `H` and the level.
    pub heading: &'static str,
    /// The tooltip of the quotation button; its label is the marks.
    pub quote: &'static str,
    pub block_quote: ButtonText,
    pub color: ButtonText,
    pub link: ButtonText,
    pub table: ButtonText,
    pub code: ButtonText,
    pub image: ButtonText,

    pub color_number: &'static str,
    pub color_placeholder: &'static str,
    /// Applies the typed colour number.
    pub apply: &'static str,
    pub no_color: &'static str,
    pub link_url: &'static str,
    pub link_text: &'static str,
    pub image_url: &'static str,
    /// The button by the image address that calls
    /// [`Toolbar::on_find_image`](crate::Toolbar::on_find_image) — only with it.
    pub image_find: ButtonText,
    pub image_caption: &'static str,
    pub image_width: &'static str,
    pub image_align: &'static str,
    pub align_left: &'static str,
    pub align_center: &'static str,
    pub align_right: &'static str,
    /// Under the image fields.
    pub image_hint: &'static str,
    /// Over the field of the block quote panel.
    pub block_quote_text: &'static str,
    pub insert: &'static str,
    pub cancel: &'static str,

    pub table_columns: &'static str,
    pub table_head_rows: &'static str,
    pub table_rows: &'static str,
    /// The name of the grid of cells, for screen readers.
    pub table_grid: &'static str,
    /// Words of a cell's name for screen readers: "row 2, column 3".
    pub table_row: &'static str,
    pub table_column: &'static str,
    pub table_merge: &'static str,
    pub table_split: &'static str,
    pub table_add_row: &'static str,
    pub table_remove_row: &'static str,
    pub table_add_column: &'static str,
    pub table_remove_column: &'static str,
    /// In place of [`Texts::insert`] when the panel changes the table with the caret.
    pub table_change: &'static str,
    /// Under the grid.
    pub table_hint: &'static str,

    pub no_selection: &'static str,
    pub in_code: &'static str,
    pub in_html: &'static str,
    pub several_paragraphs: &'static str,
    pub bad_url: &'static str,
    pub bad_image_url: &'static str,
    pub nothing_to_change: &'static str,
    pub no_quotation: &'static str,
    pub quotation_too_long: &'static str,
    pub bad_color: &'static str,
    pub too_long: &'static str,
    /// A button for the selected cells, and none is selected.
    pub table_no_cell: &'static str,
    pub table_across_header: &'static str,
    pub table_one_cell: &'static str,
    pub table_nothing_merged: &'static str,
    pub table_last_row: &'static str,
    pub table_last_column: &'static str,
}

impl Default for Texts {
    fn default() -> Self {
        Self::english()
    }
}

impl Texts {
    pub fn english() -> Self {
        Self {
            toolbar: "Formatting",
            bold: ButtonText {
                label: "B",
                title: "Bold",
            },
            italic: ButtonText {
                label: "I",
                title: "Italic",
            },
            strikethrough: ButtonText {
                label: "S",
                title: "Strikethrough",
            },
            underline: ButtonText {
                label: "U",
                title: "Underline",
            },
            heading: "Heading",
            quote: "Quotation marks — nested ones inside a quotation",
            block_quote: ButtonText {
                label: "Quote",
                title: "A quotation set apart from the text — paste the words you answer",
            },
            color: ButtonText {
                label: "Colour",
                title: "Text colour",
            },
            link: ButtonText {
                label: "Link",
                title: "Link",
            },
            table: ButtonText {
                label: "Table",
                title: "Table — a new one, or changes to the one with the caret; select lines \
                    copied from a spreadsheet to turn them into one",
            },
            code: ButtonText {
                label: "Code",
                title: "Code in a frame, shown as it is written",
            },
            image: ButtonText {
                label: "Image",
                title: "Image",
            },

            color_number: "Colour number",
            color_placeholder: "#336699",
            apply: "Apply",
            no_color: "No colour",
            link_url: "Address",
            link_text: "Text",
            image_url: "Image address",
            image_find: ButtonText {
                label: "Choose…",
                title: "Choose one of the site's images",
            },
            image_caption: "Caption (optional)",
            image_width: "Width",
            image_align: "Position",
            align_left: "left",
            align_center: "centre",
            align_right: "right",
            image_hint: "Text flows round an image on the left or right — at 300 or 350 px there's \
                room for it.",
            block_quote_text: "Paste the quotation",
            insert: "Insert",
            cancel: "Cancel",

            table_columns: "Columns",
            table_head_rows: "Header rows",
            table_rows: "Rows",
            table_grid: "Table layout",
            table_row: "row",
            table_column: "column",
            table_merge: "Merge",
            table_split: "Split",
            table_add_row: "+ row",
            table_remove_row: "− row",
            table_add_column: "+ column",
            table_remove_column: "− column",
            table_change: "Change the table",
            table_hint: "Click a cell, then another — all the cells between them get selected. \
                In the text, || joins a cell to the one on its left, and ^^ to the one above.",

            no_selection: "Select the text first.",
            in_code: "This is a code block — it shows as it is written, without formatting.",
            in_html: "This is HTML, e.g. an image's caption — Markdown doesn't work inside it.",
            several_paragraphs: "Select text within one paragraph.",
            bad_url: "A link needs an address such as https://example.com.",
            bad_image_url: "An image address starts with https:// — or it's a path on this site.",
            nothing_to_change: "There's nothing to change here.",
            no_quotation: "Paste the quotation first.",
            quotation_too_long: "The quotation is too long.",
            bad_color: "A colour number is # and 3 or 6 hexadecimal digits, e.g. #336699.",
            too_long: "That wouldn't fit within the field's limit of characters.",
            table_no_cell: "Click a cell of the grid first.",
            table_across_header: "Header cells don't merge with the cells under the header.",
            table_one_cell: "To merge, select two cells or more: click one, then another.",
            table_nothing_merged: "There are no merged cells in the selection.",
            table_last_row: "A table needs at least one row.",
            table_last_column: "A table needs at least one column.",
        }
    }

    pub fn polish() -> Self {
        Self {
            toolbar: "Formatowanie",
            bold: ButtonText {
                label: "B",
                title: "Pogrubienie",
            },
            italic: ButtonText {
                label: "I",
                title: "Kursywa",
            },
            strikethrough: ButtonText {
                label: "S",
                title: "Przekreślenie",
            },
            underline: ButtonText {
                label: "U",
                title: "Podkreślenie",
            },
            heading: "Śródtytuł",
            quote: "Cudzysłów „” — w cudzysłowie »«",
            block_quote: ButtonText {
                label: "Cytat",
                title: "Cytat w ramce, oddzielony od tekstu — wklej słowa, na które odpowiadasz",
            },
            color: ButtonText {
                label: "Kolor",
                title: "Kolor tekstu",
            },
            link: ButtonText {
                label: "Link",
                title: "Link",
            },
            table: ButtonText {
                label: "Tabela",
                title: "Tabela — nowa albo zmiana tej, w której stoi kursor; linie skopiowane \
                    z arkusza zaznacz, żeby z nich ją zrobić",
            },
            code: ButtonText {
                label: "Kod",
                title: "Kod w ramce — pokaże się tak, jak jest napisany",
            },
            image: ButtonText {
                label: "Obrazek",
                title: "Obrazek",
            },

            color_number: "Numer koloru",
            color_placeholder: "#285C81",
            apply: "Zastosuj",
            no_color: "Bez koloru",
            link_url: "Adres",
            link_text: "Tekst linku",
            image_url: "Adres obrazka",
            image_find: ButtonText {
                label: "Wybierz…",
                title: "Wybierz jeden z obrazków strony",
            },
            image_caption: "Podpis (nieobowiązkowy)",
            image_width: "Szerokość",
            image_align: "Położenie",
            align_left: "po lewej",
            align_center: "na środku",
            align_right: "po prawej",
            image_hint: "Tekst opływa obrazek po lewej albo po prawej — przy 300 albo 350 px \
                zostaje mu na to miejsce.",
            block_quote_text: "Wklej cytat",
            insert: "Wstaw",
            cancel: "Anuluj",

            table_columns: "Kolumny",
            table_head_rows: "Wiersze nagłówka",
            table_rows: "Wiersze",
            table_grid: "Układ tabeli",
            table_row: "wiersz",
            table_column: "kolumna",
            table_merge: "Scal",
            table_split: "Rozdziel",
            table_add_row: "+ wiersz",
            table_remove_row: "− wiersz",
            table_add_column: "+ kolumna",
            table_remove_column: "− kolumna",
            table_change: "Zmień tabelę",
            table_hint: "Kliknij komórkę, a potem drugą — zaznaczysz wszystkie między nimi. \
                W tekście || dokleja komórkę do tej z lewej, a ^^ — do tej powyżej.",

            no_selection: "Najpierw zaznacz tekst.",
            in_code: "To blok kodu — pokazuje się tak, jak jest napisany, bez formatowania.",
            in_html: "To HTML, np. podpis obrazka — Markdown w nim nie działa.",
            several_paragraphs: "Zaznacz tekst w jednym akapicie.",
            bad_url: "Link potrzebuje adresu, np. https://example.com.",
            bad_image_url: "Adres obrazka zaczyna się od https:// — albo jest ścieżką na tej \
                stronie, np. /obrazki/….",
            nothing_to_change: "Tu nie ma czego zmieniać.",
            no_quotation: "Najpierw wklej cytat.",
            quotation_too_long: "Cytat jest za długi.",
            bad_color: "Numer koloru to # i 3 albo 6 cyfr szesnastkowych, np. #285C81.",
            too_long: "To się nie zmieści w limicie znaków pola.",
            table_no_cell: "Najpierw kliknij komórkę w siatce.",
            table_across_header: "Komórek nagłówka nie da się scalić z komórkami pod nim.",
            table_one_cell: "Do scalenia zaznacz co najmniej dwie komórki: kliknij jedną, \
                a potem drugą.",
            table_nothing_merged: "W zaznaczeniu nie ma scalonych komórek.",
            table_last_row: "Tabela musi mieć choć jeden wiersz.",
            table_last_column: "Tabela musi mieć choć jedną kolumnę.",
        }
    }

    /// The message about a problem.
    pub fn problem(&self, problem: Problem) -> &'static str {
        match problem {
            Problem::NoSelection => self.no_selection,
            Problem::InCode => self.in_code,
            Problem::InHtml => self.in_html,
            Problem::SeveralParagraphs => self.several_paragraphs,
            Problem::BadUrl => self.bad_url,
            Problem::BadImageUrl => self.bad_image_url,
            Problem::NothingToChange => self.nothing_to_change,
            Problem::NoQuotation => self.no_quotation,
            Problem::QuotationTooLong => self.quotation_too_long,
        }
    }

    /// The message about a problem of the table panel.
    pub fn table_problem(&self, problem: TableProblem) -> &'static str {
        match problem {
            TableProblem::AcrossHeader => self.table_across_header,
            TableProblem::OneCell => self.table_one_cell,
            TableProblem::NothingMerged => self.table_nothing_merged,
            TableProblem::LastRow => self.table_last_row,
            TableProblem::LastColumn => self.table_last_column,
        }
    }
}
