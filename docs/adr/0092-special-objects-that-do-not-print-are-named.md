# 0092. Special objects that do not print are named

Date: 2026-12-23
Status: Accepted

## Context
Up to core v0.41 the reader did not know Purple Pen's registration mark, optional crossing point, temporary
construction and image, and gave a note for each kind. Core v0.42.0 reads them, so the note went away. Print does
not draw them (issue #31), and in v0.20.0 they were missing on the sheet without a word. The course setter then
prints a map without the crossing or construction site they drew for the runners.

## Decision
- Print adds a note per kind itself when it loads the courses: `CourseNote::UnknownElement("special:<kind>")`, the
  note such a kind gave before and `rectangle` and `ellipse` gave until ADR 0093. The JSON kind stays
  `course_unknown_element`, it is a warning, and `check` exits 1.
- `descriptions` gives no note. It marks where Purple Pen puts the description box; print places its own.
- The match over `Special` names every kind without a catch-all, so a kind added in the core stops the build of
  print until someone decides whether it prints.

## Consequences
A project with such an object gets exit code 1 from `check` again, as before v0.20.0. When #31 draws a kind, its
arm moves to the drawn ones.
