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
* `Toolbar::on_find_image` - a page's own way to find an image, f. ex. a window with the images on
  its server: a button by the address in the image panel, and `ImagePanel` to put the image in
* `Toolbar::on_tool` - what a button or a panel has just done to the text, f. ex. to note the
  images put in
* `Config` with English (default) and Polish texts
