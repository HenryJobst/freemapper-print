# 0091. Score points on the sheet

Date: 2026-12-15
Status: Accepted

## Context
A score course gives each control points (`Stop::points`, core ADR 0056). Print drew such a course already, without
the points. The user decided: the points go into the description, in the column Purple Pen's `score-column` names,
and, as a layout option, behind the control code on the map as `33-5` or `33(5)`. The code often carries the value
in its last digit, so the map form is off by default. Core ADR 0058 gives the column (`Course::score_column`) and
the number style (`ScoreLabelStyle`).

## Decision
- **Description.** For a score course a control with `points > 0` gets the points as text in the box of the
  course's score column, in place of what the box held: A is box 0, B box 1 (it replaces the code), H box 7 (it
  replaces the extra text), `none` shows nothing. A control without points, or with 0, stays as before. This is
  Purple Pen's rule (`DescriptionFormatter.GetRegularLine`).
- **Order (added 2026-12-23).** The rows of a score course go by control kind, then by points upwards (none counts
  as 0), then by code, as in Purple Pen's `CourseView.CreateScoreCourseView`. The spec had left sorting by value
  out, so v0.20.0 sorted by code only, while the manual promised Purple Pen's order.
- **Layout key.** `score_points = "off" | "dash" | "parentheses"` on `[[layouts]]`, default `"off"`, written to the
  file only when it is not the default. Another value is refused when the file is read, with the line. It is per
  layout, so one event can print a clean map and a map with values.
- **Map number.** The number of a score control with points reads `33-5` or `33(5)`. The sheet draws it with
  `overprint_styled`, and the number placement measures that text, so the longer number is placed and checked
  like any other.
- **Surfaces.** `set_layout` (MCP and the editor's layout form) takes `score_points`; the command line has no
  command for layouts, so the project file holds it.

## Consequences
Score sheets from files without points, and normal courses, print as before. A score number with points is
wider, so `check` may report a conflict that the plain code did not have; the existing notes cover it.
