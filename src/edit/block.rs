//! Blocks: headings, tables, code, block quotes and images.

use std::ops::Range;

use super::{
    Align, Edit, EditOptions, Image, ImageOptions, Problem, Syntax, escape_attribute, escape_text,
    inline::{Change, combine},
    lines::{
        self, Kind, Line, atx_heading, ends_with_ignore_case, is_setext_underline,
        starts_with_ignore_case,
    },
    table::{self, Table},
};

/// The lines of the selection as headings — in place of other headings and of lines in bold.
pub(super) fn heading(
    syntax: Syntax,
    options: &EditOptions,
    text: &str,
    selection: Range<usize>,
) -> Result<Edit, Problem> {
    let lines = lines::scan(text, syntax);
    let touched = lines::touched(&lines, &selection);
    let level = usize::from(options.heading_level.clamp(1, 6));
    let retext = |inner: &str| match &options.heading_text {
        Some(change) => change(inner, syntax),
        None => inner.to_string(),
    };

    // an empty line becomes an empty heading to type into
    if touched.len() == 1 && lines[touched.start].kind == Kind::Blank {
        let line = lines[touched.start];
        let (insert, caret) = match syntax {
            Syntax::Markdown => (format!("{} ", "#".repeat(level)), level + 1),
            Syntax::Html => (format!("<h{level}></h{level}>"), "<h1>".len()),
        };
        let caret = line.start + caret;
        return Ok(Edit {
            range: line.start..line.end,
            insert,
            select: caret..caret,
        });
    }

    let mut changes = Vec::new();
    let (mut code, mut html) = (false, false);
    for index in touched {
        match lines[index].kind {
            Kind::Code => code = true,
            Kind::Html => html = true,
            Kind::Text => changes.push(match syntax {
                Syntax::Markdown => markdown_heading(text, &lines, index, level, &retext),
                Syntax::Html => html_heading(text, lines[index], level, &retext),
            }),
            _ => {}
        }
    }
    match (changes.is_empty(), code, html) {
        (false, ..) => Ok(combine(text, changes)),
        (true, true, _) => Err(Problem::InCode),
        (true, false, true) => Err(Problem::InHtml),
        (true, false, false) => Err(Problem::NothingToChange),
    }
}

/// `## Text` in place of the line, its quote and list markers kept.
fn markdown_heading(
    text: &str,
    lines: &[Line],
    index: usize,
    level: usize,
    retext: &dyn Fn(&str) -> String,
) -> Change {
    let line = lines[index];
    let prefix = &text[line.start..line.body];
    let body = &text[line.body..line.end];
    let inner = match atx_heading(body) {
        Some(range) => &body[range],
        None => bold_line(body).unwrap_or(body.trim_end()),
    };
    let inner = retext(inner);
    let mut range = line.start..line.end;
    // the underline would make it a heading of its own kind
    if let Some(next) = lines.get(index + 1)
        && next.kind == Kind::Rule
        && is_setext_underline(&text[next.body..next.end])
    {
        range.end = next.end;
    }
    let marks = format!("{prefix}{} ", "#".repeat(level));
    Change {
        range,
        inner: marks.len()..marks.len() + inner.len(),
        insert: format!("{marks}{inner}"),
    }
}

/// The text of a line all in bold — `**Text**` or `__Text__`.
fn bold_line(body: &str) -> Option<&str> {
    let line = body.trim_end();
    ["**", "__"].into_iter().find_map(|marker| {
        let inner = line.strip_prefix(marker)?.strip_suffix(marker)?;
        (!inner.is_empty() && !inner.contains(marker)).then_some(inner)
    })
}

/// `<h2>Text</h2>` in place of the line — of its `<p>`, another heading or `<strong>`.
fn html_heading(text: &str, line: Line, level: usize, retext: &dyn Fn(&str) -> String) -> Change {
    let indent = &text[line.start..line.body];
    let mut inner = &text[line.content_start..line.content_end];
    for tag in ["strong", "b"] {
        let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
        if inner.len() >= open.len() + close.len()
            && starts_with_ignore_case(inner, &open)
            && ends_with_ignore_case(inner, &close)
        {
            inner = inner[open.len()..inner.len() - close.len()].trim();
            break;
        }
    }
    let inner = retext(inner);
    let open = format!("{indent}<h{level}>");
    Change {
        range: line.start..line.end,
        inner: open.len()..open.len() + inner.len(),
        insert: format!("{open}{inner}</h{level}>"),
    }
}

/// The table in place of the selected lines with tab-separated cells, copied from
/// a spreadsheet, or of the table the caret stands in — or as a new one after the paragraph.
pub(super) fn table(
    table: &Table,
    syntax: Syntax,
    text: &str,
    selection: Range<usize>,
) -> Result<Edit, Problem> {
    let lines = lines::scan(text, syntax);
    let touched = lines::touched(&lines, &selection);
    if lines[touched.clone()]
        .iter()
        .any(|line| line.kind == Kind::Code)
    {
        return Err(Problem::InCode);
    }

    let written = table.write();
    if let Some((range, _)) = table::pasted(syntax, text, &lines, &selection) {
        return Ok(place_block(text, range, &written, Caret::Below));
    }
    let range = match table::existing(text, &lines, selection.start) {
        Some((range, _)) => range,
        None => block_slot(&lines, &selection),
    };
    // the first cell selected, to type over it
    let first = table::first_cell(table, &written);
    Ok(place_block(text, range, &written, Caret::Within(first)))
}

/// The selected lines as a code block — or an empty one, after the paragraph.
pub(super) fn code(syntax: Syntax, text: &str, selection: Range<usize>) -> Result<Edit, Problem> {
    let lines = lines::scan(text, syntax);
    let touched = lines::touched(&lines, &selection);
    if lines[touched.clone()]
        .iter()
        .any(|line| line.kind == Kind::Code)
    {
        return Err(Problem::InCode);
    }

    if selection.is_empty() {
        let (block, caret) = match syntax {
            Syntax::Markdown => ("```\n\n```", "```\n".len()),
            Syntax::Html => ("<pre></pre>", "<pre>".len()),
        };
        return Ok(place_block(
            text,
            block_slot(&lines, &selection),
            block,
            Caret::Within(caret..caret),
        ));
    }

    let range = lines[touched.start].start..lines[touched.end - 1].end;
    let content = &text[range.clone()];
    let (block, inner) = match syntax {
        Syntax::Markdown => {
            // longer than any run of backticks inside, or that run would end the block
            let fence = "`".repeat(longest_run(content, '`').max(2) + 1);
            let start = fence.len() + 1;
            (
                format!("{fence}\n{content}\n{fence}"),
                start..start + content.len(),
            )
        }
        Syntax::Html => {
            // `[` too, so that WordPress's shortcodes stay text
            let escaped = escape_text(content).replace('[', "&#91;");
            let start = "<pre>".len();
            (
                format!("<pre>{escaped}</pre>"),
                start..start + escaped.len(),
            )
        }
    };
    Ok(place_block(text, range, &block, Caret::Within(inner)))
}

fn longest_run(text: &str, c: char) -> usize {
    text.split(|other| other != c)
        .map(|run| run.chars().count())
        .max()
        .unwrap_or(0)
}

/// An image as a `<figure>` — the same in Markdown, where it's a block of raw HTML — after
/// the paragraph; the selection stays.
pub(super) fn image(
    image: &Image,
    options: &ImageOptions,
    syntax: Syntax,
    text: &str,
    selection: Range<usize>,
) -> Result<Edit, Problem> {
    let src = image_url(&image.url).ok_or(Problem::BadImageUrl)?;
    let width = match options.widths.contains(&image.width) {
        true => image.width,
        false => options.default_width,
    };
    let align = match image.align {
        Align::Left => &options.align_left,
        Align::Center => &options.align_center,
        Align::Right => &options.align_right,
    };
    let mut classes = vec![options.class.clone(), format!("{}-{width}", options.class)];
    if !align.is_empty() {
        classes.push(align.clone());
    }
    let caption = image.caption.trim();
    let figcaption = match caption.is_empty() {
        true => String::new(),
        false => format!("<figcaption>{}</figcaption>", escape_text(caption)),
    };
    let figure = format!(
        "<figure class=\"{}\"><img src=\"{}\" alt=\"{}\">{figcaption}</figure>",
        escape_attribute(&classes.join(" ")),
        escape_attribute(&src),
        escape_attribute(caption),
    );
    let lines = lines::scan(text, syntax);
    // the caret under the image, after an empty line: what is typed there is a paragraph
    // flowing round the image, not more of its HTML block
    Ok(place_block(
        text,
        block_slot(&lines, &selection),
        &figure,
        Caret::Below,
    ))
}

/// The address of an image: `https://…` or a path on the site, spaces encoded. Not `http://`,
/// which a page on https would show as insecure.
fn image_url(url: &str) -> Option<String> {
    let url = url.trim();
    let allowed = match url.get(.."https://".len()) {
        Some(scheme) if scheme.eq_ignore_ascii_case("https://") => url.len() > "https://".len(),
        _ => url.starts_with('/') && !url.starts_with("//"),
    };
    allowed.then(|| url.replace(' ', "%20"))
}

/// `quotation` as a block quote in place of the selection — a part of a paragraph splits it —
/// or after the paragraph with the caret, which goes under it, where the answer starts. In HTML
/// it is text, so `<` and `&` show as they are; in Markdown every line gets its `>`.
pub(super) fn block_quote(
    quotation: &str,
    max_chars: Option<usize>,
    syntax: Syntax,
    text: &str,
    selection: Range<usize>,
) -> Result<Edit, Problem> {
    let quotation = quotation.trim();
    if quotation.is_empty() {
        return Err(Problem::NoQuotation);
    }
    if max_chars.is_some_and(|max| quotation.chars().count() > max) {
        return Err(Problem::QuotationTooLong);
    }
    let lines = lines::scan(text, syntax);
    let touched = lines::touched(&lines, &selection);
    if lines[touched].iter().any(|line| line.kind == Kind::Code) {
        return Err(Problem::InCode);
    }

    let block = match syntax {
        Syntax::Markdown => quotation
            .lines()
            .map(|line| match line.trim_end() {
                "" => ">".to_string(),
                line => format!("> {line}"),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Syntax::Html => format!("<blockquote>{}</blockquote>", escape_text(quotation)),
    };
    let range = match selection.is_empty() {
        true => block_slot(&lines, &selection),
        // with the spaces round it, which would end and start the halves of the paragraph
        false => {
            let before = text[..selection.start].trim_end_matches([' ', '\t']);
            let after = text[selection.end..].trim_start_matches([' ', '\t']);
            before.len()..text.len() - after.len()
        }
    };
    Ok(place_block(text, range, &block, Caret::Below))
}

/// Where a new block goes: in place of the empty line with the caret, otherwise after the
/// paragraph, code or table where the selection ends.
fn block_slot(lines: &[Line], selection: &Range<usize>) -> Range<usize> {
    let touched = lines::touched(lines, selection);
    let first = lines[touched.start];
    if selection.is_empty() && first.kind == Kind::Blank {
        return first.start..first.end;
    }
    let mut last = touched.end - 1;
    while last + 1 < lines.len() && lines[last + 1].kind != Kind::Blank {
        last += 1;
    }
    lines[last].end..lines[last].end
}

/// Where the caret goes once a block is in.
enum Caret {
    /// On this part of the block, e.g. a table's first cell to type over.
    Within(Range<usize>),
    /// Under the block, past the empty line after it — even at the end of the text — where
    /// the next paragraph starts. A line typed right under a block would still belong to it:
    /// to raw HTML up to an empty line, or as one more row of a table.
    Below,
}

/// `block` in place of `range` — whole lines, or a place between them — with exactly one empty
/// line before and after it, as Markdown needs around blocks.
fn place_block(text: &str, range: Range<usize>, block: &str, caret: Caret) -> Edit {
    let before = &text[..range.start];
    let after = &text[range.end..];
    let lead = match before.trim().is_empty() {
        true => 0,
        false => 2usize.saturating_sub(trailing_newlines(before)),
    };
    let trail = match (after.trim().is_empty(), &caret) {
        (true, Caret::Within(_)) => 0,
        _ => 2usize.saturating_sub(leading_newlines(after)),
    };
    let start = range.start + lead;
    let select = match caret {
        Caret::Within(select) => start + select.start..start + select.end,
        Caret::Below => {
            let below = start + block.len() + trail + (after.len() - after.trim_start().len());
            below..below
        }
    };
    Edit {
        range,
        insert: format!("{}{block}{}", "\n".repeat(lead), "\n".repeat(trail)),
        select,
    }
}

/// Line breaks at the end of the text, counted through white space between them.
fn trailing_newlines(text: &str) -> usize {
    text.chars()
        .rev()
        .take_while(|c| c.is_whitespace())
        .filter(|c| *c == '\n')
        .count()
}

fn leading_newlines(text: &str) -> usize {
    text.chars()
        .take_while(|c| c.is_whitespace())
        .filter(|c| *c == '\n')
        .count()
}
