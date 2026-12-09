<!-- markdownlint-disable-next-line first-line-h1 -->
## 0.1.0 - unreleased

### Added

* `Toolbar` - a formatting toolbar for a `<textarea>` with Markdown or HTML: bold, italic,
  underline, strikethrough, headings, quotation marks and other pairs of marks, text colour,
  links, tables with merged cells (vertigo-cmark's `table_spans`), code blocks, block quotes,
  images, characters to insert and a page's own buttons, each change one step of undo. The keys
  of an input method, f. ex. Enter confirming a word written in Japanese in a field of a panel,
  are left to it
* `edit` - the changes to the text the buttons make, without DOM
* `textarea` - the selection of a `<textarea>` and replacing a part of its text with undo
* `marks` - marks over parts of the text of a field, scrolling with it
* `Config` with English (default) and Polish texts
