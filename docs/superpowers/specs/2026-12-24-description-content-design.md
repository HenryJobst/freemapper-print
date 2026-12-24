# Control description, complete: design

Date: 2026-12-24
Status: Accepted by the user on 2026-12-24 (approach A)

## Intent
The description box prints symbols only (issue #33). Purple Pen can add text lines, texts next to the symbols and a key
for symbols with own texts. A sheet should show what the course setter entered there, and a long course should fit
beside the map.

## Goals
- Text lines above and below a control, the key and the text column print as Purple Pen prints them.
- The box can have several columns.
- A course file without such data, and every IOF XML file, prints byte-identical to today.

## Non-goals
- Purple Pen's own `descriptions` box on the map is not drawn, and its `columns` value is not used: print places the box
  itself.
- No editor field for `columns` and `content`. The editor keeps values it finds.
- Placeholders in texts are issue #44.

## Approaches
1. **A: everything, with the text column (picked by the user).** Sentences follow Purple Pen's `Textifier`. Needs a
   core release.
2. B: everything but the text column. Smaller, but a course set to "symbols and text" keeps printing symbols only.

## Design
Checked against Purple Pen at 201417f (`DescriptionFormatter.cs`, `DescriptionRenderer.cs`, `Textifier.cs`,
`SymbolDB.cs`). The content comes from the course file, the shape from the project.

- **Text lines.** Order around a control: control before, visit before, the control's row, visit after, control after,
  then map exchange and marked route rows. `|` starts a new row. Lines of one group have no line between them. Left
  aligned, bold, 0.50 em. A printed variation shows the lines of the visits it runs through.
- **Key.** Rows at the end, "symbol = text", for symbols in the rows of start and controls whose own text is marked for
  the key and exists in the sheet's language. Only when the box shows symbols without texts, as in Purple Pen.
- **Text column.** Five cells right of the symbols, 0.40 em, wrapped, shrunk by 5 % steps until it fits. A control's
  own description text replaces the sentence; own symbol texts replace the built-in ones, with gender, case and plural.
- **Text only.** Columns A and B stay and the text takes C to H (C to G when the points stand in H).
- **Which of the three** is the course's `options/@description-kind`. The element key `content` overrides it:
  `course_file` (default), `symbols`, `text`, `symbols_and_text`.
- **Several columns.** `columns` (1 to 4) on the element, and on a course's `[[description_placements]]` row, which wins.
  Rows are split evenly, the first columns take the extra rows, the gap is 0.6 cells. The automatic search uses the
  size of the finished box.
- **Language.** The sheet's language, not the file's `descriptions/@lang`. A symbol the box shows whose own texts exist
  only in another language keeps its built-in text, and `check` says so (info).
- **Unreadable texts.** A text over the reader's limits costs the file its description texts and nothing else, with a
  warning that names the reason.
- **Sizes.** At 6 mm cells: 48 mm (symbols or text), 78 mm (both), 99.6 mm (symbols in two columns), plus the line. A
  box past the page edge is left out with the present warning.
- **Core.** A reader for these texts that refuses no file `read_ppen_styled` reads, ids of the visits per stop
  (variations included) and the sentence builder beside the symbol table. Present signatures and structs stay.
- **Documents.** ADR 0097 (print), an ADR in core, glossary, manual chapter 8, AGENTS.md (keys, note kinds, tools),
  changelogs.

## Claude's calls
The limit of four columns, all four values of `content`, the info note on languages, and no editor fields.
