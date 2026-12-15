# Score points on the sheet: design

Date: 2026-12-15
Status: Accepted by the user's decisions of 2026-12-15 (approach 2, description and map)

## Intent
A score course gives each control a value (Purple Pen `course-control/@points`, `Stop::points` since core
v0.44.0). Print draws score courses already (controls without legs, the code as the number, a description that
lists controls by code), but never shows the value. Course setters want to see it on the sheet. The user decided
(2026-12-15): in the description, and optionally behind the control code on the map, as `33-5` or `33(5)`. The
option is wanted because the code often carries the value in its last digit.

## Goals
- The description of a score course shows the value of each control that has one, in the column the course's
  `score-column` names, as Purple Pen does.
- A layout option puts the value behind the code in the number on the map; off by default.
- A course without values prints byte-identical to today.

## Non-goals
- No total of points, no sorting of controls by value.
- No change to normal courses.

## Constraints
- The number text comes from the core (`freemapper_render::overprint::labels`, which shows the code of a score
  course). The map option therefore needs a core change, which the user has to release.
- Core changes go through the owner; print owns the render and course crates.
- The number is placed by its measured text, so a longer text is checked like any other (ADR for numbers).

## Approaches
1. Fixed column A, print only. Smallest change; cannot follow a course that chose B or H.
2. **Read `score-column` from the core and follow Purple Pen (picked by the user, because the map form needs a
   core release anyway).**
3. A layout key chooses the column. A second source of truth next to Purple Pen.

## Design
- **Purple Pen's rule** (`DescriptionFormatter.GetRegularLine`, `EventDB.WriteScoreColumnAttribute`, checked on
  GitHub, `petergolde/PurplePen`): for a score course, a normal control with `points > 0` gets the points as text
  in the box of the score column, which replaces what the box held (column B replaces the code, H the extra text);
  a control without points leaves that box empty. The column is `options/@score-column`: `A` (box 0, the default),
  `B` (1), `H` (7) or `none` (-1, no value).
- **Core, `freemapper-course`.** `Course` gets `score_column: ScoreColumn` (`A`, `B`, `H`, `None`; default `A`).
  The reader reads `options/@score-column` for score courses, the writer and the patch write it only when it is not
  the default, so other files stay byte-identical. `Course` has no default in Rust: callers name the field.
- **Core, `freemapper-render`.** `overprint::labels` takes a style for the map text: `Code` (as today),
  `CodeDashPoints` (`33-5`) or `CodeParenthesesPoints` (`33(5)`); only a score control with points changes.
- **Description in print.** `describe` puts `Stop::points` into the cell of `score_column` for a score control with
  points; B replaces the code, as in Purple Pen. `none` and a missing value leave the cell as it is today.
- **Layout key.** `score_points = "off" | "dash" | "parentheses"` on `[[layouts]]`, default `"off"`, per layout.
  `check` rejects another value with the line of the file. Print's number placement measures the longer text.
- **Editor and MCP.** `set_layout` takes `score_points`; the editor shows it for a layout used by a score course.
- **Glossary.** Rows "Postenwert / control points" and "Wertspalte / score column".

## Order
1. Core release: `Course::score_column`, reader, writer, patch, `labels` style. The user releases.
2. courseplan is told: `Course` gets a field, and its export can write `score-column`.
3. Print: description cell, layout key, `check`, MCP, editor, manual, example, changelog.

## Left to the builder
The exact names of the core types, the test fixtures (a score course with values in A, B and H), and the wording
of the manual.
