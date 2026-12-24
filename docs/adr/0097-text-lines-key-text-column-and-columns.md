# 0097. Text lines, key, text column and several columns in the control description

Date: 2026-12-24
Status: Accepted, extends ADR 0037 and 0081, corrects ADR 0093

## Context
The description box printed symbols only (issue #33). Purple Pen adds text lines around a control, a key for symbols
with own texts and a sentence per control, and a course setter who entered them missed them on the sheet. A long
course gave a box as high as the page.

## Decision
- **Content from the course file, shape from the project.** The box prints the text lines, own texts and the form that
  the course file has. The element key `content` (`course_file`, `symbols`, `text`, `symbols_and_text`) overrides the
  form for a layout. `columns` (1 to 4) is a key of the element and of a `[[description_placements]]` row, and the row
  wins. Purple Pen's own `columns` belong to its description object on the map, which print does not draw.
- **Rows and drawing follow Purple Pen** (`DescriptionFormatter.cs`, `DescriptionRenderer.cs` at 201417f). The key
  prints only in a box without sentences. The sentences come from freemapper-core (core ADR 0065).
- **Two differences.** Each column opens with a thick line, also where a title or a group of text lines runs on. A box
  never has more columns than rows. An older one stays: the header of a score course gives the number of controls, where
  Purple Pen gives the total of the points if there are any.
- **Language.** The sheet's language counts, not the one in the course file. If the box uses a symbol whose own texts
  exist only in other languages, the built-in text prints and `check` says so as information
  (`description_text_language`).
- **Unreadable texts** cost the file its description texts and nothing else. The boxes show symbols, and `check` warns
  with the reason (`description_texts_unread`).
- **A control with a text and no symbols** counts as described, so its course gets a box, and the note that the file has
  no descriptions is left out. An empty text counts as none.
- **One text gives at most 50 rows.** The last one takes the rest. Without a limit a hostile file could ask for millions
  of rows.
- **A leg flagged only at its beginning has the symbol 13.1.** ADR 0093 gave it 13.2 and named Purple Pen as the
  source, but the formatter writes 13.1 there.
- The editor has no fields for `content` and `columns`. Its form sends back what the element has.

## Consequences
- Sheets change for course files with such texts, for courses set to text in Purple Pen, and for legs flagged only at
  their beginning. All others stay byte for byte.
- At 6 mm cells the box is 48 mm wide with symbols or text, 78 mm with both and 99.6 mm with symbols in two columns.
  A box that no longer fits is left out with the present warning, or placed by the row's fallback.
- A long own text shrinks until it fits its row, as in Purple Pen, and can become too small to read. No note says so.

Source: issue #33; [design](../superpowers/specs/2026-12-24-description-content-design.md) approved by the user on
2026-12-24.
