# 0085. --json for check and export

Date: 2026-12-05
Status: Accepted

## Context
A program that calls freemapper-print, freemapper-courseplan from its editor for one, cannot read the text of `check`
and `export` reliably: it is translated and may change from one version to the next. The MCP tools `check_project` and
`export_project` already return structured results. The command line gets the same results as JSON, with a version
field the caller can rely on (issue #21). The design is `docs/superpowers/specs/2026-12-05-json-output-design.md`.

## Decision
- `check <project> --json` and `export <project> --json` print one JSON document and a newline on stdout, and nothing
  else there: no progress lines, no summary, no reminder line.
- The document is the result of the MCP tool of the same job, built by the same functions (module `report` of the CLI
  crate), with two differences: a top-level `version`, and no caps. The MCP server cuts lists at 200 entries; the
  command line gives everything, so the `more*` fields never appear.
- `version` is an integer and starts at 1. It rises on an incompatible change: a removed or renamed field, a changed
  meaning of a field or of a value. A field that is added does not raise it, so a reader ignores fields it does not
  know.
- Codes, severities and field names are stable. The texts (`message`, `reminder`) follow `--lang` and may change;
  a caller reads the fields.
- The exit code stays as without `--json`: `check` exits 1 when `needs_attention` is true, `export` exits 0 once the
  PDFs are written. An error (a project that does not load, a PDF that cannot be written) prints text on stderr, leaves
  stdout empty and exits non-zero. A document is only printed after the operation succeeded.
- `export --json` prints no per-page progress; the document comes once at the end. After a failure in the middle the
  caller finds the written files in the folder.
- Stdout holds only the document in every update mode. In mode `install` the lines about the installation go to
  stderr when the command ran with `--json`.

### The document of `check --json`
`version`, `map_scale`, `needs_attention`, `course_file` (a list of notes about the course file as a whole, `null`
without a course file), `courses` and `layouts` (lists of sheets; courses first, then layouts without a course).
A sheet has `outcome` (`drawn`, or `failed` when it could not be drawn), `course` (or `null`), `layout`, `paper`
and `print` (left out when `failed`), `needs_attention`, `description` (only for a course with a
`[[description_placements]]` row) and `notes`. `print` has `page_mm` (width and height), `print_scale`,
`geometry_factor` and `symbol_factor`. `description` has `rect_mm` (`x`, `y`, `width`, `height`), `cell_mm`, `auto`
and `fallback`. A note has `kind` (stable snake_case name), `severity` (`info`, `warning` or `error`), `course` (or
`null`) and `message`.

### The document of `export --json`
`version`, `out_dir`, `files`, `notes`, and when they apply `reminder` (print at actual size; left out when nothing
was written) and `message` (why nothing was written, when the course file has no course to export). A file has
`path`, `bytes` (`null` when it could not be read back) and, for a PDF per layout or course, `course` (left out for a
layout without a course), `layout`, `paper` and `print`; for the single file (`--single-file`) it has `pages` instead
and no `course`, `layout`, `paper` or `print`, because its pages may use several layouts. `notes` lists first those of
the course file, then those of each sheet in the order drawn.

## Rulings made while building
- The result types moved out of `mcp.rs` into `report.rs` and take their limits as parameters: the MCP server passes
  200, the command line `usize::MAX`. The MCP output did not change; its tests stayed green.
- `Versioned<T>` writes `version` in front of the flattened result, so the MCP types need no version field.
- The document is built after the operation succeeded and printed in one write. That is what makes "stdout is empty on
  an error" true, also for an export that fails on its third PDF.
- Update progress and the "installed" text go to stderr under `--json` (a flag on the background check says that
  stdout is data). The first version let them reach stdout in mode `install`, which broke the one-document rule; a
  test pins the fix.
- The notes of the course file come once at the top of `export`'s `notes` and of `check`'s `course_file`, as for MCP,
  and not once per sheet.
- A published JSON Schema file is not part of this. The field list here and in the manual is the contract.

## Consequences
- freemapper-courseplan and agents read `check` and `export` without parsing translated text.
- MCP and command line share one schema; a change to a field is a change to both, and the `version` rule applies to
  the command line.
- A large project gives a large document, since the command line cuts nothing.

## Open points
- `--json` for the other commands. The result of `init --update` already derives `Serialize` (ADR 0084).
- A JSON Schema file, if a caller asks for one.
