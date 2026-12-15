# Score points on the sheet: design

Date: 2026-12-15
Status: Proposed (waits for the user's approval)

## Intent
A score course gives each control a value (Purple Pen `course-control/@points`, `Stop::points` since core
v0.44.0). Print draws score courses already (controls without legs, the code as the number, a description that
lists controls by code), but never shows the value. Course setters want to see it on the sheet. The user decided
(2026-12-15): in the description, and optionally behind the control code on the map, as `33-5` or `33(5)`. The
option is wanted because the code often carries the value in its last digit.

## Goals
- The description of a score course shows the value of each control that has one.
- A layout option puts the value behind the code in the number on the map; off by default.
- A course without values prints byte-identical to today.

## Non-goals
- Purple Pen's `score-column` option (A, B, H, none) is not read. The core does not carry it (core ADR 0050).
- No total of points, no sorting of controls by value.
- No change to normal courses.

## Constraints
- The number text comes from the core (`freemapper_render::overprint::labels`, which shows the code of a score
  course). The map option therefore needs a core change, which the user has to release.
- Core changes go through the owner; print owns the render and course crates.
- The number is placed by its measured text, so a longer text is checked like any other (ADR for numbers).

## Approaches
1. **Fixed column, print only (picked by the user).** The value goes in column A, which a score course leaves
   empty. A layout key switches the map form. Smallest change.
2. Read `score-column` from the core and follow Purple Pen. Needs a core release and courseplan to write the
   option. Possible later; the fixed column is a subset of it.
3. A layout key chooses the column. Flexible, but a second source of truth next to Purple Pen.

## Design
- **Description.** For `CourseKind::Score`, column A of a control row shows `Stop::points` as text when it is
  `Some`; otherwise it stays empty as today. The header row is unchanged.
- **Layout key.** `score_points = "off" | "dash" | "parentheses"` on `[[layouts]]`, default `"off"`. Per layout, so one
  event can print a clean map and a map with values. `check` rejects another value with the line of the file.
- **Map number.** With `dash`, the number of a score control with points reads `33-5`; with `parentheses`,
  `33(5)`; a control without points keeps its code. The core's `labels` takes the style as a new argument, and
  `overprint` passes it through. Print's placement measures the longer text.
- **Editor and MCP.** `set_layout` takes `score_points`; the editor shows it for a layout used by a score course.
  Both are small and follow `north_lines`.
- **Glossary.** A row "Postenwert / control points".

## Order
1. Description column (print only), tests and changelog.
2. Core `labels` with the style, core release (the user's call), print takes the pin.
3. Layout key, `check`, MCP, editor, manual, example.

## Left to the builder
The exact name of the style type in the core, the test fixtures (a score course with values), and the wording of
the manual.
