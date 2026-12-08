use std::rc::Rc;

use super::*;

const MD: Syntax = Syntax::Markdown;
const HTML: Syntax = Syntax::Html;

fn options() -> EditOptions {
    EditOptions {
        heading_text: Some(Rc::new(|text: &str, _| text.to_uppercase())),
        image: ImageOptions {
            class: "fig".to_string(),
            ..ImageOptions::default()
        },
        ..EditOptions::polish()
    }
}

/// `input` with the selection between ‹ and ›; the result shows the new selection the same way.
fn run(tool: Tool, syntax: Syntax, input: &str) -> Result<String, Problem> {
    let start = input.find('‹').expect("‹ in the input");
    let text = input.replacen('‹', "", 1);
    let end = text.find('›').expect("› in the input");
    let text = text.replacen('›', "", 1);
    let edit = apply(&tool, syntax, &options(), &text, start..end)?;
    let new = edit.apply_to(&text);
    Ok(format!(
        "{}‹{}›{}",
        &new[..edit.select.start],
        &new[edit.select.clone()],
        &new[edit.select.end..]
    ))
}

fn md(tool: Tool, input: &str) -> String {
    run(tool, MD, input).unwrap()
}

fn html(tool: Tool, input: &str) -> String {
    run(tool, HTML, input).unwrap()
}

fn link(url: &str, text: &str) -> Tool {
    Tool::Link {
        url: url.to_string(),
        text: text.to_string(),
    }
}

fn image(url: &str, caption: &str, width: u32, align: Align) -> Tool {
    Tool::Image(Image {
        url: url.to_string(),
        width,
        align,
        caption: caption.to_string(),
    })
}

// --- bold, italic, strikethrough, underline -------------------------------------------------------

#[test]
fn markers_around_the_selection() {
    assert_eq!(md(Tool::Bold, "Ala ‹ma› kota"), "Ala **‹ma›** kota");
    assert_eq!(md(Tool::Italic, "Ala ‹ma› kota"), "Ala *‹ma›* kota");
    assert_eq!(
        md(Tool::Strikethrough, "Ala ‹ma› kota"),
        "Ala ~~‹ma›~~ kota"
    );
    assert_eq!(md(Tool::Underline, "Ala ‹ma› kota"), "Ala <u>‹ma›</u> kota");
    assert_eq!(
        html(Tool::Bold, "Ala ‹ma› kota"),
        "Ala <strong>‹ma›</strong> kota"
    );
    assert_eq!(
        html(Tool::Italic, "Ala ‹ma› kota"),
        "Ala <em>‹ma›</em> kota"
    );
    assert_eq!(
        html(Tool::Strikethrough, "Ala ‹ma› kota"),
        "Ala <del>‹ma›</del> kota"
    );
}

#[test]
fn spaces_stay_outside_the_markers() {
    assert_eq!(md(Tool::Bold, "Ala‹ ma ›kota"), "Ala **‹ma›** kota");
}

#[test]
fn second_click_takes_the_markers_away() {
    assert_eq!(md(Tool::Bold, "Ala **‹ma›** kota"), "Ala ‹ma› kota");
    assert_eq!(md(Tool::Bold, "Ala ‹**ma**› kota"), "Ala ‹ma› kota");
    assert_eq!(md(Tool::Italic, "Ala *‹ma›* kota"), "Ala ‹ma› kota");
    assert_eq!(
        md(Tool::Strikethrough, "Ala ~~‹ma›~~ kota"),
        "Ala ‹ma› kota"
    );
    assert_eq!(md(Tool::Underline, "Ala <u>‹ma›</u> kota"), "Ala ‹ma› kota");
    assert_eq!(html(Tool::Bold, "Ala <b>‹ma›</b> kota"), "Ala ‹ma› kota");
    assert_eq!(
        html(Tool::Strikethrough, "Ala ‹<s>ma</s>› kota"),
        "Ala ‹ma› kota"
    );
    // the HTML put where Markdown wouldn't work goes away the same way
    assert_eq!(md(Tool::Bold, "a<strong>‹„b”›</strong>c"), "a‹„b”›c");
}

#[test]
fn italic_and_bold_together() {
    assert_eq!(md(Tool::Italic, "**‹ma›**"), "***‹ma›***");
    assert_eq!(md(Tool::Italic, "***‹ma›***"), "**‹ma›**");
    assert_eq!(md(Tool::Bold, "***‹ma›***"), "*‹ma›*");
    // italic is no bold, and bold is no italic
    assert_eq!(md(Tool::Bold, "*‹ma›*"), "***‹ma›***");
    assert_eq!(md(Tool::Italic, "‹**ma**›"), "*‹**ma**›*");
}

#[test]
fn every_line_of_the_selection() {
    assert_eq!(
        md(Tool::Bold, "‹raz\n\n- dwa\n> trzy›"),
        "**‹raz**\n\n- **dwa**\n> **trzy›**"
    );
    assert_eq!(
        md(Tool::Italic, "## ‹Tytuł\nakapit›"),
        "## *‹Tytuł*\n*akapit›*"
    );
    // a line already marked stays as it is while the others get the markers
    assert_eq!(md(Tool::Bold, "‹**raz**\ndwa›"), "‹**raz**\n**dwa›**");
}

#[test]
fn html_lines_keep_their_block_tags_outside() {
    assert_eq!(
        html(Tool::Italic, "‹<p>Akapit</p>›"),
        "<p><em>‹Akapit›</em></p>"
    );
    assert_eq!(
        html(Tool::Bold, "<li>‹raz›</li>"),
        "<li><strong>‹raz›</strong></li>"
    );
}

#[test]
fn selection_ends_are_moved_out_of_tags() {
    assert_eq!(
        html(Tool::Bold, "<font ‹color›=\"red\">Konto</font>"),
        "<strong>‹<font color=\"red\">›</strong>Konto</font>"
    );
    assert_eq!(
        html(Tool::Bold, "<a href=\"/‹wpis/\">wpis</a>› dalej"),
        "<strong>‹<a href=\"/wpis/\">wpis</a>›</strong> dalej"
    );
    assert_eq!(
        md(Tool::Bold, "Ala <span style=\"color: #‹d40000\">ma›</span>"),
        "Ala **‹<span style=\"color: #d40000\">ma›**</span>"
    );
}

#[test]
fn nothing_selected_gives_a_pair_to_type_into() {
    assert_eq!(md(Tool::Bold, "Ala ‹›kota"), "Ala **‹›**kota");
    // clicked again, the empty pair goes away
    assert_eq!(md(Tool::Bold, "Ala **‹›**kota"), "Ala ‹›kota");
    assert_eq!(html(Tool::Underline, "‹›"), "<u>‹›</u>");
    assert_eq!(html(Tool::Underline, "<u>‹›</u>"), "‹›");
}

#[test]
fn code_stays_as_written() {
    assert_eq!(run(Tool::Bold, MD, "```\n‹kod›\n```"), Err(Problem::InCode));
    assert_eq!(run(Tool::Bold, MD, "    ‹kod›"), Err(Problem::InCode));
    assert_eq!(run(Tool::Bold, MD, "```\n‹›\n```"), Err(Problem::InCode));
    assert_eq!(
        run(Tool::Bold, HTML, "<pre>‹kod›</pre>"),
        Err(Problem::InCode)
    );
    // text next to code — only the text
    assert_eq!(
        md(Tool::Bold, "‹tekst\n```\nkod›\n```"),
        "**‹tekst›**\n```\nkod\n```"
    );
}

#[test]
fn table_cells_but_not_their_borders() {
    assert_eq!(
        md(Tool::Bold, "| a | b |\n|---|---|\n| ‹c› | d |"),
        "| a | b |\n|---|---|\n| **‹c›** | d |"
    );
    assert_eq!(
        run(Tool::Bold, MD, "| a | b |\n|---|---|\n| ‹c | d› |"),
        Err(Problem::NoSelection)
    );
}

#[test]
fn raw_html_blocks_are_left_alone() {
    // Markdown would show there as it is written — the toolbar says so
    let div = |inner: &str| format!("<div>\n{inner}\n</div>");
    assert_eq!(run(Tool::Bold, MD, &div("‹tekst›")), Err(Problem::InHtml));
    assert_eq!(run(Tool::Bold, MD, &div("te‹›kst")), Err(Problem::InHtml));
    assert_eq!(
        run(Tool::Heading, MD, &div("‹tekst›")),
        Err(Problem::InHtml)
    );
    assert_eq!(
        run(link("https://example.com", ""), MD, &div("‹tekst›")),
        Err(Problem::InHtml)
    );
}

#[test]
fn html_where_markdown_would_not_parse() {
    // a letter outside and a quotation mark inside — `**` wouldn't open bold there
    assert_eq!(md(Tool::Bold, "a‹„b”›c"), "a<strong>‹„b”›</strong>c");
    assert_eq!(md(Tool::Bold, "a ‹„b”› c"), "a **‹„b”›** c");
}

#[test]
fn polish_letters_crlf_and_character_boundaries() {
    assert_eq!(
        md(Tool::Bold, "‹zażółć\r\ngęślą›"),
        "**‹zażółć**\r\n**gęślą›**"
    );
    // a selection inside a character is moved onto its boundaries
    let edit = apply(&Tool::Bold, MD, &options(), "aż", 2..3).unwrap();
    assert_eq!(edit.apply_to("aż"), "a**ż**");
}

// --- headings -----------------------------------------------------------------------------------

#[test]
fn heading_with_the_text_changed() {
    assert_eq!(
        md(Tool::Heading, "Wstęp\n\n‹Śródtytuł›\n\nTekst"),
        "Wstęp\n\n## ‹ŚRÓDTYTUŁ›\n\nTekst"
    );
    // in place of another level and of a line in bold
    assert_eq!(md(Tool::Heading, "### ‹Tytuł›"), "## ‹TYTUŁ›");
    assert_eq!(md(Tool::Heading, "**‹Tytuł›**"), "## ‹TYTUŁ›");
    // the caret is enough
    assert_eq!(md(Tool::Heading, "Tytuł‹›"), "## ‹TYTUŁ›");
    // the quote marker stays
    assert_eq!(md(Tool::Heading, "> ‹Tytuł›"), "> ## ‹TYTUŁ›");
    // the underline goes, or it would make a heading of its own kind
    assert_eq!(
        md(Tool::Heading, "‹Tytuł›\n---\n\nTekst"),
        "## ‹TYTUŁ›\n\nTekst"
    );
    assert_eq!(html(Tool::Heading, "<p>‹Tytuł›</p>"), "<h2>‹TYTUŁ›</h2>");
    assert_eq!(html(Tool::Heading, "<h3>‹Tytuł›</h3>"), "<h2>‹TYTUŁ›</h2>");
    assert_eq!(
        html(Tool::Heading, "<strong>‹Tytuł›</strong>"),
        "<h2>‹TYTUŁ›</h2>"
    );
}

#[test]
fn heading_on_an_empty_line_waits_for_its_text() {
    assert_eq!(md(Tool::Heading, "Tekst\n\n‹›"), "Tekst\n\n## ‹›");
    assert_eq!(html(Tool::Heading, "‹›"), "<h2>‹›</h2>");
    assert_eq!(
        run(Tool::Heading, MD, "```\n‹kod›\n```"),
        Err(Problem::InCode)
    );
}

#[test]
fn heading_without_a_changed_text() {
    let options = EditOptions::default();
    let edit = apply(&Tool::Heading, MD, &options, "Tytuł", 0..0).unwrap();
    assert_eq!(edit.apply_to("Tytuł"), "## Tytuł");
}

// --- quotation marks ---------------------------------------------------------------------------

#[test]
fn quotation_marks() {
    assert_eq!(md(Tool::Quote, "Powiedział ‹tak›."), "Powiedział „‹tak›”.");
    // in a quotation — the inner marks
    assert_eq!(
        md(Tool::Quote, "„Mówił ‹tak› i wyszedł”"),
        "„Mówił »‹tak›« i wyszedł”"
    );
    // a selection with a quotation in it gets the outer marks, the one inside — the inner ones
    assert_eq!(
        md(Tool::Quote, "‹Mówił „tak” i wyszedł›"),
        "„‹Mówił »tak« i wyszedł›”"
    );
    // a quotation closed earlier doesn't count, also when closed with “ as often in Polish
    assert_eq!(md(Tool::Quote, "„Raz” i ‹dwa›"), "„Raz” i „‹dwa›”");
    assert_eq!(md(Tool::Quote, "„Raz“ i ‹dwa›"), "„Raz“ i „‹dwa›”");
    // nothing selected — a pair to type into
    assert_eq!(md(Tool::Quote, "Słowo ‹›"), "Słowo „‹›”");
}

#[test]
fn second_click_takes_the_quotation_marks_away() {
    assert_eq!(md(Tool::Quote, "„‹tak›”"), "‹tak›");
    assert_eq!(md(Tool::Quote, "„‹›”"), "‹›");
    assert_eq!(
        md(Tool::Quote, "‹„Mówił »tak« i wyszedł”›"),
        "‹Mówił „tak” i wyszedł›"
    );
    assert_eq!(
        md(Tool::Quote, "„Mówił »‹tak›« i wyszedł”"),
        "„Mówił ‹tak› i wyszedł”"
    );
}

#[test]
fn quotation_marks_within_a_paragraph() {
    assert_eq!(
        run(Tool::Quote, MD, "‹raz\n\ndwa›"),
        Err(Problem::SeveralParagraphs)
    );
    // a quotation left open in the previous paragraph doesn't count
    assert_eq!(md(Tool::Quote, "„Raz\n\n‹dwa›"), "„Raz\n\n„‹dwa›”");
    // a line break within a paragraph is fine
    assert_eq!(md(Tool::Quote, "‹raz\ndwa›"), "„‹raz\ndwa›”");
}

fn guillemets() -> Tool {
    Tool::Wrap {
        open: '»',
        close: '«',
    }
}

#[test]
fn a_pair_of_marks_round_the_selection() {
    assert_eq!(md(guillemets(), "Powiedział ‹tak›."), "Powiedział »‹tak›«.");
    // without nesting — the marks of the button also in a quotation
    assert_eq!(md(guillemets(), "„Mówił ‹tak›”"), "„Mówił »‹tak›«”");
    assert_eq!(md(guillemets(), "Słowo ‹›"), "Słowo »‹›«");
    // a second click takes them away
    assert_eq!(md(guillemets(), "»‹tak›«"), "‹tak›");
    assert_eq!(md(guillemets(), "‹»tak«›"), "‹tak›");
    assert_eq!(
        run(guillemets(), MD, "‹raz\n\ndwa›"),
        Err(Problem::SeveralParagraphs)
    );
    assert_eq!(
        run(guillemets(), MD, "```\n‹kod›\n```"),
        Err(Problem::InCode)
    );
}

fn block_quote(quotation: &str) -> Tool {
    Tool::BlockQuote(quotation.to_string())
}

#[test]
fn a_quotation_set_apart() {
    // the answer starts under it
    assert_eq!(
        html(block_quote(" Było tak <b>i</b> &\nnie inaczej. "), "‹›"),
        "<blockquote>Było tak &lt;b&gt;i&lt;/b&gt; &amp;\nnie inaczej.</blockquote>\n\n‹›"
    );
    assert_eq!(md(block_quote("Raz\n\ndwa"), "‹›"), "> Raz\n>\n> dwa\n\n‹›");
    // after the paragraph with the caret
    assert_eq!(
        html(block_quote("cytat"), "Zdanie‹›\n\nDalej"),
        "Zdanie\n\n<blockquote>cytat</blockquote>\n\n‹›Dalej"
    );
    // in place of the selection, which splits the paragraph
    assert_eq!(
        html(block_quote("tak"), "Mówił ‹tak› i wyszedł"),
        "Mówił\n\n<blockquote>tak</blockquote>\n\n‹›i wyszedł"
    );
}

#[test]
fn a_quotation_needs_words_within_the_limit() {
    assert_eq!(
        run(block_quote(" \n "), HTML, "‹›"),
        Err(Problem::NoQuotation)
    );
    let options = EditOptions {
        block_quote_max_chars: Some(5),
        ..options()
    };
    let quote = |quotation: &str| {
        apply(&block_quote(quotation), HTML, &options, "", 0..0).map(|edit| edit.insert)
    };
    assert_eq!(
        quote("ąęśćź"),
        Ok("<blockquote>ąęśćź</blockquote>\n\n".to_string())
    );
    assert_eq!(quote("ąęśćźż"), Err(Problem::QuotationTooLong));
    assert_eq!(
        run(block_quote("x"), MD, "```\n‹kod›\n```"),
        Err(Problem::InCode)
    );
}

#[test]
fn english_quotation_marks() {
    let options = EditOptions::default();
    let text = "“He said yes”";
    let start = text.find("yes").unwrap();
    let edit = apply(&Tool::Quote, MD, &options, text, start..start + 3).unwrap();
    assert_eq!(edit.apply_to(text), "“He said ‘yes’”");
}

// --- colour --------------------------------------------------------------------------------------

#[test]
fn colour() {
    let red = || Tool::Color(Color::parse("#d40000"));
    assert_eq!(
        md(red(), "Ala ‹ma› kota"),
        "Ala <span style=\"color: #d40000\">‹ma›</span> kota"
    );
    // another colour in place of the one there was
    assert_eq!(
        md(
            Tool::Color(Color::parse("285C81")),
            "<span style=\"color: #d40000\">‹ma›</span>"
        ),
        "<span style=\"color: #285c81\">‹ma›</span>"
    );
    // and none
    assert_eq!(
        md(
            Tool::Color(None),
            "‹<span style=\"color: #d40000\">ma</span>›"
        ),
        "‹ma›"
    );
    assert_eq!(
        run(red(), MD, "<span style=\"color: #d40000\">‹ma›</span>"),
        Err(Problem::NothingToChange)
    );
    assert_eq!(
        run(Tool::Color(None), MD, "‹ma›"),
        Err(Problem::NothingToChange)
    );
    assert_eq!(run(red(), MD, "Ala ‹›ma"), Err(Problem::NoSelection));
    // a link gets the colour inside, or the site's colour of links would win
    assert_eq!(
        md(red(), "‹[strona](https://example.com)›"),
        "[<span style=\"color: #d40000\">‹strona›</span>](https://example.com)"
    );
    assert_eq!(
        html(red(), "‹<a href=\"/a\">strona</a>›"),
        "<a href=\"/a\"><span style=\"color: #d40000\">‹strona›</span></a>"
    );
}

#[test]
fn colour_numbers() {
    assert_eq!(Color::parse("#285C81").unwrap().as_str(), "#285c81");
    assert_eq!(Color::parse(" f00 ").unwrap().as_str(), "#ff0000");
    assert_eq!(Color::parse("#12345"), None);
    assert_eq!(Color::parse("red"), None);
    assert_eq!(Color::parse("#gg0000"), None);
}

// --- links -------------------------------------------------------------------------------------

#[test]
fn links() {
    assert_eq!(
        md(link("https://example.com", ""), "Zobacz ‹stronę›."),
        "Zobacz [stronę](https://example.com)‹›."
    );
    assert_eq!(
        html(link("https://example.com", ""), "Zobacz ‹stronę›."),
        "Zobacz <a href=\"https://example.com\">stronę</a>‹›."
    );
    // a double click takes the space after the word too — it stays outside
    assert_eq!(
        md(link("example.com", ""), "Zobacz ‹stronę ›teraz"),
        "Zobacz [stronę](https://example.com)‹› teraz"
    );
    // typed text, with Markdown's brackets as text
    assert_eq!(
        md(link("https://example.com", "[1] przypis"), "‹›"),
        "[\\[1\\] przypis](https://example.com)‹›"
    );
    assert_eq!(
        html(link("https://example.com", "a < b"), "‹›"),
        "<a href=\"https://example.com\">a &lt; b</a>‹›"
    );
    // nothing selected nor typed — the address itself
    assert_eq!(
        md(link("https://example.com", ""), "‹›"),
        "<https://example.com>‹›"
    );
    assert_eq!(md(link("/wpis/", ""), "‹›"), "[/wpis/](/wpis/)‹›");
    // a link selected whole gets the new address
    assert_eq!(
        md(link("https://nowa.pl", ""), "‹[strona](https://stara.pl)›"),
        "[strona](https://nowa.pl)‹›"
    );
    assert_eq!(
        run(link("https://example.com", ""), MD, "‹raz\ndwa›"),
        Err(Problem::SeveralParagraphs)
    );
}

#[test]
fn link_addresses() {
    assert_eq!(
        normalize_url("www.example.com").as_deref(),
        Some("https://www.example.com")
    );
    assert_eq!(
        normalize_url("example.com/a?b=c").as_deref(),
        Some("https://example.com/a?b=c")
    );
    assert_eq!(
        normalize_url("example.com:8080/a").as_deref(),
        Some("https://example.com:8080/a")
    );
    assert_eq!(normalize_url(" /wpis/ ").as_deref(), Some("/wpis/"));
    assert_eq!(normalize_url("#przypis").as_deref(), Some("#przypis"));
    assert_eq!(
        normalize_url("mailto:redakcja@example.com").as_deref(),
        Some("mailto:redakcja@example.com")
    );
    assert_eq!(normalize_url("javascript:alert(1)"), None);
    assert_eq!(normalize_url("JaVaScRiPt:alert(1)"), None);
    assert_eq!(normalize_url("data:text/html,x"), None);
    assert_eq!(normalize_url("słowo"), None);
    assert_eq!(normalize_url("   "), None);
    assert_eq!(
        run(link("javascript:alert(1)", ""), MD, "‹x›"),
        Err(Problem::BadUrl)
    );
}

#[test]
fn spaces_and_parentheses_in_addresses() {
    // Wikipedia's parentheses pair up and stay
    assert_eq!(
        md(
            link("https://pl.wikipedia.org/wiki/Kot_(zwierzę)", ""),
            "‹kot›"
        ),
        "[kot](https://pl.wikipedia.org/wiki/Kot_(zwierzę))‹›"
    );
    assert_eq!(
        md(link("https://example.com/a b)", ""), "‹x›"),
        "[x](https://example.com/a%20b%29)‹›"
    );
}

#[test]
fn links_found_in_the_selection() {
    let pair = |url: &str, text: &str| Some((url.to_string(), text.to_string()));
    assert_eq!(
        parse_link(MD, "[strona](https://example.com)"),
        pair("https://example.com", "strona")
    );
    assert_eq!(parse_link(MD, "[strona](<https://example.com/a b>)"), None);
    assert_eq!(
        parse_link(HTML, "<a href=\"https://example.com\">strona</a>"),
        pair("https://example.com", "strona")
    );
    assert_eq!(parse_link(MD, "strona"), None);
}

// --- tables, code and images ------------------------------------------------------------------

/// The table the table button finds in `input`, with the selection between ‹ and ›.
fn found(syntax: Syntax, input: &str) -> TableAt {
    let start = input.find('‹').expect("‹ in the input");
    let text = input.replacen('‹', "", 1);
    let end = text.find('›').expect("› in the input");
    table_at(syntax, &text.replacen('›', "", 1), start..end)
}

/// A new table from the panel, as it opens: two columns, a header row and two rows.
fn new_table() -> Table {
    table::Grid::new(2, 1, 2, "Nagłówek").to_table()
}

#[test]
fn new_table_after_the_paragraph() {
    assert_eq!(
        md(Tool::Table(new_table()), "Tekst ‹›przed\nciąg dalszy\n\nPo"),
        "Tekst przed\nciąg dalszy\n\n\
         | ‹Nagłówek› | Nagłówek |\n\
         | -------- | -------- |\n\
         |          |          |\n\
         |          |          |\n\nPo"
    );
    // the same in HTML — a table written this way is a table there too
    assert_eq!(
        html(Tool::Table(new_table()), "<p>Tekst</p>\n‹›"),
        "<p>Tekst</p>\n\n\
         | ‹Nagłówek› | Nagłówek |\n\
         | -------- | -------- |\n\
         |          |          |\n\
         |          |          |"
    );
    // without a header the first cell is under the delimiter row
    let table = table::Grid::new(1, 0, 1, "").to_table();
    assert_eq!(md(Tool::Table(table), "‹›"), "| --- |\n| ‹›    |");
    assert_eq!(found(MD, "Tekst ‹›"), TableAt::New);
}

#[test]
fn the_table_with_the_caret_changes() {
    let text = "Przed\n| a || b |\n| ^^ || c |\n|---|---|---|\n| 1 | 2 | 3 |\nPo";
    for input in [
        "Przed\n| a || b |\n| ^^ || c |\n|---|---|---|\n| 1 | ‹›2 | 3 |\nPo",
        // also in the row above the header's last one
        "Przed\n| ‹a› || b |\n| ^^ || c |\n|---|---|---|\n| 1 | 2 | 3 |\nPo",
    ] {
        let TableAt::Existing(table) = found(MD, input) else {
            panic!("no table in {input}");
        };
        assert_eq!(table.head_rows, 2, "{input}");
        assert_eq!(
            md(Tool::Table(table), input),
            "Przed\n\n\
             | ‹a›        || b   |\n\
             | ^^       || c   |\n\
             | --- | --- | --- |\n\
             | 1   | 2   | 3   |\n\nPo"
        );
        assert_eq!(found(HTML, input), found(MD, input));
    }
    // in code it's only text
    let code = format!("```\n{text}\n```");
    assert_eq!(found(MD, &format!("{}‹›", &code[..20])), TableAt::New);
    assert_eq!(
        run(
            Tool::Table(new_table()),
            MD,
            &format!("{}‹›{}", &code[..20], &code[20..])
        ),
        Err(Problem::InCode)
    );
    let pre = format!("<pre>\n{text}\n</pre>");
    assert_eq!(
        found(HTML, &format!("{}‹›{}", &pre[..20], &pre[20..])),
        TableAt::New
    );
}

#[test]
fn table_from_a_spreadsheet() {
    let pasted = |syntax: Syntax, input: &str| match found(syntax, input) {
        TableAt::Pasted(table) => run(Tool::Table(table), syntax, input).unwrap(),
        other => panic!("{other:?} in {input}"),
    };
    // the caret under the table, past an empty line — a line right under it would be a row
    assert_eq!(
        pasted(MD, "‹Imię\tWiek\nJan\t30\nEwa\t|›"),
        "| Imię | Wiek |\n| ---- | ---- |\n| Jan  | 30   |\n| Ewa  | \\|   |\n\n‹›"
    );
    assert_eq!(
        pasted(MD, "‹a\tb\nc›\nDalej"),
        "| a   | b   |\n| --- | --- |\n| c   |     |\n\n‹›Dalej"
    );
    assert_eq!(
        pasted(HTML, "‹a\t<b>›"),
        "| a   | &lt;b&gt; |\n| --- | --------- |\n\n‹›"
    );
    assert_eq!(found(MD, "‹bez tabulatorów›"), TableAt::New);
}

#[test]
fn every_header_row_is_a_table_row() {
    let text = "| ‹Tytuł› ||\n| a | b |\n|---|---|\n| 1 | 2 |";
    assert_eq!(
        md(Tool::Bold, text),
        "| **‹Tytuł›** ||\n| a | b |\n|---|---|\n| 1 | 2 |"
    );
    assert_eq!(
        html(Tool::Bold, text),
        "| <strong>‹Tytuł›</strong> ||\n| a | b |\n|---|---|\n| 1 | 2 |"
    );
    // a heading doesn't break a table
    assert_eq!(run(Tool::Heading, MD, text), Err(Problem::NothingToChange));
}

#[test]
fn code_block() {
    assert_eq!(
        md(Tool::Code, "Tekst\n‹let a = `b`;›\nDalej"),
        "Tekst\n\n```\n‹let a = `b`;›\n```\n\nDalej"
    );
    // the fence is longer than any run of backticks inside
    assert_eq!(md(Tool::Code, "‹a ``` b›"), "````\n‹a ``` b›\n````");
    assert_eq!(md(Tool::Code, "‹›"), "```\n‹›\n```");
    assert_eq!(
        html(Tool::Code, "‹<b>[x]</b> & y›"),
        "<pre>‹&lt;b&gt;&#91;x]&lt;/b&gt; &amp; y›</pre>"
    );
    assert_eq!(run(Tool::Code, MD, "```\n‹kod›\n```"), Err(Problem::InCode));
}

#[test]
fn image_as_its_own_block() {
    // the caret goes to the paragraph that flows round the image
    assert_eq!(
        md(
            image("https://example.com/a.jpg", "Kot & pies", 400, Align::Right),
            "Akapit ‹z› kursorem.\n\nDalej"
        ),
        "Akapit z kursorem.\n\n<figure class=\"fig fig-400 alignright\"><img \
         src=\"https://example.com/a.jpg\" alt=\"Kot &amp; pies\"><figcaption>Kot &amp; pies\
         </figcaption></figure>\n\n‹›Dalej"
    );
    // without a caption, and a width not on the list gets the default one; at the end of the
    // text an empty line under the image all the same, so what comes next is a paragraph
    assert_eq!(
        md(image("/obrazki/a b.jpg", "", 123, Align::Center), "‹›"),
        "<figure class=\"fig fig-600 aligncenter\"><img src=\"/obrazki/a%20b.jpg\" alt=\"\">\
         </figure>\n\n‹›"
    );
    // after a code block, not inside it
    assert_eq!(
        md(image("/a.jpg", "", 300, Align::Left), "```\nko‹›d\n```"),
        "```\nkod\n```\n\n<figure class=\"fig fig-300 alignleft\"><img src=\"/a.jpg\" alt=\"\">\
         </figure>\n\n‹›"
    );
    assert_eq!(
        md(image("/a.jpg", "", 300, Align::Left), "Akapit‹›\n"),
        "Akapit\n\n<figure class=\"fig fig-300 alignleft\"><img src=\"/a.jpg\" alt=\"\">\
         </figure>\n\n‹›"
    );
}

#[test]
fn text_right_under_an_image_is_a_paragraph() {
    // CommonMark would keep the line in the figure's HTML block; the image ends it
    let figure = "<figure class=\"fig fig-300 alignleft\"><img src=\"/a.jpg\" alt=\"\"></figure>";
    assert_eq!(
        md(Tool::Bold, &format!("{figure}\nTekst ‹obok› obrazka.")),
        format!("{figure}\nTekst **‹obok›** obrazka.")
    );
    assert_eq!(
        md(Tool::Heading, &format!("{figure}\nŚród‹›tytuł")),
        format!("{figure}\n## ‹ŚRÓDTYTUŁ›")
    );
    // text right after `</figure>` on the same line is a paragraph too — the figure's tags
    // stay out of the formatting
    assert_eq!(
        md(Tool::Bold, &format!("{figure}Tekst ‹obok› obrazka.")),
        format!("{figure}Tekst **‹obok›** obrazka.")
    );
    assert_eq!(
        md(Tool::Bold, &format!("‹{figure} Tekst›\nDalej")),
        format!("{figure} **‹Tekst›**\nDalej")
    );
    assert_eq!(
        md(Tool::Heading, &format!("{figure}Śród‹›tytuł")),
        format!("{figure}## ‹ŚRÓDTYTUŁ›")
    );
    assert_eq!(
        md(
            Tool::Italic,
            "<figure>\n<img src=\"/a.jpg\" alt=\"\">\n</figure> Tekst ‹obok›."
        ),
        "<figure>\n<img src=\"/a.jpg\" alt=\"\">\n</figure> Tekst *‹obok›*."
    );
    // a figure over several lines ends with the line that closes it
    assert_eq!(
        md(
            Tool::Italic,
            "<figure>\n<img src=\"/a.jpg\" alt=\"\">\n</figure>\nTekst ‹obok›."
        ),
        "<figure>\n<img src=\"/a.jpg\" alt=\"\">\n</figure>\nTekst *‹obok›*."
    );
    // inside the figure it is still HTML, and an empty line ends the block before `</figure>`,
    // as it does in CommonMark
    assert_eq!(
        run(
            Tool::Bold,
            MD,
            "<figure>\n<figcaption>‹Podpis›</figcaption>\n</figure>"
        ),
        Err(Problem::InHtml)
    );
    assert_eq!(
        md(Tool::Bold, "<figure>\n\n‹Tekst›\n</figure>"),
        "<figure>\n\n**‹Tekst›**\n</figure>"
    );
}

#[test]
fn image_only_from_https_or_the_site() {
    let only = |url: &str| image(url, "", 600, Align::Center);
    assert_eq!(
        run(only("http://example.com/a.jpg"), MD, "‹›"),
        Err(Problem::BadImageUrl)
    );
    assert_eq!(
        run(only("javascript:alert(1)"), MD, "‹›"),
        Err(Problem::BadImageUrl)
    );
    assert_eq!(
        run(only("//example.com/a.jpg"), MD, "‹›"),
        Err(Problem::BadImageUrl)
    );
    assert_eq!(run(only("https://"), MD, "‹›"), Err(Problem::BadImageUrl));
}

// --- replacements while typing --------------------------------------------------------------------

/// A space typed at ‹ in `input`; the result shows the caret the same way, `None` — the space
/// goes in as usual.
fn space(syntax: Syntax, input: &str) -> Option<String> {
    let caret = input.find('‹').expect("‹ in the input");
    let text = input.replacen('‹', "", 1);
    let options = EditOptions {
        replacements: vec![("--".to_string(), "—".to_string())],
        ..EditOptions::polish()
    };
    let edit = typed(" ", syntax, &options, &text, caret..caret)?;
    let new = edit.apply_to(&text);
    Some(format!(
        "{}‹{}",
        &new[..edit.select.start],
        &new[edit.select.end..]
    ))
}

#[test]
fn dash_typed_with_a_space() {
    assert_eq!(space(MD, "--‹").as_deref(), Some("— ‹"));
    assert_eq!(space(MD, "Tak --‹odparł").as_deref(), Some("Tak — ‹odparł"));
    assert_eq!(space(MD, "Wstęp.\n> --‹").as_deref(), Some("Wstęp.\n> — ‹"));
    assert_eq!(space(HTML, "<p>Tak --‹").as_deref(), Some("<p>Tak — ‹"));
    assert_eq!(space(HTML, "Tak\n--‹").as_deref(), Some("Tak\n— ‹"));
    // glued to a word, three hyphens (a rule), code and tables stay as typed
    assert_eq!(space(MD, "a--‹"), None);
    assert_eq!(space(MD, "---‹"), None);
    assert_eq!(space(MD, "```\n--‹\n```"), None);
    assert_eq!(space(MD, "    kod --‹"), None);
    assert_eq!(space(MD, "Zobacz `x --‹"), None);
    assert_eq!(
        space(MD, "Zobacz `x` --‹").as_deref(),
        Some("Zobacz `x` — ‹")
    );
    assert_eq!(space(MD, "| a | b |\n| -- | --‹"), None);
    assert_eq!(space(HTML, "<code>x --‹"), None);
    assert_eq!(
        space(HTML, "<code>x</code> --‹").as_deref(),
        Some("<code>x</code> — ‹")
    );
}

#[test]
fn only_a_space_with_nothing_selected() {
    let options = EditOptions {
        replacements: vec![("--".to_string(), "—".to_string())],
        ..EditOptions::polish()
    };
    assert_eq!(typed("a", MD, &options, "--", 2..2), None);
    assert_eq!(typed(" ", MD, &options, "-- x", 3..4), None);
    // without replacements nothing changes
    assert_eq!(typed(" ", MD, &EditOptions::polish(), "--", 2..2), None);
}

// --- inserted characters ----------------------------------------------------------------------

#[test]
fn insert_in_place_of_the_selection() {
    let dash = || Tool::Insert("—".to_string());
    assert_eq!(md(dash(), "Tak ‹›odparł"), "Tak —‹›odparł");
    assert_eq!(md(dash(), "a ‹b› c"), "a —‹› c");
    assert_eq!(html(dash(), "<p>‹›</p>"), "<p>—‹›</p>");
    // also in code, where it is just a character
    assert_eq!(md(dash(), "```\n‹›\n```"), "```\n—‹›\n```");
}
