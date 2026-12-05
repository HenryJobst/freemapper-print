# 0084. init --update: new scales and courses into an existing project

Date: 2026-12-05
Status: Accepted

## Context
The course file changes after `init`: a new course is added, also one at a new print scale. The person, or
freemapper-courseplan printing from its editor, had to extend the project file by hand (issue #20). A course that
is assigned already and whose scale changes later is not part of this: see the rulings. The design is
`docs/superpowers/specs/2026-12-05-init-update-design.md`.

## Decision
- `init <folder> --update [--courses FILE] [--dry-run]` adds what the course file has and the project lacks, and
  changes nothing else. For each print scale without a course layout it adds a layout built as `init` builds it (fitted
  starter, `crop`, description box unless IOF XML, id `<paper>-<scale>`). For each course without an assignment it
  adds an assignment to the layout with its print scale.
- Layouts, hand edits, comments, existing assignments, masks and `[sources] map` stay byte for byte. The file is
  written through the edit functions `set_layout` and `set_assignment`, as `frames` does.
- The report lists the layouts and assignments added, the courses already present and, as information only, stale
  entries: an assignment for a course the file no longer has, and an assigned course whose scale in the file differs
  from its layout's. `update` removes and changes nothing of that.
- Nothing new is exit 0 with a sentence that says so. `--dry-run` computes everything and writes nothing.
- The MCP tool `update_project` (`project`, optional `courses`, `dry_run`, `lang`) gives the same result and the same
  messages as the command (ADR 0081's rule). The result type is `Serialize`, so `--json` (#21) needs no new type.

## Rulings made while building
- The course file comes from `[sources] courses`. A given `--courses` that names the same file is accepted. A project
  without a course file takes the given one into `[sources]`. A different file is refused (exit 2) with a sentence
  that says to edit `[sources] courses` by hand: the person decides that a file is replaced. Cost: moving a course
  file is a manual edit.
- `--map`, `--title` and `--kind` are refused with `--update` (exit 2).
- `--dry-run` without `--update` is exit 2. clap's `requires` accepted it (the flag's false default counts as
  present), so `init` checks it at run time.
- Write order: `[sources] courses` first (only when the project had none), then the layouts, then the assignments.
  Each call is atomic, and the loader does not read the course file, so every intermediate file loads. A failure
  after the first step leaves a valid project, and a rerun adds the rest. An inline `sources = {..}` fails with
  "not editable" before anything is written.
- A new library function `project::set_sources_courses` (next to `set_layout`) writes that key. A first version
  inserted text in the CLI; it was moved into the library, where comments, CRLF, a missing final newline and links
  are handled in one place (ADR 0041). A project file that is a link is replaced by a regular file, as for the other
  edit functions.
- Only a course layout counts as the layout of a print scale: a layout with `map_frame.crop = true`, as
  `init --courses` writes them. The layout of a plain `init` at the map scale and the layouts of paper frames have no
  crop and no description box, so they do not count, and `update` adds a proper course layout. A course layout fits
  a course when its print scale (or, without one, the map scale) equals the course's; the first in file order wins
  (a test pins it). This replaces the first version, which let frame layouts count.
- A course that is assigned stays as it is, also when its scale in the course file changed. `update` adds only and
  never changes an assignment. The report notes it (`update-stale-scale`) and names the way out: delete the course's
  assignment in the project file and run `--update` again. Manual, `AGENTS.md`, help and this ADR say "a new
  course, also at a new scale", not "a changed scale".
- Before the first write every edit is tried in memory (`project::check_additions`, which runs the planning half of
  `set_sources_courses`, `set_layout` and `set_assignment` one after the other on the text). A project with an
  inline `layouts`, `assignments` or `sources` fails before anything is written, with `--dry-run` too. The write
  functions were split into a planning part and a writing part for this; their behaviour is unchanged.
- A failure after the first write (a full disk, a change by someone else) is wrapped in an error that says what was
  written (`[sources] courses`, number of layouts and assignments). The file loads, and a rerun adds the rest once
  the cause is gone. The manual promises no more than that.
- `update` never overwrites a table. The edit functions replace a table of the same id, so `update` reads the file
  again before each write; a layout of that id or an assignment of that course that differs from the new one is the
  error "the project file changed while it was being updated". Cost: one extra read per table.
- The result says when `[sources] courses` was entered (`sources_added`, the path as the project names it, or
  null), and the report has a line for it. "Nothing is new" is only printed when that is empty as well.
- If the project's course file is gone and `--courses` names another, the error says the project's file is missing
  and to restore it or edit `[sources] courses`, not "file not found" for the old path.
- `assignments_added` is a list of `{course, layout}` objects, not pairs, before `--json` (#21) fixes the format.
  `update_project` cuts `layouts_added`, `assignments_added`, `stale` and `messages` at 200 entries with
  `more_layouts_added`, `more_assignments_added`, `more_stale` and `more_messages`, and the course names over all
  layouts with `more_courses`, as the other tools do.
- German texts use "Sie" throughout (two messages had "du" forms).
- A new layout id is `<paper>-<scale>`, then `-2`, `-3` while the id exists.
- The project folder is canonicalised first, as `init` does, so the course path is written relative to the real
  folder even when the argument goes through a link or `..`.
- Stale entries are reported and left alone. Cleaning up is a decision for the person.
- Output streams: the `--update` report goes to stdout, with the progress lines (course file read, fitting) on
  stderr. Plain `init` and `frames` print their results on stderr. The two are inconsistent. The report of `--update`
  is the result a script or agent reads, and `AGENTS.md` says results go to stdout; moving `init` and `frames` is a
  separate change that would break callers who read stderr today. Cost: until then the rule differs per command.
- `update_project` builds its `messages` with the CLI's own line function, with the tool wording of the `agent-`
  twins for texts that name flags (for example the missing course file). The progress lines (all but "Fitting") come
  before the report lines. The CLI's "Fitting" line is not in `messages`.
- The one-to-one test of CLI and tool starts from a fixture project, `tests/fixtures/projects/update-luebeck`, with
  one layout and one assignment removed, instead of running `init` three times through the binary. That took the two
  update tests from about 70 s to about 14 s. The Lübeck map fitting remains the cost. The command-line tests
  (`init_update_*` in `project_cli.rs`) use the same fixture and went from about 88 s to about 23 s.
- No fit failure test: `fit_starter` returns a flag and never an error, so the failing paths are a missing, an
  unparsable and a non-fitting course file, each checked byte for byte.

## Consequences
- A person or an agent keeps a project in step with a changing course file without touching the project file.
- The MCP server has seventeen tools.
- A course whose scale changed keeps its old layout and shows up as a stale entry; the person deletes its assignment
  and runs `--update` again.

## Open points
- `--json` for the report (#21) and a variants list (#22) build on this result type.
- Whether `init` and `frames` should print their results on stdout like `--update`.
