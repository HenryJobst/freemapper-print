# Appearance settings of the course file: design

Date: 2026-12-24
Status: Accepted by the user on 2026-12-24 (approach A)

## Intent
Purple Pen lets a course setter change how an event is drawn: circle size, line width, number height, purple and
more (`course-appearance`). Print ignores all of it and draws the sizes of the IOF profile (issue #32). A sheet should
show what the setter chose in Purple Pen, as special objects do since v0.21.0 (ADR 0094).

## Goals
- Values in the `.ppen` that differ from the default apply to every course sheet, preview included.
- `check` names what differs from the standard.
- One key in the project file goes back to the plain standard.
- A course file without such values, and every IOF XML file, prints byte-identical to today.

## Non-goals
- `scale-sizes` is not taken over. Sizes keep growing with the print scale as the IOF standards set (ADR 0018). `None`
  would print a 5 mm circle on a forest map at 1:10000, where ISOM asks for 7.5 mm.
- The number font stays Arimo. `blend-purple`, `lower-purple-layer`, `auto-leg-gap-size` and the colour of the
  descriptions are not read; ADR 0034 decides the layers.
- No editor form and no command that changes these values. They are changed in Purple Pen or courseplan.

## Approaches
1. **A: the file applies (picked by the user).** Consistent with ADR 0094. Existing projects whose file has such
   values print differently after the update.
2. B: the standard applies until the project file asks for the file's values. No sheet changes by itself, but whoever
   misses the note prints something else than Purple Pen shows.

## Design
Checked against Purple Pen at 201417f (`CourseObject.cs`, `EventDB.cs`).

| Value | Effect |
|---|---|
| `control-circle-size-ratio` | factor on circle, start, finish, crossing points, first aid, refreshment, forbidden crosses and the bar of a map issue point |
| `line-width-ratio` | factor on circles, start, finish, legs, marked routes, crossing points and the out-of-bounds boundary; dash lengths, hatches and line objects with a look of their own stay |
| `number-size-ratio` | factor on the height of control numbers and codes |
| `number-bold` | numbers in Arimo Bold |
| `number-outline-width` | white outline in mm around the numbers, opaque, over the map |
| `center-dot-diameter` | filled dot in mm in the centre of each control circle, upper purple |
| `purple-cyan`, `-magenta`, `-yellow`, `-black` | the course colour, only when all four are there |

- **Order of factors.** Standard size of the map kind, times the file's ratio, times the course factor of the print
  scale. Values in mm (dot, outline) take the course factor too.
- **One place.** The sizes and the colour of a sheet come from one function in print, so drawing, number placement, the
  mask check and the frame around a course use the same values. Number placement measures the bold and outlined number.
- **Core.** `read_ppen_full` reads the settings, but refuses files for texts and punch patterns that have nothing to do
  with the look. A new reader, `read_ppen_with_appearance`, reads the settings alone (found in the review). When one of
  them has no usable value, print follows the standard and `check` names it. `freemapper-render` gets a new
  function for bold, outline, dot and the circle ratio of the two symbols with fixed sizes; the present signatures
  stay. This needs a core release.
- **Project key.** `[sources] course_appearance = "file" | "standard"`, default `"file"`, for the whole event.
- **Notes.** One Info note per event lists the applied differences, for example "circle 120 %, line 80 %, own purple".
  Info does not change the exit code. With `"standard"` the note says that the file has values that are not used.
- **Limits.** Ratios from 0.25 to 4, outline and dot from 0 to 5 mm, colour parts from 0 to 1. A value outside is not
  applied, and a warning names it.
- **Documents.** ADR 0096, glossary rows with courseplan's names ("Erscheinungsbild / appearance"), manual chapter 8,
  AGENTS.md (note kinds), changelog.

## Order
1. Core: drawing function with tests, release.
2. Print: sizes and colour in one place, key, notes, documents.
3. Tell courseplan, which calls print and lets people set these values: its sheets change.

## Left to the builder
Names in the core, whether the outline width counts per side (as Purple Pen's framing line draws it), the fixture, and
the wording of notes and manual. The limits are Claude's call.
