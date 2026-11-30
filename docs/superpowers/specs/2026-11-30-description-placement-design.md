# Control description placement per course: design

Date: 2026-11-30
Status: Draft for approval

## Intent

The control description box hangs on a fixed corner of the layout today (ADR 0037). Every course that prints with
that layout gets it in the same place, and the box can cover map detail the runner needs. A course setter wants to
place the box per course, wants the program to find a free spot when asked, and wants a way out when there is none:
leave the box off, or print it on the back of the map. The box keeps the size the standard gives.

## Goals

1. A position per course, set by hand: a corner and offset like today's anchor, or dragged in the editor.
2. An automatic position (`auto`): the box goes where it covers no part of the course, no other sheet element and as
   little map detail as possible.
3. The size is the standard's 6 mm. If it does not fit, the automatic shrinks it in steps within the standard
   (5 mm); 4 mm only as the last step and only with a warning. The project file sets the lowest size the
   automatic may use (`[print] min_cell_mm`, default 4; Berlin/Brandenburg: 5), so a person decides whether 4 mm
   is allowed at all.
4. A fallback per course when no spot fits at the smallest allowed size: `warn` (keep the box at the best spot and
   warn, as today), `omit` (leave the box off, with a note) or `back` (print it on a second PDF page).
5. The same through the command line, the MCP tools and the editor, as for every project setting (ADR 0001).

## Non-goals

- Descriptions for courses from IOF XML (they have none, ADR 0037). Splitting a long box into columns. Automatic
  placement of other sheet elements.
- Deciding what map detail matters by meaning. The automatic weighs ink by colour class as the control numbers do.
- A different cell size per sheet by the program's own choice above 6 mm.

## Anti-goals

- A box under 5 mm in a profile that says 5 mm.
- An automatic result that changes between runs of the same project (the PDFs must repeat).
- A silent change of an existing project: a project without the new table prints as before.

## Constraints

- The standard (IOF control descriptions): square cells of 5 to 7 mm. The profile `iof-print` uses 6 mm
  (rule `iofprint.description.cell`). Today `cell_mm` is accepted from 4 to 10 mm without a note; this design adds
  one below 5 mm.
- The sheet already has the obstacles: control circles, start, finish and legs (ADR 0034, 0037), the elements of
  the layout, and the map frame. `numbers.rs` and `placement` score map ink under a number with the weights of the
  rule `placement_weights`. The automatic reuses both.
- `rule_overlays` in the project file can only name overlays that are embedded in the program (`load_rule_set`),
  so a regional minimum cannot be an overlay file of the person. The lowest allowed size is therefore a key of the
  project file's `[print]` table and needs no change in `freemapper-printrules`.
- Nothing in the project file changes unless the person sets it (like `numbers accept`).
- Dependencies, toolchain, bilingual docs and ADR rules as in `CLAUDE.md`.

## Approaches

1. **A table per course in the project file (chosen).** `[[description_placements]]` with `course`, `at`
   (`auto` or a fixed anchor), `fallback` and an optional `cell_mm`. Matches `[[numbers]]`: the file is the
   record, `accept` freezes an automatic result, every front end writes the same table. Cost: a new table, a
   command, a tool, an editor control.
2. **One element per course.** The element gets a `course` field and `auto` as an anchor. Smaller change, but 20
   courses mean 20 elements, and a fallback does not belong to an element.
3. **Automatic only.** Fastest, but the first wish (position by hand per course) stays open.

Chosen: 1, because the three wishes (position, automatic, fallback) are all settings of one course and the
project already keeps per-course settings this way.

## Design

**Table.** `[[description_placements]]`, at most one per course name (a second is a load error that names both
lines). Keys: `course` (name as in the course file), `at` (`"auto"`, or a table `{ to = "page"|"map_frame",
corner, offset_mm = [x, y] }`; default `"auto"`), `fallback` (`"warn"`, `"omit"`, `"back"`; default `"warn"`),
`cell_mm` (optional, 4 to 10 mm, replaces the profile's 6 mm as the starting size). A course without a row keeps
today's behaviour: the layout's `control_descriptions` element decides. A row without such an element still
draws a box, because the row is the instruction. A fixed `at` replaces the element's anchor for that course only.

**Size ladder.** Start size `s0` = the row's `cell_mm`, else the element's `cell_mm`, else the profile's 6 mm.
The automatic tries `s0`, then 5.5, 5, then 4 mm, each only when it is at least the profile's lowest size
(`[print] min_cell_mm`, default 4.0) and below `s0`.
For a course with a row, a box under 5 mm gives the note `DescriptionBelowStandard` (warning) with the size, also
when the size comes from a `cell_mm` by hand. A row's `cell_mm` under `min_cell_mm` is refused when the project
loads, with an error that names both keys. An element's `cell_mm` (or the profile's size) under `min_cell_mm` is
not refused: a course with a row prints the box at that start size with the warning `DescriptionBelowMinimum`, with
the minimum. A course without a row gets neither size note; the element's box prints as before. A fixed position
never shrinks the box.

**Automatic position.** For each size, in order, candidate positions form a grid (2 mm; on a page larger than A2
coarser, at most 300 positions per side) over the page inside a 2 mm page edge, the passe-partout included,
starting at the top left of that area. The map frame line is an obstacle of half its width; a box may touch it, so
with `border_mm = 0` a box can sit flush against the frame. A candidate is out when the box
intersects a control circle, the start, the finish, a leg symbol or a control number of the course, the box of any
other sheet element (logo, title block, text, scale check bar, credit and copyright line, the default footer),
or the page edge. The description never covers a logo or a lettering of the sheet; a sheet element is never moved
for it. Among the rest the score is the ink under the box
(weighted by `placement_weights`, summed over the box area from the page's drawn objects; text objects of the
map, such as names and labels, count with the highest class factor, so the automatic avoids them when it can,
but a map label alone does not rule a spot out) plus a small tie-break
that prefers a corner of the map frame, then the smaller grid index, so the result repeats. The first size with a
candidate wins. The result is the box's corner on the page; it is not stored unless the person runs `accept`.

**Fallback.** When no size has a candidate: `warn` places the box at the best candidate of the start size ignoring
the course, control number and element exclusions (the map frame line still counts) and gives `ElementCoversCourse`
as today, `DescriptionCoversElement` for each element and `DescriptionCoversNumber` for the control numbers it
covers; `omit` draws nothing and gives the note
`DescriptionOmitted` with the course; `back` leaves the sheet without the box and adds a second page.

**Back page.** The PDF of the course gets a second page of the same size as the first: a white page, the box at
`s0` (shrunk only by the ladder above if it does not fit inside the layout's `margin_mm` and above the credit line),
upper left at the passe-partout of the layout, with the course name and event title above as the box already
carries them, and the credit line. A box that covers the credit line even at the smallest size gets
`DescriptionCoversElement`.
`export --single-file` appends it after the course's front page. `check` shows it through the Info note
`DescriptionOnBackPage` of the course; it has no summary line of its own.

**Accept.** `descriptions accept --course <name>` writes the automatic result of that course as a fixed `at`
(`to = "page"`, corner and offset of the resolved position) and the size that was used into `cell_mm`, so the
person can move the box by hand afterwards. It never replaces a row that has a fixed `at`.

**Surfaces.** Command `descriptions [list] <project> [--course <name>]` lists per course the row, the resolved
position, size and cell size, and the notes. `descriptions set <project> --course <name>` takes
`--at auto|<corner>[:<x>,<y>][:page|frame]` (offsets 0 when left out), `--fallback warn|omit|back`, `--cell-mm` and
`--dry-run`; `descriptions accept <project> --course <name>` takes `--dry-run`. A dry run makes every check of the
write and writes nothing. The MCP tools match the command one to one: `list_descriptions` returns what
`descriptions list` prints (row, `placed`, notes, and the lines as `messages`); `set_description_placement` takes
the same fields as `set`, `at` also as an anchor object, plus `accept` (alone) and `dry_run`; `check_project`
reports the resolved box per course in `description`. The same input gives the same row, numbers (to 0.001 mm)
and messages; a command's exit code 1 or 2 is a tool error with the same message. Editor: see the next paragraph.

**Editor.** On a course sheet the description box can be selected (click on the box, or its entry in the tree)
and moved by hand like every element: drag with the mouse (snaps to 0.5 mm), or the arrow keys, 0.5 mm per
press, and with Shift a larger jump of 5 mm. The same keys hold for every element the editor moves (logo, text,
title block, scale check bar, credit and copyright line, the description box): without Shift the small step of
0.5 mm, with Shift the large step of 5 mm. Today Shift gives 1 mm; this design changes that to 5 mm for all of
them, so the editing stays consistent. The move writes the course's row of `[[description_placements]]` as a
fixed `at` (`to = "page"`, nearest corner, offset), so it never touches the layout's element or the other
courses; on the layout sheet (no course) the box still moves the element as today. A move is one change for
undo and redo. The form of the selected box shows the course, `at` (auto or fixed, with a button "Back to
automatic"), `fallback`, `cell_mm` and the resolved size, and the notes of the course (covered element,
below the standard size) appear at once. The box is drawn at its resolved position while the person drags; it
keeps its size while dragging (a fixed `at` never shrinks it). A move that would take the box past the page edge
stops at the edge. The shared-element question of the editor does not apply, because the row belongs to one
course.

**Notes.** New `SheetNote`s: `DescriptionBelowStandard { course, cell_mm }` (warning), `DescriptionBelowMinimum
{ course, cell_mm, min_mm }` (warning), `DescriptionOmitted { course }` (info), `DescriptionOnBackPage { course }`
(info), `DescriptionCoversElement { course, id }` (warning: a fixed position or a `warn` box that intersects another
element, the footer included, or a back page box over the credit line, named by id), and `DescriptionCoversNumber
{ course, controls }` (warning: a `warn` box over control numbers). The existing
`ElementCoversCourse` and `NoDescriptionBox` stay.

**Project key.** `[print] min_cell_mm`: the lowest cell size in mm the automatic may use, 4 to 7, default 4.0. A
value above a row's `cell_mm` is refused when the project loads (the error names both keys). A value above the
element's `cell_mm` or the profile's size is not refused; the box prints at that start size with
`DescriptionBelowMinimum`. The manual says
that Berlin and Brandenburg ask for at least 5 mm, so a project there sets `min_cell_mm = 5.0`. The command
`descriptions` and the MCP tool read it; the editor shows it next to the fallback control. No core change.

**Docs.** ADR (placement per course, size ladder, back page, `[print] min_cell_mm`), glossary rows (Platzierung der
Beschreibung, Rückseite), manual chapter (de/en) with the table keys and an example, AGENTS.md and README tables,
both changelogs, the manual's check-notes table.

## Calls made after the builder check

These were open when a reader first saw the design. They are my calls; correct any of them.

- **`fallback` governs `auto` only.** A fixed `at` is a decision of the person: it never shrinks, never falls back,
  and behaves as today (`ElementCoversCourse` when it covers the course, the box left out with
  `NoDescriptionBox` when it would leave the page), plus `DescriptionCoversElement` when it covers a logo or
  another element. The fallback is the answer to "no free spot found".
- **`accept`** writes a fixed `at` and `cell_mm` only when `auto` found a spot (also one of size under 5 mm, with
  its warning). When the result was `warn`, `omit` or `back`, the course has no row, or the row has a fixed `at`
  already, it writes nothing and says why (exit 2, like `numbers accept` without a proposal; the first build used
  1, the final fix wave changed it, ADR 0081). It keeps the row's `fallback`.
- **Size ladder:** the sizes are the fixed list 7, 6.5, 6, 5.5, 5, 4 mm, cut to those that are at most `s0`
  and at least the profile's `min_cell_mm`. A start size above 6 mm is therefore tried first and then the ladder
  goes down through the standard's 6 mm. A start size under 5 mm gives only itself.
- **CLI:** `descriptions` is a command with the subcommand `accept` (as `numbers accept`): `descriptions set
  <project> --course <name> [--at …] [--fallback …] [--cell-mm …]`, `descriptions accept <project> --course
  <name>`, and `descriptions <project> [--course <name>]` alone lists the resolved position, size and notes of
  every course (or the one). `--dry-run` belongs to `set` and `accept` (the final fix wave added it to `accept`, to
  match the MCP tool). The earlier flag spelling `--accept` is dropped.
- **`min_cell_mm` is a project key, not a rule value** (the person's wish after the first draft). A project without
  it prints as before; the automatic is the only user of 4 mm, so the default 4.0 changes nothing for old files.
- **Back page and export:** the per-course PDF has the same two pages as the single file. `export.rs` already
  merges single pages into one file for `--single-file`; the builder uses that for the pair of one course. If the
  page builder cannot emit a second, nearly empty page without a core change, a core release comes first and the
  plan says so. The report of a sheet carries a `back_page: bool`. A layout without a passe-partout uses the
  layout's `margin_mm`, which every layout has (default 8 mm).
- **Order of work on a sheet:** the description element is placed after every other element and after the map is
  drawn, so the automatic sees their boxes and the ink. Today it is placed in the order of the element list, and
  its exclusion check `ElementCoversCourse` runs afterwards; the builder moves it to the end for `auto` only, so
  fixed positions and old projects keep their order.

## What is left to the builder

- Grid step, tie-break weights and the exact obstacle shapes, as long as the result repeats and passes the tests
  below.
- The two step sizes live in one place in the editor script (`SNAP_MM` for the small step, one new constant for
  the large step) and every key move uses them. The manual (editor chapter, de and en) and the help text of the
  editor name them.
- Wording of notes and help (through the `unslop` and `humanizer` skills).
- Whether the back page reuses the page builder directly or a small second sheet type.

## Tests that matter

- A project without the table prints byte-identical PDFs to today's.
- The automatic result repeats over two runs and over the order of courses.
- A course whose only free spot needs 5 mm gets 5 mm and no warning; one that needs 4 mm gets the warning; with
  `min_cell_mm = 5.0` in `[print]` it takes its fallback.
- The automatic never picks a spot that intersects a logo, a text element, the title block, the scale check bar,
  the credit or copyright line, the footer or a control number; a fixed `at` over one of them warns with
  `DescriptionCoversElement`.
- Fallback `omit` draws no box and no `ElementCoversCourse`; `back` gives a two-page PDF whose page 2 holds the
  box at `s0`; `warn` equals today's.
- A fixed `at` never shrinks the box; a second row for one course is refused; an unknown course is refused.
- `accept` followed by `check` gives the same sheet as `auto`.
- The tool, command and editor write the same table; the tool and the command give the same answers, messages and
  refusals for the same input.
- In the editor, arrow keys move any selected element, the description box included, by 0.5 mm and Shift+arrow by
  5 mm, and a mouse drag snaps to 0.5 mm; each is one undo step and writes only the course's row (a server test, as for the frames op).
