# `init --update`: take new scales and courses into an existing project, design

Date: 2026-12-05
Status: Accepted
Issue: #20

## Intent

The course file changes after `init` (a new course, a new print scale) and the person, or freemapper-courseplan
printing from its editor, must not extend the project file by hand. `init --update` adds what is new and touches
nothing else.

## Goals

1. For each print scale of the course file that no layout of the project has, a layout built as `init` builds it
   (fitted starter, `crop`, description box unless IOF XML, id `<paper>-<scale>`).
2. For each course without an assignment, an assignment to the layout with its print scale (an existing one first,
   else the new one).
3. Everything else stays: layouts, hand edits, comments, existing assignments, masks, `[sources] map`.
4. The result lists the layouts and assignments added, the courses already present, and, as information only,
   stale entries (an assignment for a course the file no longer has; an assigned course whose scale in the file
   differs from its layout's). It cleans nothing up.

## Non-goals

- Removing or changing anything. Changing a course's layout when its scale changed.
- Updating the map path, title, kind or event data.

## Anti-goals

A write that changes bytes the person wrote (comments, key order, spacing). A partial write when a later step
fails.

## Decisions

- **Shape:** `init <folder> --update [--courses FILE] [--dry-run]`. With `--update`, `--map`, `--title` and
  `--kind` are refused (exit 2); `<folder>` is the project folder or file, as for `frames`. `--courses` is read
  from the project's `[sources] courses`; a given `--courses` that names the same file is accepted, a project
  without a course file takes the given one into `[sources]`, a different file is refused (exit 2) with a sentence
  that says to edit `[sources] courses` by hand: the person decides that a file is replaced.
- **Operation:** a new function `ops::init::update` next to `init`, built on the same `plan_courses` and
  `fit_starter`, writing through `project::set_layout` and `project::set_assignment` (comment-preserving, like
  `frames`). All layouts are fitted first; the file is written only after that, layout by layout through the edit
  functions, which are atomic per call.
- **Nothing to do:** exit 0 with the sentence that nothing is new. `--dry-run` computes everything and writes
  nothing, as `frames --dry-run`.
- **MCP:** a tool `update_project` (`project`, optional `courses`, `dry_run`) with the same result and the same
  messages, one-to-one with the command (ADR 0081's rule).
- **Output:** the result type is `Serialize`, so #21 (`--json`) gets it without work.

## Approaches

1. **Separate operation `update` reusing init's planning (chosen).** Small, mirrors `frames`.
2. Merge-mode inside `init` (build a whole new project and diff). Rejected: re-implements the edit functions'
   comment preservation badly and risks touching hand edits.

## Behaviour to test

New scale gives a layout and its courses' assignments; new course on an existing scale gets the existing layout;
nothing new is exit 0 and the file is byte-identical; hand-edited layout and comments survive byte for byte;
IOF XML (all courses at the map scale) works; a different `--courses` is refused; `--map` with `--update` is
refused; a missing project, a course file that does not fit and a failing fit write nothing; `--dry-run` writes
nothing and reports the same; MCP and CLI give the same answers; stale entries reported, not removed.

## What is left to the builder

Names of result fields and messages (German and English), the layout id when `<paper>-<scale>` already exists
(append `-2`), and where the report shows stale entries.

## Calls made without asking

All of the above; the only judgement the user may want to revisit is that a changed file path is refused instead
of followed.
