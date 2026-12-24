# Placeholders in Purple Pen texts: design

Date: 2026-12-24
Status: Accepted by the user on 2026-12-24 (relay placeholders: always dashes)

## Intent
A text object in a Purple Pen file can contain placeholders such as `$(CourseName)` (issue #44). They print as written
today, so a sheet shows `$(CourseName)` where the course setter expects the name.

## Goals
- Each course sheet fills the placeholders with its own values, without a switch.
- `check` names what it cannot fill.
- A course file without `$(` in its texts prints byte-identical to today.

## Non-goals
- The `{...}` placeholders of the sheet elements stay as they are.
- No change to freemapper-core, and no writing of course files.

## Approaches
1. **Print fills the texts per sheet, before the overprint is drawn (picked).** The values are known here: print scale,
   file names, chosen variation.
2. Core fills them while drawing. Core would need all these values, and every user of core would have to supply them.

For `$(RelayTeam)` and `$(RelayLeg)` the user chose always dashes over a value where exactly one team or leg runs the
variation: sheets of one relay would otherwise differ.

## Design
Checked against `ExpandText` in Purple Pen's `CourseFormatter.cs` at 201417f.

| Placeholder | Value |
|---|---|
| `$(EventTitle)` | title of the course file, a line break (`\|`) as a space |
| `$(CourseName)` | course name, for a variation without its code |
| `$(Variation)` | code of the variation, else empty |
| `$(CourseLength)` | length in km as in the control description, decimal separator of the sheet's language |
| `$(CourseClimb)` | climb rounded to 5 m |
| `$(ClassList)` | secondary title, `\|` as a space |
| `$(PrintScale)` | `1:` and the scale the sheet prints at |
| `$(CoursePart)` | empty, since a sheet always shows the whole course |
| `$(FileName)`, `$(MapFileName)` | file names of the course file and of the printed map, without folders |
| `$(RelayTeam)`, `$(RelayLeg)` | `--` and `-` |

- Names are case-sensitive. A filled value is not searched for placeholders again.
- An unknown placeholder stays as written, with a warning per course.
- A title, length, climb or class list the file lacks prints empty, with an info note. The relay placeholders give an info
  note too. An empty `$(Variation)` or `$(CoursePart)` is correct and gives none.
- The values one sheet inserts are limited to 100,000 bytes; a placeholder whose value no longer fits stays as
  written.
- Documents: ADR 0098, glossary, manual, AGENTS.md, changelogs.
