# Course parts: printing a course with map exchanges on several sheets, design

Date: 2026-12-26
Status: For approval
Issue: #35

## Intent

A course with a map exchange prints on one sheet today, so a runner sees the second part at the start. Each part
must be a sheet of its own with its own controls, map section and control description.

## What is known

Purple Pen (source at commit ea4b513, `QueryEvent.cs`, `CourseView.cs`, `DescriptionFormatter.cs`, `EventDB.cs`):

- A stop with `map-exchange="true"` ends one part and begins the next. It belongs to both. `map-flip="true"` marks an
  exchange where the runner turns the map over; parts are cut the same way.
- Parts are named `<course>-1`, `<course>-2`. `$(CoursePart)` is the part number. Control numbers run on: an exchange
  at a control has the same number on both parts.
- The header of every part's description has the length and climb of the whole course.
- An exchange at a control is a plain circle where a part ends, and circle with triangle where the next begins. An
  exchange point of its own (`kind="map-exchange"`) is not drawn where a part ends; the marked route to it is. The
  row 13.5 or 15.6 stands on the part that ends there.
- The finish is missing on earlier parts unless `<part-options part="0" show-finish="true"/>` says so (`part` counts
  from 0). It is then drawn without a leg and has no row in the description.
- A special object can be limited to a part (`part` in its course list); without it, it is on all parts.
- `<print-area part="…">` gives a part its own print area.

print: a course sheet centres on the course's stops and bends unless the layout sets `centre_map_mm`. A printed
variation is an ordinary course with the settings of its base course (ADR 0086). `Stop` already has the exchange and
`map_flip`. `$(CoursePart)` is filled with nothing. A description with `fallback = "back"` makes a second page. IOF XML
courses carry no map exchange.

## Decided by the user (2026-12-26)

1. Files follow the paper: parts joined by a map flip are front and back of one PDF; a map exchange starts a new file.
2. Courses with map exchanges are split by default, in existing projects too. A key in the project file brings the
   single sheet back.
3. A part can have a layout of its own.

## Goals

1. Every part prints as a sheet that follows Purple Pen's rules above, on the course's layout or its own.
2. `check`, `export`, the MCP tools and the editor treat a part like a printed course.
3. Courses without a map exchange print byte-identical PDFs.

## Non-goals

- Reading Purple Pen's print areas. The sheet centres on the part. A fixed section comes from a layout with
  `centre_map_mm`, assigned to the part.
- Splitting score courses, or courses from IOF XML.
- Sorting or imposing sheets for a print shop.

## Anti-goals

- A control, leg or number of a later part on an earlier sheet. The finish that `show-finish` asks for and the control
  that ends the part are the only stops two parts share.
- A silent change: a project whose output changes says so in `check` and `export`.

## Behaviour

### Parts

- A course is cut at each stop that is a map exchange. An exchange at the first or last stop cuts nothing. A chosen
  variation is cut like a course (`Gabel A-1`).
- `{course}` in the title block is `<course>-<n>`; `$(CourseName)` stays the course, `$(CoursePart)` is `<n>`.
- The section centres on the stops and bends of the part, plus the finish when `show-finish` draws it.
- Special objects follow their `part`. On an unsplit course every special object of the course prints, as today.

### Files

| Course | Files |
|---|---|
| A, exchange, B | `X-1.pdf`, `X-2.pdf` |
| A, flip, B | `X.pdf` with two pages |
| A, exchange, B, flip, C | `X-1.pdf`, `X-2+3.pdf` with two pages |
| A, flip, B, flip, C | `X-1+2.pdf` with two pages, `X-3.pdf`, and a note: a sheet has two sides only |

- Parts pair up from the front. A file that holds the whole course has the plain course name.
- With `--single-file` the parts are consecutive pages. The manual says that such a file is not for duplex printing
  when it holds an odd number of pages before a flip pair.
- Front and back need one page size and orientation. If the layouts differ, the parts still go into one file, with a
  warning.
- A flip pair has no free back. `fallback = "back"` then acts as `warn`, and the note says why.

### Project file

```toml
[[assignments]]
course = "X"
layout = "a4"
# split = false      # one sheet for the whole course, as before

[[assignments]]
course = "X"
part = 2             # counts from 1
layout = "a3"
# mask = "m2"        # without it, the mask of the course's row
```

- `part` is optional; one row per course and part. A part without a row uses the course's row. `split` and
  `variations` belong to the course's row only.
- `[[description_placements]]` takes `part` too, because a spot found on one part is wrong on another. Without it the
  row applies to all parts.
- Number corrections stay per course and layout: a control has the same surroundings on both parts it is on.
- For a variation course a part row applies to that part of every variation.

### Selecting and writing

- `--course "X"` selects all parts, `--course "X-2"` one part, alone in its file. A course with exactly that name wins.
- Commands that draw a sheet (`numbers accept`, `masks window`, `descriptions accept`) take a part; given the name of a
  split course they refuse and list its parts, as they do for variations. `masks window --assign` and
  `descriptions accept` write the row of the part. `numbers accept` writes the course's row.
- `descriptions set`, `assign_mask` and the editor write the row of whatever they are given: course or part.
- `init` and `init --update` write one row per course, as today.

### Notes

| Kind | Severity | When |
|---|---|---|
| `course_parts` | info | the course prints in parts: their number and files, and how to get one sheet |
| `part_flip_page_differs` | warning | front and back of a flip pair have different pages |
| `part_flip_third_side` | warning | a flip follows a flip, so a new sheet begins |
| `part_back_taken` | warning | the description wants the back, which holds the next part |
| `stale_part_row` | warning | a row names a part the course does not have, or the course is not split |

JSON output gains `course` base name and `part` per sheet as added fields; `version` stays 1.

## Approaches

1. **Cut in core into ordinary courses (chosen by the author).** `freemapper-course` turns a course into parts, each
   an ordinary course plus what a part needs to know of the whole (number, length, climb, finish to show). print
   handles them like printed variations. Costs a core release. Drawing, descriptions, masks and checks stay
   as they are.
2. Pass a range of stops to every drawing step. No new courses, but overprint, numbers, description, masks, checks and
   centring each need the range, and one that forgets it shows a later part.
3. Let the person split the course in Purple Pen. No work here, but numbers restart and lengths are wrong.

## Constraints

- Core change first: read `part-options` and the `part` of special objects, cut the course. Additive, so that
  courseplan keeps building; its owner is told before the tag. The tag comes after green CI.
- Purple Pen's files `sampleevent8.ppen` and `relay.ppen` are fixtures already; expected parts come from its rules.
- Work is bounded: a hostile file with an exchange at every control must not multiply sheets without a cap.
- Glossary rows (Teil/part, Kartenwende/map flip), one ADR in print and one in core, both manuals, both changelogs,
  AGENTS.md.

## Behaviour to test

The four rows of the file table; numbers across an exchange at a control and at a point of its own; rows 13.5 and
15.6 on the right part; header length of the whole course; `show-finish` on and off; a special object on one part; a
part of a variation; `split = false` gives the bytes of today; a layout, mask and description placement per part; every
note; a course named `X-2` next to the split course `X`; an exchange at the first and last stop; no control of a later
part on an earlier sheet.

## Left to the builder

Type names, the cap, the wording of notes, how the editor lists parts, and whether part options live on the course or
beside it.
