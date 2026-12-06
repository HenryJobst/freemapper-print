# 0086. Course variations

Date: 2026-12-05
Status: Accepted, supplements [0085](0085-json-output.md)

## Context
A Purple Pen course with forks or loops (Purple Pen variations) used to be left out with a note. Relays and mass
starts need a map for every runner, so each chosen variation must print as a sheet of its own, with the control
description of exactly its path (issue #22). Purple Pen's IOF XML export writes each variation as a course, but
print reads no control descriptions from IOF XML. The design is
`docs/superpowers/specs/2026-12-05-course-variations-design.md`.

Purple Pen does not store the letters, the list of variations or the relay assignments in the `.ppen`. It computes
the letters from the file and writes the relay assignments only into its IOF XML 3.0 export
(`TeamCourseAssignment`).

## Decision

### Core
- The reader, the letters, the count, the expansion and the team table reader live in freemapper-core, crate
  `freemapper-course`, from tag v0.36.0 on. Core
  [ADR 0049](https://github.com/HenryJobst/freemapper-core/blob/main/docs/adr/0049-course-variations.md) records
  them: Purple Pen's letter rule, its sample files and tests as the oracle, the shapes core accepts and refuses,
  and the caps (`MAX_BRANCH_LETTERS` 52, `MAX_SPLIT_DEPTH` 16, `MAX_VARIATIONS_LISTED` 5,000, counting with
  saturating arithmetic). print bumps all ten core dependencies to that tag.
- `VariationCourse::expand(code)` gives an ordinary course named `<course> <code>` with the course as its family.
  Its length is `None`, so print measures `{length_km}` along the variation's own legs, as for any course without a
  length in the file. Control numbers and description rows follow the variation's path.

### Choosing what prints
- Only chosen variations print. There is no "all". A variation is chosen in three places:
  - in the project file, `variations = ["ABC", "BAB"]` on the course's `[[assignments]]` row;
  - in the team table that `[sources] assignments` names: an IOF XML 3.0 file with Purple Pen's
    `TeamCourseAssignment` rows. Every distinct `<course> <code>` of a family counts as chosen;
  - on the command line, `export --course "<course>" --variant CODE` (repeatable) and the shorthand
    `--course "<course> <code>"`; over MCP, `export_project` with `variants`, and `courses` with the shorthand.
- The project's codes and the team table's unite, in that order, duplicates dropped (first wins). `--variant` and
  `variants` replace both for that run. The shorthand adds its code to the choice and selects only that variation.
- `--variant` needs exactly one `--course` (clap's `requires` for none, the selection for two or more). On a plain
  course it is an error, and so is a code the course lacks. Both exit 2, and the message lists up to ten valid
  codes. A plain course whose name equals `<course> <code>` wins over the shorthand.
- `--course "<course>"` selects the course's chosen variations in chosen order. A course with none chosen is the
  error "none is chosen" (exit 2) with the count and the first codes.
- Codes compare case-sensitively, as Purple Pen's do. Two codes that differ only in case get distinct files on a
  case-insensitive file system: the second gets " (2)" (`X Ab.pdf`, `X AB (2).pdf`).
- Caps: at most 500 chosen variations of one course in one run (`MAX_CHOSEN_VARIATIONS`); the note about an
  unchosen course lists every code up to 50 (`LISTED_CODES`), and messages, `check` and `list_courses` show the first
  ten (`FIRST_CODES`). A code longer than 64 characters (`MAX_CODE_CHARS`) is unknown without a walk.

### Settings and names
- Per-course rows of the project file (layout, mask, description placement, course-scoped number corrections) stay
  keyed by the base course and apply to every variation of it. A variation has no rows of its own.
  `LoadedCourses::settings_name` maps a printed variation to its course; every read site goes through it.
- A write command given a variation's name writes the base course's row: `numbers accept`, `descriptions set`,
  `descriptions accept`, `masks window --assign`, `masks corridor --course`, `assign_mask`, and the editor, which
  writes through these ops.
- A number correction of the base course for a control a printed variation does not visit has no effect on that
  sheet and says so in the info note `variation_control_not_visited`.
- A printed variation is titled and named `<course> <code>`: `{course}` on the sheet, the file `<course> <code>.pdf`,
  and with `--single-file` the pages of a course follow its chosen order. A variation is an event course at the
  position of its course in the file.
- `init` and `init --update` write an `[[assignments]]` row for each readable variation course at its own print
  scale, like a plain course and without `variations`.

### Notes
Stable kinds and severities, in `check`, `check --json`, `export --json` and MCP:

| Kind | Severity | When |
|---|---|---|
| `course_variations` | warning | no variation of the course is chosen; the note has the count and, up to 50, the codes |
| `course_variations_unreadable` | warning | the reader cannot walk the course's forks or loops; the reason follows in the text |
| `variation_unknown` | error | the project file chooses a code the course lacks |
| `variation_too_many` | error | more than 500 variations of one course are chosen; none of them prints |
| `variation_assignments_unmatched` | warning | the team table assigns a code the course lacks; the others print |
| `variation_family_unknown` | info | the team table names a family that is no variation course of the course file |
| `variation_name_taken` | error | a variation has the name of a plain course or of the same variation of an earlier course of the same name |
| `variation_control_not_visited` | info | see above |
| `variation_team_rows_unmatched` | warning | rows of the team table give no variation (fix wave) |
| `variation_too_many_in_all` | error | more than 2000 variations are chosen over all courses (fix wave) |
| `stale_variation_row` | warning | a row of the project file names a variation; it has no effect (fix wave) |
| `stale_variations` | warning | `variations` on a course without forks or loops (fix wave) |

The first five come from the spec; `course_variations_unreadable`, `variation_name_taken` and
`variation_control_not_visited` were added while building, the rest in the fix wave. An error note stops `export` with exit code 1 before
anything is written. `check` exits 1 on a warning or an error. `check --json` and `check_project` gain the field
`variations` (per variation course `course`, `count`, `first_codes` and `chosen`); `project_info` and `list_courses`
gain `variation_courses`. `version` stays 1, because the fields and kinds are additions.

## Rulings made while building
- `VariationNote::Unreadable.reason` is core's `VariationError` itself (Clone, PartialEq, Eq), not
  `error.to_string()`. The CLI maps its variants to ftl texts; because `VariationError` and `Shape` are
  `#[non_exhaustive]`, that mapping needs a fallback arm (core's English Display).
- A code is looked up in a course only when it has at most `MAX_CODE_CHARS` = 64 characters; a longer one is unknown
  without a walk. Every code a note or `SelectionError` echoes (`Unknown.code`, `AssignmentsUnmatched.codes`,
  `UnknownVariant.code`) goes through `shown_code`: cut to 64 characters plus `…`.
- The `MAX_CHOSEN_VARIATIONS` test counts the deduplicated union before the codes are checked, so `TooMany.chosen` is
  the size of the union and a run never walks more than 500 codes for one course. `TooMany` comes alone (no
  `Unknown`, no `Unchosen` for that course).
- Codes from `request.replace` and `request.add` that a course lacks are `Unknown` (error) like project codes; only
  team-table codes give `AssignmentsUnmatched`. `resolve_selection` normally rejects them first.
- With `request.replace` for a course, the team table is not consulted for it, so no `AssignmentsUnmatched` for that
  course.
- `Unchosen` is given whenever no code of a course is left after the check, also when `Unknown` or
  `AssignmentsUnmatched` notes came first (the course is left out either way).
- The team table is walked in one pass over `TeamAssignments::legs` (not `codes_by_family`), so codes keep exact row
  order when rows with and without `CourseFamily` mix. A row with a family splits like `codes_by_family`
  (`<family> ` prefix, trimmed, not empty); a row without one matches `<course> <code>` of the variation courses,
  longest name first. A row that yields no code adds nothing and names no family, so a plain course listed in the
  team table without a code is not `FamilyUnknown`.
- `CourseVariations.chosen` lists the codes that print, so a code dropped for `NameTaken` is not in it;
  `settings_name` reads `chosen`, so the plain course `Gabel A` keeps its own rows next to a printed `Gabel B`.
- Refused variation courses get no `init` row (their position among same-index readable courses is not known, and
  they print nothing), but `init --update` and `stale_entries` treat their names as known. `variations`
  (`CourseVariations`) holds readable courses only.
- A layout-scoped number correction is not stale when any variation of any variation course visits its control (it
  was stale before only because the variation courses were left out).
- `resolve_selection` deduplicates `variants` (first wins) and the shorthand codes per course; `names` from
  `--variant` are the deduplicated variation names.
- `NameTaken` fires when a course of that name is already in the event: a plain course, or the same variation of an
  earlier variation course with the same name (Purple Pen allows two courses of one name). Two variation courses
  with different names can never make the same variation name, because a code has letters only and no space. The
  first one prints, the later variation does not, with `NameTaken` (an error, so the export stops and the person
  renames a course).
- `split_variation_name` does not fall back to a shorter course name when the code is wrong for the longest. When
  both `C` and `C X` match a name `C X <code>`, the code for `C` would be `X <code>`, which holds a space; codes have
  letters only, so the fallback could never find a variation and would only turn a clear "unknown code of `C X`"
  into an "unknown code `X …` of `C`".
- `--variant` with a refused variation course is its own error (`VariantOnRefusedCourse`, text
  `error-variant-refused-course`). A name the file does not have at all comes back from `resolve_selection` as given,
  and the selection reports it as an unknown course.
- `FamilyUnknown` is not given for a family that names a refused course; its `Unreadable` note says enough.
- The expansion is paid from the same point budget as the reader (`MAX_TOTAL_POINTS`); past it the load stops with
  the reader's limit message.
- On a variation sheet, `SheetNote::DefaultLayout` names the variation course (`Gabel`), not the variation, because
  the note is about the assignment row the person would add. It comes only on the sheet of the first chosen
  variation, so `check` shows it once per course; an export of a later variation alone does not repeat it.
- `UnknownCourse.known` lists the event courses in order (printed variations included), then each variation course
  name that is not among them. `CourseVariations` has no file index, so a variation course cannot be put at its file
  position.
- `select_courses` takes an event course of that name first. Only then does it take a variation course name, which
  adds that course's printed variations in chosen order. Duplicates are dropped by pointer, as before
  (`["Gabel A", "Gabel"]` gives `Gabel A, Gabel B`).
- `mask_for` resolves the settings name itself, since it already gets `LoadedCourses`, so every caller passes the
  event course name unchanged. `layout_for` and `description_placement` take a `Project` only, so their callers pass
  `settings_name`.
- `numbers::resolve` gains a `settings: &str` parameter. `changed_bases` takes `settings: &[&str]`, one per event
  course in order (`debug_assert` on the length).
- The number search budget per sheet (`numbers::sheet_budget`) divides by the printed courses, variations included.
  It therefore depends on the course file and the variations chosen for it; a `--variant` run changes the share only
  above 100 printed courses. The total across sheets stays bounded, which is what the cap is for.
- `plain_courses_render_the_same_through_the_variation_loader` compares the whole `LoadedCourses` of every example
  with a `.ppen` against `read_ppen` + `fit`, and the PDF bytes of the first course of each example only, because
  rendering all sheets twice took 37 s CPU in the debug build. A release build compared all 16 example PDFs once with
  `cmp`: identical.
- German program texts for variations avoid direct address and use impersonal or infinitive forms ("Gewählt wird
  mit …", "Eine der beiden in Purple Pen umbenennen"), which the catalog also has.
- Error notes (`variation_unknown`, `variation_too_many`, `variation_name_taken`) start with "Error:"/"Fehler:",
  warnings with "Note:"/"Hinweis:", info with "Info:"/"Zur Information:". A unit test holds this.
- `export` stops on any variation error note of the project, whatever `--course` selects: the project file itself is
  wrong. Order: selection errors of the command line (exit 2) first, then the variation errors (exit 1).
  `AssignmentsUnmatched` (warning) does not stop it.
- `OpError::VariationChoice` is one line: the notes' texts, then "Nothing was exported." /
  "Es wurde nichts exportiert.". Error output goes through `printable`, which shows a line break as `\n`, and
  `op_error` strips the `Error: `/`Fehler: ` prefix from each note so that the line carries one prefix.
- The count in texts is passed as a string (`u64` would go through f64 in Fluent); a course with forks or loops has
  at least 2 variations, so no plural forms are needed. `u64::MAX` reads "more than 18 quintillion" (German: 18
  "Trillionen", the long scale) through a select on `$saturated`.
- Write commands accept the base course name where no sheet is needed (`descriptions set`, `masks corridor
  --course`, `assign_mask`), through `settings_course`. Commands that need a sheet (`numbers accept`,
  `descriptions accept`, `masks window`) take an event course (a printed variation) and write the base row.
- `masks window --course "<variation>" --assign` assigns windows built around that variation's controls to the base
  course, so every variation prints with them.
- `check --json` gets `variations` through `report::check_out`, so MCP `check_project` has it too.
- The fallback arms of `variation_error_text` and `shape_text` have no test: this crate cannot build a value of a
  `#[non_exhaustive]` core enum that reaches them. They show core's English `Display`. The review of a core bump
  greps core's enums for new variants.
- The refusal reasons share the one kind `course_variations_unreadable`; the reason is only in the text. A stable
  `reason` field can follow if agents need it.
- The MCP texts that name command-line flags have `agent-` twins (the existing mechanism, `Texts::for_agent`),
  extended by six keys that name `export_project`, `variants` and `courses`.
- `variation_courses` is capped like `courses` (`MAX_ENTRIES`, 200) with `more_variation_courses`; `check_project`'s
  `variations` is capped at the sheet limit with `more_variations`.
- The project-file hint `variations = ["…"]` stays in the agent twins; agents edit the project file.

## Rulings of the final fix wave
- Ruling: a row of the project file that names a variation `<course> <code>` (`[[assignments]]`, a course-scoped
  `[[numbers]]` row, `[[description_placements]]`) is neither honoured nor forwarded to the course. It gets the
  warning `stale_variation_row` (`Stale::VariationRow` with the table, the row's name and the course), which names
  the course to write it for, and no other stale note for that row. Honouring it would give one setting two sources
  (the course's row and the variation's) with no rule which wins, against "a variation has no rows of its own". A
  name counts as a variation when the longest variation course it starts with has the code; a plain course of that
  name keeps its rows. A printed and an unprinted variation are treated alike.
- Ruling: `variations` on the row of a course without forks or loops (a plain `.ppen` course or any IOF XML course)
  is the warning `stale_variations`. A course the reader refused or one the file lacks gets neither note; its
  `course_variations_unreadable` or `stale_assignment` says enough.
- Ruling: the sheet commands load the course file with `ops::read_courses_for`, which is
  `read_courses_with(&[name], &[])`: the shorthand chooses a variation the project file does not choose for that one
  command, as `export --course "Gabel A"` does. `numbers accept`, `masks window` and `descriptions accept`
  (MCP `numbers_accept`, `masks_window`, `set_description_placement` with `accept`) draw a sheet and refuse the name
  of a course with forks or loops with `OpError::NeedsVariation` (exit 2, text `error-needs-variation`), which names
  its first code as an example and its first codes; their unknown-course error lists the event courses only.
  `descriptions --course <course>` (MCP `list_descriptions`) lists the printed variations of the course in chosen
  order and refuses the name the same way when none is chosen. `descriptions set`, `masks corridor --course` and
  `assign_mask` load the same way, so an unchosen variation maps to its course. A command run with an extra
  variation draws its sheets with the number-search share of one more printed course (R38).
- Ruling: MCP writes `variations` with a new tool `set_variations` (`course`, `codes`, `layout`), not an option of
  `assign_mask`: `assign_mask` without `mask` takes the mask away, so choosing codes there would drop a mask unless
  the agent repeats it. The codes go through `resolve_selection` like `--variant` (no empty code, at most 500, each
  code in the course, each once, in the order given); an empty list takes the choice back. The course must be a
  course with forks or loops under its own name; a plain course and a refused one are refused with their own texts
  (`error-variations-plain-course`, `error-variant-refused-course`), a variation name is an unknown course. The row
  keeps its mask; the layout follows `assign_mask`'s rule. The tool reads the course file, not the map. The CLI has
  no command for assignment rows, so there is none for this either; AGENTS.md lists the tool under "What the command
  line does not cover".
- Ruling: the team table is walked in one pass with a hash map from family to its codes and a set of the variation
  course names; a row without a family tries each space of its course name from the right (`split_known_name`), so
  the walk is linear in the rows. `VariationNote::FamilyUnknown` becomes one note per run, `{ families, more }`, with
  the first `LISTED_TEAM_NAMES` = 10 families in file order and the count of the rest. A unit test walks 20,000
  families in well under two seconds of a debug build.
- Ruling: at most `MAX_PRINTED_VARIATIONS` = 2000 variations print in one run over all courses: four times the cap of
  one course, above what a large relay uses, and with the reader's 1000 courses it bounds an event at 3000 printed
  courses. More is `variation_too_many_in_all` (error, no course): no variation prints, `export` stops, and the
  courses that had a choice get no `course_variations` note. With the cap, `expand_chosen` keeps `Vec::insert` and
  `settings_name_in` keeps its scan over the variation courses; the name checks of the expansion, `not_visited`,
  `stale_entries` and the deduplication of `select_courses` use sets and maps.
- Ruling: a team-table row that gives no code counts in the warning `variation_team_rows_unmatched` (the number of
  rows, the first ten distinct course names) unless its course name is a plain course of the file or a refused
  course: a team may run that leg without a map. A row for a plain course is an ordinary relay leg.
- Ruling: German user text calls the fork "Gabelung", the glossary's term, in program texts, manual, README,
  changelog and glossary; the plural "Gabelungen" replaces "Gabeln". The course name "Gabel" in examples stays.
- Ruling: the file stem of a printed variation whose name passes `MAX_STEM_BYTES` cuts the course name and keeps
  ` <code>` (`variation_file_stem`); a code of half the limit or more is cut with the rest, as before. A name within
  the limit gives the same stem as before.
- Ruling: an empty or blank code in `variations` stops the project from loading (`assignments[i].variations[j]` must
  not be empty), and an empty or blank `--variant` or `variants` code is `SelectionError::EmptyCode` (`error-variant-empty`).
- Ruling: `CourseVariations` gains `count_saturated` (true when `count` is `u64::MAX`), so a JSON reader that
  cannot hold 18446744073709551615 exactly still knows. `check --json`, `check_project`, `list_courses` and
  `project_info` carry it; `version` stays 1. The two names of the object (`variations`, `variation_courses`) stay;
  manual chapter 5 says they have the same fields.
- Ruling: `note-variation-unknown` ends "Nothing is exported until the code is fixed." in both languages, so it
  needs no agent twin.
- Ruling: `ops::export` refuses `variants` without `courses` with `VariantNeedsOneCourse`, which MCP words as
  "variants needs exactly one entry in courses"; before, `export_project` with `layouts` and `variants` dropped the
  variants silently. The CLI never gets there, because clap requires `--course`.
- Ruling: the MCP tool descriptions of `project_info` and `list_courses` say that a printed variation is a course
  named like "Gabel A"; `export_project` says that a course without a choice is left out with a warning and fails
  the call only when `courses` names it, and that `variants` replaces the project file's and the team table's codes.

## Not in scope
- Purple Pen's seeded random relay assignment. Teams and legs come from the IOF XML team table or not at all.
- Printing all variations without a choice. If choosing proves clumsy, `--variant all` with the cap is a small
  addition later.
- Writing variations back to a `.ppen`; `patch` keeps refusing courses with variations.
- Variations in IOF XML courses beyond one course each; alternative controls at one stop stay left out.
- The spec's flag for the controls where a variation differs; it has no consumer (core ADR 0049).

## Consequences
- A relay or a mass start with forks prints from the `.ppen`, with control descriptions, one PDF per chosen
  variation.
- Plain courses print byte-identical PDFs.
- A course in a shape no Purple Pen sample shows stays unreadable until someone supplies a sample; the other courses
  print.
- The kinds of notes listed in ADR 0085 gain `course_variations_unreadable`, the eight `variation_*` kinds and
  `stale_variation_row` and `stale_variations`; `course_variations` now means "no variation chosen".
- Ruling: `split_known_name` tries only the spaces within the last `MAX_CODE_CHARS + 1` characters of a team-table
  course name, since a longer code is never looked up; one name costs a bounded number of prefix hashes. The names
  of rows are not capped in number: each distinct row name costs one scan of the variation courses, and the project
  file is the user's own.
