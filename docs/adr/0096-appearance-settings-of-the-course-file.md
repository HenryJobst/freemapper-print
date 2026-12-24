# 0096. Course sheets take the appearance settings of the course file

Date: 2026-12-24
Status: Accepted, extends ADR 0031 and 0034

## Context
Purple Pen stores how an event is drawn in `course-appearance`: sizes as factors on the standard, the look of the
numbers, a dot in the control circle, the purple. Print drew the sizes of the rule profile whatever the file said
(issue #32). The core has read the settings since its ADR 0060.

## Decision
- **The file applies** (decision of the user, 2026-12-24), as special objects print with the look of the file
  (ADR 0094). `[sources] course_appearance = "standard"` goes back to the rule profile for the whole event.
- **Order of factors.** Size of the rule profile, times the file's factor, times the course factor (ADR 0034). The
  circle size changes all point symbols, the line width the course lines and the out-of-bounds boundary. Dash lengths
  and hatches stay, as in Purple Pen.
- **`scale-sizes` is not taken over.** Purple Pen writes `None` by default, which prints a forest circle of 5 mm at
  1:10000. ISOM asks for 7.5 mm, and ADR 0018 follows it.
- Number font, blending, the layer of the lower purple, the automatic leg gap and the colour of the descriptions are
  not taken over. The font stays Arimo, and ADR 0034 decides the layers.
- **One source.** `Appearance::sizes` and `Appearance::purple_cmyk` give the sizes and the colour to the drawing, the
  number placement and the checks. The box of a number includes its outline.
- **Limits.** Factors from 0.25 to 4, outline and dot up to 5 mm, colour parts from 0 to 1. A value outside does not
  apply and `check` warns.
- **Notes.** A difference from the standard is information, not a warning: the course setter chose it, and `check`
  should not hold up an export for it.
- The reader of the settings keeps more texts than the others and can refuse a file they read. Then the file prints
  after the standard, with a warning.

## Consequences
- Sheets of a project whose course file has such settings change with the update. All others stay byte for byte.
- A number placed in Purple Pen stays where it is, also when a larger circle reaches it. `check` reports the gap.
- A correction made before keeps its place. `check` may say once that the position in the file has changed, because
  the gap is measured from the circle.
- courseplan writes these settings and calls print, so its sheets change too.

Source: issue #32; [design](../superpowers/specs/2026-12-24-course-appearance-design.md) approved by the user on
2026-12-24.
