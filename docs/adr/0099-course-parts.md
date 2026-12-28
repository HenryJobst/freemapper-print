# 0099. Courses with map exchanges print in parts

Date: 2026-12-27
Status: Accepted, extends ADR 0086 and ADR 0098

## Context
In Purple Pen a course can tell the runner to exchange the map (at a control or at a point of its own) or to turn it
over at a control. Print drew such a course whole on one sheet, so a runner saw the controls of every map from the
start. Issue #35 asks for one sheet per map. Three ways were open:

- cut the course in core into ordinary courses, which every later step treats like any other course;
- keep the whole course and give each sheet a range of stops, which every drawing and checking function would have
  to respect;
- let the project file name the cuts, which repeats what the course file already says.

The first was chosen. Core ADR 0067 describes the cut; this ADR describes what print does with the parts.

## Decision

### Cutting and caps
- **Cut by default.** A course with exchanges or flips prints in parts without a setting, because the course file
  asks for it. `split = false` on the course's `[[assignments]]` row prints it on one sheet, as before. IOF XML has
  no exchanges, and score courses are not cut.
- **Last step of reading.** Print cuts after the course file is fitted to the map and the variations are chosen, so
  the checks for leftover rows still see whole courses. Of a variation, each part is `<course> <code>-<n>`.
- **Caps.** At most 50 parts of one course and 2000 parts in one run. A course above a cap prints whole and gets the
  warning `parts_too_many`. The number of parts is known before anything is cut. The special objects a course hands
  on to its parts count towards core's text and point budgets, so a small crafted file cannot grow large in memory.
- **Indexes.** Looking up controls and objects by index while cutting brought a crafted file from 38 s to 0.33 s.
- **Exchange at the first stop.** It cuts nothing, because the part before it would be empty. Purple Pen counts it all
  the same, so in such a file its part numbers are one higher than print's, and an object limited to one part, or a
  finish shown on one, appears on the wrong sheet. Such a course is a mistake in the file, and it was left at that.
- **Special objects by name.** Core joins special objects to parts through a name with the control character U+001F.
  A crafted course name that contains it can at worst share one special object with another course.

### Rows
- **`part = n`** (from 1) on `[[assignments]]`, `[[numbers]]` and `[[description_placements]]` makes the row count for
  one part. `course` names the whole course; for a course with forks the row counts for that part of every variation.
  A part without a row uses the course's row.
- **A part's row replaces the course's row.** Keys are not mixed, so one row can be read without the other. The mask
  is the exception: a part keeps the course's mask until its row has `mask` or `no_mask = true`. Without that, a row
  written only to change the layout would uncover the map. White-outs of the course file still apply with `no_mask`.
- **Number corrections** go by part, then course, then layout.
- **`split` and `variations`** belong to the course's row. On a part's row they are an error. The reader cannot tell a
  written `split = true` from the default, so that one value loads on a part's row and is dropped at the next edit.

### Names and selection
- **One order for names.** A name someone types is looked up as a whole course, then as a course that prints in parts,
  a course with forks, a printed variation and last a part. A real course `Wechsel-2` therefore wins over part 2 of
  `Wechsel`. That part can then be exported only through its course (`--course Wechsel`), and its rows are written by
  hand or in the editor.
- **Course and variation together** (`--course Gabel --variant A`) always mean that variation, also when a course is
  named `Gabel A`: an explicit variant must not print another course's map.
- **`--variant` takes codes only.** `A-2` is refused with the command that works, `--course "Gabel A-2"`. A second way
  to name a part would need its own rules for replacing the project's choice.
- **`--variant` needs the course itself.** Beside the name of a part or a printed variation it is a usage error (exit 2),
  also for `--course "Gabel A" --variant A`. Older versions dropped the option and printed the sheet named, so
  `--course "Gabel A" --variant B` gave the map of A. The cost: a script with a redundant `--variant` now fails. A real
  course with forks that has the name of a part keeps its variants.
- **Commands that need one sheet** (`masks window`, `numbers accept`, `descriptions accept`) refuse a course that
  prints in parts and name its parts. `descriptions set` takes both.

### Files and flip pairs
- **Files follow the paper.** Parts divided by an exchange are separate sheets of paper and get a PDF each, `X-1.pdf`
  and `X-2.pdf`. Two parts joined by a flip are front and back of one sheet: one PDF of two pages, `X.pdf` when the
  course has no other part and `X-2+3.pdf` otherwise. A second flip in a row has no side left, so its part starts a
  new sheet with the warning `part_flip_third_side`.
- **One side alone** (`--course X-2`) goes to `X-2.pdf`, so it never replaces the pair's file.
- **Names are reserved in order.** Every course and printed variation reserves its own name first, a split course too
  even when no file of that name comes out. Files of pairs follow, then single parts. A real course keeps the name it
  had, and the part gets `Wechsel-2 (2).pdf`.
- **Written once.** The PDF of a pair is written when both sides are drawn, so a failure leaves no half pair.
- **One orientation.** With `orientation = "auto"` on both layouts, the pair takes the one that cuts off less of the
  map over both sides. If one layout fixes it, the other follows. To compare, print builds each map page of an `auto`
  pair once more, and twice when a special object fits the frame in one orientation only, because the sheet then has
  another centre in each. To allow this, `BuildReport` in core has the public field `orientation_overflow`, which costs
  courseplan one line in a test. Different page sizes or fixed orientations still give one file and the warning
  `part_flip_page_differs`.
- **No third page.** The fallback `back` of the control description needs the back of the sheet. On a pair it acts as
  `warn` and the note `part_back_taken` says so.

### Notes and commands
- **`course_parts`** (info) lists the parts and files of each cut course and names `split = false`. An export of selected
  courses has this note and the flip notes for those courses only, with the files it writes.
- **Mask that shows too much.** `part_mask_uncovers` warns when the mask of a part leaves the map visible at a control,
  start or finish that only other parts visit. It names start and finish as well as control codes. It also warns when
  the mask was made for the part and a window happens to show a neighbouring control; the text then advises smaller
  windows. `check` keeps exit code 1 there, because the program cannot know that this was intended.
- **Leftover rows.** `stale_part_row` names a row for a part the course does not have, or for a course that prints
  whole.
- **Course names in commands.** A note puts a course name into a command only when it consists of letters, digits,
  spaces and `-_.+`. Any other name is shown as `NAME` with an explanation, because no quoting is safe in cmd.exe,
  PowerShell and POSIX shells alike, and a course file may come from someone else. When the name of a part means
  another course, the notes about its mask and its numbers give the project-file row in place of a command.

### JSON
- **Added fields.** `course` stays the printed name. Sheets and files of a part have `base_course` (the course whose
  rows apply) and `part`; the two entries of a pair share `path` and `bytes` and have `page` 1 or 2. `version` stays 1.
- **`controls`** in `list_courses` counts the controls on the part's own sheet. The control where the map is exchanged
  is on both sheets, so the numbers do not add up to the course.

### Editor
- **Sheet key.** The page names a sheet by course, variation code, part and twin (which one of several sheets
  with the same three values). The printed name is not enough: part 2 of `Wechsel` and a course `Wechsel-2` share it,
  and a course file may hold two courses of one name.
- **Signature.** An edit that depends on geometry (moving an element, a corridor, a number, a window mask) carries a
  signature of the map, the course file and the other files the project names. If one has changed since the preview was
  drawn, the server refuses the edit and the page draws the sheet again. The cost is making that edit a second time.
- **Corridor for another course.** The request names the sheet the line was drawn on apart from the course that gets
  the corridor, because the points belong to the first. The width follows the print scale of the second.

### Order of the work
- **Core first.** The glossary rows of core came in the branch that brought its code. Work in print began on a local
  `[patch]` before core v0.56.0 was tagged, so the commits before the pin do not build on their own.
- **Reader split up.** Two functions of core's Purple Pen reader were split to stay under the complexity limit, which was
  left as it is. The behaviour did not change.
- **Notes in steps.** The note types and their texts came with the code that first emits them, spread over three series
  of commits, because every note needs a text before the crate compiles.

## Consequences
- Existing projects whose courses have exchanges or flips now print in parts. A PDF `X.pdf` from an earlier export stays
  beside the new `X-1.pdf` and `X-2.pdf` and still shows the whole course. A course with a single flip keeps `X.pdf`, and
  a new export replaces the old file.
- `$(CoursePart)`, which ADR 0098 left empty, prints the number of the part. It stays empty on a whole course.
- Courses without exchanges print the same bytes as before. This was shown by comparing 42 PDFs of the base and the
  branch once; the test suite only compares `split = false` with an uncut course, so a later change is not caught.
- Whole courses keep their share of the time budget for the number search, whatever other courses are cut into.
- Print does not read the print areas Purple Pen stores per part. A sheet centres on its part, and a layout with
  `centre_map_mm` changes that.
- *Amended 2026-12-28:* three faults older than the parts, first left as they were, are corrected.
  - Special objects are matched to courses by name. When `Gabel A` was a course with forks of its own, or one the reader
    refused, its objects also showed on the printed variation A of `Gabel`. Print now takes the name of a printed variation
    off the lists of the file before it adds the variations. Nothing else is printed under that name, because a course that
    prints whole keeps it.
  - The names of variations that print adds to special objects count towards a budget of 16 MiB, the size core uses for the
    names of parts. 5000 objects on 100 variations took about 130 MB before; the caps on both allow some 5 GB. Past the
    budget the course file is refused. Print does this itself and no longer calls core's `share_specials`, so core stays
    as it is.
  - The test whether a special object fits the frame takes the page that prints, `page_mm` included. It took the nominal
    paper before. Sheets with `page_mm` and special objects can therefore centre differently, unless the layout has
    `centre_map_mm`. A setting that keeps the old centre was rejected, since it would keep the fault.

Source: issue #35; [design](../superpowers/specs/2026-12-26-course-parts-design.md) approved by the user on 2026-12-27;
[design of the amendment](../superpowers/specs/2026-12-28-special-objects-design.md) approved on 2026-12-28.
