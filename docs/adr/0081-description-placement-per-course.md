# 0081. Description placement per course

Date: 2026-11-30
Status: Accepted, amends [0037](0037-control-description-box.md)

## Context
The control description box hangs on a fixed corner of the layout (ADR 0037). Every course on that layout gets it in
the same place, and on some sheets the box covers map detail or part of the course. A course setter wants to place
the box per course, wants the program to find a free spot when asked, and wants a choice when there is none: leave
the box off, or print it on the back of the sheet. The standard (IOF control descriptions) asks for square cells of
5 to 7 mm; the profile `iof-print` uses 6 mm. Some regions ask for more: Berlin and Brandenburg want at least 5 mm.
`rule_overlays` can only name overlays embedded in the program, so a regional minimum cannot come from a file of
the person. The design is `docs/superpowers/specs/2026-11-30-description-placement-design.md`.

## Decision
- The project file gets the table `[[description_placements]]`, at most one row per course: `course`, `at`
  (`"auto"` or an anchor `{ to, corner, offset_mm }`, default `"auto"`), `fallback` (`"warn"`, `"omit"` or
  `"back"`, default `"warn"`) and `cell_mm` (4 to 10 mm, optional). A second row for a course is a load error. A
  course without a row prints as before: the layout's `control_descriptions` element decides, and the PDFs do not
  change. A row draws a box even on a layout without that element. A row for a course from IOF XML, or for a course
  without descriptions, is ignored, and the sheet notes why it has no box as before. A row for a course the course
  file no longer has stays in the file (stale data, ADR 0025).
- `[print] min_cell_mm` (4 to 7, default 4) is the smallest cell the automatic may use. It is a key of the project
  file, so `freemapper-printrules` does not change. A row's `cell_mm` below it is a load error
  that names both keys. The manual names Berlin and Brandenburg as an example for `min_cell_mm = 5.0`; the program
  applies no regional rule of its own.
- The start size is the row's `cell_mm`, else the element's, else the profile's. The automatic tries the start
  size, then each of 7, 6.5, 6, 5.5, 5 and 4 mm that is smaller than the start and not under `min_cell_mm`. A start
  under `min_cell_mm` is tried alone. A box under 5 mm gets the note `description_below_standard` (warning), and one
  under `min_cell_mm` gets `description_below_minimum` (warning).
- The automatic searches a 2 mm grid over the page inside a 2 mm page edge, the passe-partout included. A
  candidate is out when it touches a control circle, the start, the finish, a leg, a control number, another
  element's box (the footer included) or the map frame line, so a box never straddles the frame. Among the rest it
  takes the least map ink, weighted by colour class with `placement_weights` as the control numbers are; map text
  counts with the highest weight, and north lines and the base area of a sprint map do not count. Ties go
  lexicographically to the smaller distance between a box corner and the matching corner of the map frame, then to
  the smaller grid index, so the result repeats from run to run. The first size with a candidate wins. Only `auto`
  places its box after every other element and after the map; a fixed box keeps its place in the element order.
- `fallback` applies to `auto` only, when no size has a candidate. `warn` prints the box anyway at the best spot
  of the start size, ignoring the course and the other elements, and warns with `description_covers_element` for
  each element it covers and `element_covers_course` for the course. `omit` leaves the box off with
  `description_omitted` (Info). `back` leaves it off the sheet and adds a back page with
  `description_on_back_page` (Info).
- The back page has the size of the front page: white, the box at the start size (down the ladder if it does not
  fit) with its upper left corner at the layout's `margin_mm`, and the credit line. The PDF of the course has both
  pages, and `export --single-file` puts the back page after the course's front page.
- A fixed `at` is the person's decision. It never shrinks and never falls back. A box past the page edge is left
  out with `no_description_box` as before, a box over the course gives `element_covers_course`, and a box over
  another element gives `description_covers_element`.
- The command `descriptions` lists the box of every course (or of `--course`) with position, size and notes.
  `descriptions set <project> --course <name>` writes a row with `--at auto|CORNER:X,Y[:page|:frame]`,
  `--fallback`, `--cell-mm` and `--dry-run`; keys left out keep their value. `descriptions accept <project>
  --course <name>` turns the spot `auto` found into a fixed `at` (`to = "page"`, the nearest of the four page
  corners, the offset) and writes the cell size used into `cell_mm`; the fallback stays. It refuses a missing
  row, a fixed row and a course where no spot was free (`warn`, `omit` or `back` came into play). The MCP tool
  `set_description_placement` does the same (`accept: true` goes alone), and `check_project` reports where each
  box went in the field `description` (`rect_mm`, `cell_mm`, `auto`, `fallback`).
- In the editor the description box on a course sheet can be selected and moved; the move writes the course's row
  as a fixed `at` at the nearest page corner, never the layout's element. On a layout sheet the box moves the
  element as before. The form shows the position, the fallback, the starting cell size, the printed size and
  `min_cell_mm`, with "Back to automatic", or "Place automatically" for a course without a row.
- Every element the editor moves takes 0.5 mm per arrow key and 5 mm with Shift (before: 1 mm). A drag snaps to
  0.5 mm.

## Rulings made while building
- `set_description_placement` in the library returns `Result<(LoadedProject, Change), ProjectError>` like
  `set_assignment`. The brief named an `EditError` that does not exist. Cost: none known.
- A fixed `at` is written as a sub-table `[description_placements.at]` when the whole file is serialised, and inline
  by the edit function. Both load the same. Cost: two spellings in files.
- The automatic searches the whole page inside the page edge, the white passe-partout included, and the four edges
  of the map frame are obstacles of half the frame line width. Cost: on a layout with a wide passe-partout the box
  goes there whenever it fits, because white paper has no ink. A person who wants it on the map sets a fixed `at`.
- `DescriptionResult.fallback` marks a box that `warn` put down; `descriptions accept` refuses it. A fixed row is
  sized by the element's `cell_mm` when it has none of its own and gets the size notes. Several
  `control_descriptions` elements on a layout give one box under the first element's id. Cost: a second element
  is ignored on course sheets with a row.
- The ink ignores masks: map under a mask still counts. Cost: on a window course the automatic may avoid a spot
  that is white on paper.
- The grid starts at the top left of the searched area. A box at the right or bottom edge may sit up to 2 mm away
  from it. Cost: a corner spot is not always flush.
- Two-page PDFs (back page) use the fixed compression 6 of `MultiPagePdf`, which has no setting. Cost: `check` and
  `export` compress these files differently from one-page courses.
- Refusals of `descriptions accept` end with exit code 1, because the command line is right and the project has
  nothing to accept. `numbers accept` without a proposal ends with 2. Cost: two accept commands differ in exit
  code; the manual says so.
- The editor moves the description only on the course's own layout. On another layout the server refuses with 422
  and the form says which layout to choose. A position computed on a page of another size would shift silently in
  the export. Cost: a course shown on a foreign layout cannot be moved there.
- `warn` prints the box at the best spot of the start size, ignoring the course and element exclusions, and warns.
  The texts of the command line, the MCP tool and the manual say exactly that.
- A course without a row offers only "Place automatically" in the editor form. The form cannot clear `cell_mm`; an
  empty field keeps the value. Cost: removing `cell_mm` needs the project file.

## Calls made after the design check
- `fallback` governs `auto` only; a fixed `at` behaves as described above.
- `accept` writes only when `auto` found a spot (also one under 5 mm, with its warning) and keeps the row's
  `fallback`.
- The size ladder is the fixed list 7, 6.5, 6, 5.5, 5, 4 mm, cut to the sizes between `min_cell_mm` and the start.
- `descriptions` has the subcommands `list` (also the default), `set` and `accept`, like `numbers accept`;
  `--dry-run` belongs to `set`. The flag `--accept` of the first draft is dropped.
- `min_cell_mm` is a key of the project file (the person's wish after the first draft), and a project without it
  prints as before.
- The per-course PDF has the same two pages as the single file; the report of a sheet carries `back_page`.
- The automatic box is placed last on the sheet, after the map; fixed boxes and old projects keep their order.

## Consequences
- Old projects print byte-identical PDFs; nothing changes until the person writes a row.
- A course setter can keep one layout for all courses and still keep each box off its course.
- The automatic result repeats, but it moves when the map or the course changes. `descriptions accept` freezes it.
- Open: a box that `warn` places can cover a control number without a note of its own; the automatic may sit on
  masked map; the search cost grows with the page area.
