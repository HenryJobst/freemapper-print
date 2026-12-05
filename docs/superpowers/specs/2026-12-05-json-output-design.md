# `--json` for `check` and `export`, design

Date: 2026-12-05
Status: Accepted
Issue: #21

## Intent

A program that calls freemapper-print (freemapper-courseplan from its editor) cannot read `check` and `export`
reliably, because their text is translated and may change. The MCP tools already return structured results. The
command line gets the same results as JSON, with a version field the caller can rely on.

## Goals

1. `check <project> --json` and `export <project> ... --json` print one JSON document on stdout and nothing else
   on stdout. Progress and human lines stay off stdout (stderr stays as it is; with `--json` the human report
   lines are not printed).
2. The document is the result of the MCP tools `check_project` and `export_project` (the same types, built by the
   same functions), with these differences: a top-level `version` (integer, starts at 1) and no caps (the MCP
   server cuts lists at 200 entries; the command line gives everything, so no `more_*` fields appear).
3. Per course: PDF path and size, notes with `kind` (the stable code) and `severity`, skipped courses (forks,
   loops) as the notes of the course file, as MCP gives them.
4. The exit code stays as it is. Errors still go to stderr as text and the exit code is non-zero; stdout then is
   empty (no half document).
5. Texts inside the document (`message` fields) follow `--lang`; the codes, severities and field names do not.
   The caller reads the fields, not the wording.

## Non-goals

`--json` for other commands (the issue asks for two; `init --update`'s result already derives `Serialize` and
follows later if wanted). A published JSON Schema file.

## Anti-goals

A document that changes shape silently: `version` rises on every incompatible change (a removed or renamed field,
a changed meaning). Added fields do not raise it. Text lines mixed into stdout.

## Decisions

- Shape: the MCP result types `CheckOut` and `ExportOut` move out of `mcp.rs` into a shared module
  (`crate::report`) used by both; the CLI wraps them as `{ "version": 1, ... }` via a `Versioned<T>` with
  `#[serde(flatten)]`.
- Caps: the builders take the limits as parameters; MCP passes 200, the CLI `usize::MAX`.
- `export --json` does not print per-page progress lines; the document is printed once at the end. A failure in
  the middle prints no document (exit non-zero, error on stderr); the caller learns the written files from the
  folder. The reminder to print at actual size stays a field (`reminder`), as in MCP.
- Documented in the manual (both languages), `AGENTS.md` and the ADR; the field list is in the ADR and the
  manual.

## Approaches

1. **Reuse the MCP result types (chosen).** One schema for MCP and command line; courseplan can use either.
2. A new CLI-only schema. Rejected: two shapes to keep true.

## Behaviour to test

`check --json` on a project with notes: valid JSON, `version` 1, notes with codes, exit code 1 as without
`--json`; clean project: exit 0; failed sheet: `outcome: "failed"`; `export --json`: files with path and bytes,
notes, `reminder`, nothing else on stdout; export error: stdout empty, exit non-zero; `--json` with `--lang de`
and `--lang en`: same field values except message text; no `more_*` fields even with more than 200 notes (unit
test of the builder with a large input); MCP output unchanged (existing MCP tests stay green).

## What is left to the builder

Module name and layout, how the `Versioned` wrapper is written, the exact flag help text.

## Calls made without asking

The version starts at 1; the document is the MCP shape; no caps on the command line.
