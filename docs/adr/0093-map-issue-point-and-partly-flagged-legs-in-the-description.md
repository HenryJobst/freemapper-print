# 0093. Map issue point and partly flagged legs on the sheet

Date: 2026-12-23
Status: Accepted

## Context
Print read a map issue point as a start. A course with one had two start triangles and two start rows, and the length
of the marked route to the start was missing (issue #30). A leg flagged in part was drawn right since core v0.45.0 but
had no row in the description, and `check` did not count its flagged part under a mask (issue #29). Core v0.50.0
says which start is a map issue point and draws it (core ADR 0062).

## Decision
The rows follow Purple Pen's `DescriptionFormatter`:
- A map issue point has an instruction row with its symbol (13.6) and the length of the leg to the start. The marked
  route has no second row. In a score course the point comes first, before the start.
- A leg flagged at its beginning has the row 13.2 (corrected to 13.1 by ADR 0097) with the length up to the bend. A leg flagged at its end has no row,
  except the last one: the finish row then has the symbol 14.2 and the length of the whole leg.

Around the drawing:
- The mask check looks at the dashed parts of all legs (`flagged_lines`) and not only at whole marked routes. A map
  issue point counts there and against sheet elements only where its bar is drawn.
- Messages name a map issue point by its code, because "the start" would be wrong. `masks window` still puts a window
  around it with the start, and `--no-start` leaves out both.
- The note `course_map_issue_as_start` is dropped when the course file is loaded: nothing is left to tell.
- Rectangle and ellipse print with the same core, so ADR 0092 no longer names them. The core draws a rectangle with
  square corners even when the file gives a corner radius (core ADR 0059).

## Consequences
Sheets change only for courses with a map issue point, a partly flagged leg, a rectangle or an ellipse.

Source: issues #29 and #30.
