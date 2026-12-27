# 0098. Placeholders in Purple Pen texts are filled per course sheet

Date: 2026-12-24
Status: Accepted, extends ADR 0094

## Context
A text object in a Purple Pen file can contain placeholders such as `$(CourseName)`. The program printed them as
written (issue #44). Purple Pen fills them in `ExpandText` (`CourseFormatter.cs` at 201417f).

## Decision
- **The program fills all twelve placeholders of Purple Pen for each course sheet**, in the text objects on the map only.
  There is no switch: a course setter who writes `$(CourseName)` wants the name.
- **The values are those of the printed sheet.** `$(PrintScale)` is the scale the sheet prints at, not the one in the
  course file. `$(MapFileName)` is the printed map. Length and climb are those of the control description, with the
  decimal separator of the sheet's language. The scale is written as on the rest of the sheet, `1:4000`.
- **A variation** gives its course name without the code for `$(CourseName)` and the code for `$(Variation)`.
- **`$(CoursePart)` is empty**, because a sheet shows the whole course (parts are issue #35).
- **`$(RelayTeam)` and `$(RelayLeg)` always print `--` and `-`**, Purple Pen's own signs for "no team". A sheet belongs
  to a variation, which several teams can run. The user decided against a value where exactly one team runs it, because
  the sheets of one relay would then differ.
- **Notes per course:** an unknown placeholder stays as written with a warning (`course_text_placeholder_unknown`), as
  for the `{...}` placeholders. A value the file lacks prints empty (`course_text_value_unknown`, info). The relay
  placeholders give `course_text_relay` (info). An empty `$(Variation)` or `$(CoursePart)` gives no note.
- **One pass.** A value that contains `$(...)` prints as it is. Purple Pen replaces one placeholder after the other and
  can fill such a value again.
- **Limits:** a sheet inserts at most 100,000 bytes of values. A placeholder whose value no longer fits stays as written,
  without a note, since no real file comes near the limit. A note lists at most
  50 names. Without the first limit a hostile file could turn 16 MB of text into hundreds.
- Print fills the texts before core draws them, so core stays as it is. A text that Purple Pen fits into its box is fitted
  with its filled content.

## Consequences
- Sheets change for course files with `$(` in a text. All others stay byte for byte.
- When parts of a course get sheets of their own (#35), `$(CoursePart)` needs their number. Done in ADR 0099.

Source: issue #44; [design](../superpowers/specs/2026-12-24-text-placeholders-design.md) approved by the user on
2026-12-24.
