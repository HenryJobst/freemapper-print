# 0094. Special objects print as in Purple Pen

Date: 2026-12-23
Status: Accepted, narrows ADR 0092

## Context
Four kinds of special objects were missing from the sheets, and lines and texts printed single and purple whatever the
course file said (issue #31). The core draws them all with their look since v0.51.0 (core ADR 0063).

## Decision
- `LoadedCourses::looks` holds the styles of the `.ppen` and its decoded images. The file is parsed a second time for the
  styles, because the core has no reader that gives variations and styles together.
- An image is decoded with the limits of a logo (ADR 0019) and at most 50 million pixels per course file, damaged images
  included. An image that is neither PNG nor JPEG, is damaged or above a limit keeps the note `special:image`. The
  other kinds have no note any more. The new dependency `base64` was in the lock file already, through `usvg`.
- The font stays Arimo. A font it replaces joins the note `substituted_fonts` of the sheet.
- The description box of Purple Pen is not drawn (decision of the user): it fits the page of Purple Pen and not the
  layout, and `descriptions set` places the box per course.
- The new kinds widen the frame around a course like the others: only while the wider box still fits.

## Consequences
Sheets with coloured lines or texts change. Texts are larger than before, because the size in the file is the height of
a digit. A course whose file has objects far from it can sit elsewhere in the frame than before.

Source: issue #31; design approved by the user on 2026-12-23.
