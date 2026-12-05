# 0084. init --update: new scales and courses into an existing project

Date: 2026-12-05
Status: Accepted

## Context
The course file changes after `init`: a course is added, or a course gets a new print scale. The person, or
freemapper-courseplan printing from its editor, had to extend the project file by hand (issue #20). The design is
`docs/superpowers/specs/2026-12-05-init-update-design.md`.

## Decision
- `init <folder> --update [--courses FILE] [--dry-run]` adds what the course file has and the project lacks, and
  changes nothing else. For each print scale without a layout it adds a layout built as `init` builds it (fitted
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
- Frame layouts count as existing layouts of their scale. A layout fits a course when its print scale (or, without
  one, the map scale) equals the course's; the first in file order wins.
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
  update tests from about 70 s to about 14 s. The Lübeck map fitting remains the cost.
- No fit failure test: `fit_starter` returns a flag and never an error, so the failing paths are a missing, an
  unparseable and a non-fitting course file, each checked byte for byte.

## Consequences
- A person or an agent keeps a project in step with a changing course file without touching the project file.
- The MCP server has seventeen tools.
- A course whose scale changed keeps its old layout and shows up as a stale entry; the person reassigns it.

## Open points
- `--json` for the report (#21) and a variants list (#22) build on this result type.
- Whether `init` and `frames` should print their results on stdout like `--update`.
