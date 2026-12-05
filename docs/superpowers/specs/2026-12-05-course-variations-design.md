# Course variations: printing forks and loops from the `.ppen`, design

Date: 2026-12-05
Status: Implemented
Issue: #22

## Intent

A course with forks or loops (Purple Pen variations) is left out today with a note. Every runner needs a map, so
each course variation must be printable as a sheet of its own, with its control description, one file per
variation and a name that shows the variation. Today that works only through Purple Pen's IOF XML export, and
print reads no control descriptions from IOF XML.

## What is known about Purple Pen (research, Purple Pen source, BSD 3-clause; test files copied with their licence text, see the core fixtures README)

- A fork or loop is a `course-control` with `variation="fork|loop"`, `variation-end="<id>"`, a `next` and an ordered
  list of `<variation course-control="<id>"/>` children (one per branch start; every member of the group carries the
  same list). The trunk is walked by `next`; at a split the group list gives the branches until `variation-end`.
- Letters are not stored. One letter per branch start of a course, `A` to `Z`, then `a` to `z`, in the order the
  branches appear when Purple Pen walks the course; a loop's exit has none. The code of a variation is the letters
  of the branches taken, in the order walked (`ABC`, `AEFDCI`). The name Purple Pen gives a variation is
  `<course name> <code>` (`Course 1 ABC`); a relay leg is `<team>.<leg>`.
- Number of variations: forks in sequence multiply, the branches of one fork add, a loop of m branches multiplies by
  m! (a loop visits every branch once, in any order).
- The combinations assigned to relay teams and legs are not in the `.ppen`; Purple Pen computes them with a seeded
  random search. The IOF XML 3.0 export has them: `TeamCourseAssignment` with, per leg, `CourseName` (`<course> <code>`)
  and `CourseFamily` (the course name).
- No file of either repository holds a variation course; real samples are in Purple Pen's own repository.

## Goals

1. The `.ppen` reader (in freemapper-core, `freemapper-course`) reads forks and loops into a model that can name a
   course's variations: count them without enumerating, enumerate on demand up to a cap, give each a code and its
   controls in order, and flag the controls where a variation differs.
2. print draws a chosen variation as an ordinary course sheet (same layout, mask, description rules, notes as a
   plain course), titled and named `<course> <code>` (file `<course> <code>.pdf`), with the control description of
   exactly that variation.
3. The person chooses the variations:
   - in the project file, per course: `variations = ["ABC", "BAB"]` (on the course's `[[assignments]]` row);
   - on the command line: `export --course "Course 1" --variant ABC --variant BAB`; the MCP `export_project` takes
     `variants` the same way;
   - from the IOF XML team table when the project names one: `[sources] assignments = "teams.xml"`; print reads its
     `TeamCourseAssignment` rows and takes every distinct `<course> <code>` of a family as chosen. Chosen from both
     places means the union.
4. Without a choice a course with variations is left out with a note as today, but the note now says how many
   variations it has and how to choose (and, for up to 50 variations, lists the codes).
5. `check` draws every chosen variation and lists their notes like any course; a code that does not exist is an
   error that lists some valid ones.

## Non-goals

- Re-implementing Purple Pen's seeded random relay assignment. Teams and legs come from the IOF XML or not at all.
- Printing all variations at once without a choice, writing variations back to a `.ppen`, patching a `.ppen` that
  has variations (`patch` keeps refusing those).
- Variations in IOF XML courses beyond what an IOF XML course is today (one course each).

## Anti-goals

- A silently missing or wrong variation on a map that a runner uses. A wrong letter assignment is worse than none:
  the letters must follow Purple Pen's rule exactly, and the reader refuses a course whose structure it cannot walk.
- Unbounded work: a loop of 8 branches has 40,320 orders. Counting never enumerates; enumeration has a cap; a
  chosen list has a cap.

## Decisions

- **Where:** reader and model in `freemapper-course` (owner: this project; core change, tag), print side in this
  repository. Local `[patch]` to `../freemapper-core` only in development.
- **Letters and codes:** exactly Purple Pen's rule (above). The module that assigns them has a table-driven test
  from Purple Pen's published examples (`ACDEFH`, `AEFDCI`) rebuilt as hand-made `.ppen` fixtures; real sample files
  of Purple Pen may be added as fixtures only with their licence text and a README naming source and commit.
- **Selection by code:** codes compare case-sensitively (Purple Pen uses `a` to `z` for letters 27 to 52).
- **Caps (builder to set exact values):** count with saturating arithmetic; enumerate at most 5,000 variations;
  refuse a chosen list longer than 500.
- **Descriptions and numbering:** a variation's control numbers and description rows follow its own path, as Purple
  Pen numbers a variation course.
- **Names:** title block `{course}` shows `<course> <code>`; PDF `<course> <code>.pdf`; with `--single-file` the
  sheets follow the course's variations in the order chosen.
- **IOF XML source:** the team table file is its own source (`[sources] assignments`), read-only, and may name
  families that do not exist in the `.ppen` (note, ignored).
- **Notes (stable codes):** `course_variations` stays for the unchosen case and gains the count and codes;
  new `variation_unknown` (error), `variation_too_many` (warning/error at the caps), `variation_assignments_unmatched`
  (info).

## Approaches

1. **Reader in core + choice by code (chosen).** The structure Purple Pen stores is read exactly; the choice is
   explicit. Costs a core change and a core release.
2. Take variations from IOF XML only. Rejected: no control descriptions, and the issue asks for the `.ppen`.
3. Re-implement Purple Pen's relay assignment. Rejected for now: a .NET legacy random generator and a 100-try
   search, without an oracle at hand beyond Purple Pen's baselines.

## Behaviour to test

Letters and codes of Purple Pen's examples; count formulas (fork 2, loop of 3 = 6, nesting, sequence); a loop of 8
counts 40,320 without enumerating and refuses to enumerate over the cap; a nested fork; two members with the same
control id; broken structure (missing `variation-end`, a member without the list, a cycle) is an error, not a
panic; a chosen variation prints a sheet whose description equals the course with only its path; selection from
project, command line, MCP and IOF XML (union, unmatched family); an unknown code; a course without a choice is left
out with the new note; plain courses print exactly as before (PDF bytes equal on the existing fixtures).

## What is left to the builder

Model types and names in `freemapper-course`, the walk algorithm, exact caps, the layout of the notes' texts, the
CLI spelling details, how `--single-file` and `--course` interact.

## Risks

- No real sample at hand: the first real `.ppen` with variations may show structure the research did not. The reader
  refuses what it cannot walk; the person's own file is the test (a request to the user for one real file, kept
  private, used only locally).
- Letter order for forks nested inside the walked branch is verified only for the loop-with-nested-fork case in
  the research; the plan makes Purple Pen's own sample files (variations.ppen, with expected strings in its tests)
  the oracle.
- A core change needs a core release before this repository can use it.

## Open for the builder check

Whether `freemapper-course`'s `Course` model can hold a variation graph without breaking its users (print,
courseplan), or whether variations belong in a separate type next to it.

## Calls made after the builder check

- **Where the person gets the codes:** the user chose "only selected" (and the IOF XML table when there is one), so
  there is no "all". The codes come from three places that need no typing from memory: the note of an unchosen
  course lists them (up to 50), `list_courses` and `check` show a course's variation count and the first codes, and
  the IOF XML team table names the assigned ones. If this proves too clumsy in practice, `--variant all` with the
  cap is a small addition later.
- **Per-course settings:** layout, mask, description placement and number corrections stay keyed by the base course
  name and apply to every variation of it. A variation has no rows of its own. A mask or correction that names a
  control the variation does not visit has no effect on it and says so with an info note.
- **Selectors:** `--course "Course 1"` selects the base course; `--course "Course 1 ABC"` selects that variation
  as shorthand (a plain course with exactly that name wins). `--variant` on the command line (and `variants` over
  MCP) replaces the project's choice for that export; without it the project's choice (and the team table) applies.
- **Stale or unknown codes:** a code in the project's `variations` that the course does not have is an error (the
  export stops, the message lists valid codes). A code from the IOF XML team table that the course does not have is
  the warning `variation_assignments_unmatched`: the export goes on, `check` exits 1, because a team may be running
  a variation that is not printed. A family in the team table that the `.ppen` does not have is an info note.
- **Core model:** a separate type next to `Course` expands a chosen code into an ordinary course (name
  `<course> <code>`, family the course, stops and legs along that path); print's sheet code stays unchanged and
  plain courses print byte-identical PDFs. The change to core is additive where possible; if a public type must
  change, the owners of courseplan are told over SendMessage before the core tag.
- **Oracle:** Purple Pen's published sample files and their expected strings are used as fixtures with the licence
  text and a README (source, commit, licence). A structure the oracle does not cover (fork inside a fork if
  unverified) is refused with a note until a real sample shows its letters; a wrong letter is worse than none.
- **Bad structure:** a course the reader cannot walk is left out with a note and the other courses print, as variation
  courses are today.
