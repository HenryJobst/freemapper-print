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
without a course file), `courses` (one sheet per course) and `layouts` (each layout once as a sheet without a course, as `export --layout`
writes it).
A sheet has `outcome` (`drawn`, or `failed` when it could not be drawn), `course` (or `null`), `layout`, `paper`
and `print` (both left out when `failed`; `paper` is also left out when the layout sets `page_mm`), `needs_attention`, `description` (only for a course with a
`[[description_placements]]` row) and `notes`. `print` has `page_mm` (an array `[width, height]` in mm, the real size and the only one that is always right), `print_scale`,
`geometry_factor` and `symbol_factor`. `description` has `rect_mm` (`x`, `y`, `width`, `height`), `cell_mm`, `auto`
and `fallback`. A note has `kind` (stable snake_case name), `severity` (`info`, `warning` or `error`), `course` (or
`null`) and `message`.

### The document of `export --json`
`version`, `out_dir` (absolute), `files`, `notes`, and when they apply `reminder` (print at actual size; left out when nothing
was written) and `message` (why nothing was written, when the course file has no course to export). A file has
`path` (absolute), `bytes` (`null` when it could not be read back) and, for a PDF per layout or course, `course` (left out for a
layout without a course), `layout`, `paper` and `print`; for the single file (`--single-file`) it has `pages` instead
and no `course`, `layout`, `paper` or `print`, because its pages may use several layouts. `notes` lists first those of
the course file, then those of each sheet in the order drawn. In layout mode the notes carry `course: null`. `message`
and `reminder` use the wording of the command line (with its switches), not the MCP wording.

### The kinds of notes
`kind` is one of these names at this version. Print: `non_standard_scale`, `overflow`, `skipped_objects`, `unknown_type_objects`, `truncated_objects`, `page_limit`, `dropped_pattern_objects`, `substituted_fonts`, `missing_glyphs`. Sheet: `element_outside_page`, `element_overlaps_map`, `larger_than_a3`, `missing_scale_or_contour`, `footer_overlaps_map`, `footer_outside_page`, `footer_covers_element`, `missing_scale_check_bar`, `map_cropped`, `map_cropped_to_course`, `north_lines_added`, `north_lines_without_symbol`, `copyright_truncated`, `copyright_line_cut`, `logo_skipped`, `logo_simplified`, `unknown_placeholder`, `unknown_part`, `credit_line_moved`, `course_outside_frame`, `default_layout`, `element_covers_course`, `no_description_box`, `description_below_standard`, `description_below_minimum`, `description_omitted`, `description_on_back_page`, `description_covers_element`, `description_covers_number`, `unknown_description_symbol`, `overprint_cut`, `masks_capped`, `overprint_in_masked_area`, `control_in_masked_area`, `mask_covers_nothing`, `white_outs_cover_nothing`, `element_covers_window`, `mask_leaves_no_window`, `mask_check_limited`, `course_value_unknown`, `course_placeholder_not_filled`, `number_conflict`, `number_gap_out_of_range`, `number_search_limited`, and `sheet_failed`. Course file: `course_unknown_element`, `course_forked`, `course_alternative_controls`, `course_notes_truncated`, `course_white_out`, `course_no_descriptions`, `course_map_issue_as_start`, `course_variations`. Course fit: `fit_y_up_detected`, `fit_orientation_assumed`, `fit_axis_against_format`, `fit_scale_unchecked`, `fit_georef_checked`, `fit_georef_skipped`, `fit_georef_check_off`, `fit_placed_by_georef`. Leftovers: `stale_assignment`, `stale_correction`, `stale_changed_base`, `stale_mask`. Masks: `mask_unused`, `white_out_by_number`. The manual repeats the list; a program treats an unknown name as a note of unknown meaning.

A course that is left out of the print comes as the note `course_variations` (forks or loops) or
`course_alternative_controls`, severity `warning`, with the name of the course in `course`. With a course file the note
is in `course_file` of `check` and in `notes` of `export`; the course has no sheet and no file. `course_forked` only
informs.

## Rulings made while building
- The result types moved out of `mcp.rs` into `report.rs` and take their limits as parameters: the MCP server passes
  200, the command line `usize::MAX`. The MCP output did not change; its tests stayed green.
- `Versioned<T>` writes `version` in front of the flattened result, so the MCP types need no version field.
- The document is built after the operation succeeded and printed in one write. That is what makes "stdout is empty on
  an error" true, also for an export that fails on its third PDF.
- Update progress and the "installed" text go to stderr under `--json` (a flag on the background check says that
  stdout is data). The first version let them reach stdout in mode `install`, which broke the one-document rule. Two
  unit tests pin what can be pinned: the report writes to stderr when stdout is data, and `check --json` and
  `export --json` pass that flag (`owns_stdout`). No test runs a real installation, which needs a signed release.
- The notes of the course file come once at the top of `export`'s `notes` and of `check`'s `course_file`, as for MCP,
  and not once per sheet.
- `paper` is left out when the layout sets its own `page_mm`. The nominal paper of such a layout (A4 by default) names
  the wrong size, and a wrong name is worse than none. The change is in the shared builder, so MCP and the command
  line agree; `print.page_mm` is the size to read.
- `out_dir` and the file paths are absolute: a relative `--out-dir` is joined with the working folder
  (`std::path::absolute`, which needs no existing path). A caller in another folder can then open the files.
- The command line passes `NO_LIMIT` (`usize::MAX`); `check_document` and `export_document` in `main.rs` have a test
  with 250 notes that shows no cut and no `more*` field.
- On `check`, exit code 1 with a document means notes (`needs_attention`); exit code 1 with an empty stdout is an
  error. A caller tells them apart by stdout.
- A program that calls freemapper-print sets `FREEMAPPER_PRINT_UPDATE=off`: in mode `install` the program replaces
  itself after a successful export, and a caller does not want that in the middle of a run.
- A published JSON Schema file is not part of this. The field list here and in the manual is the contract.

## Consequences
- freemapper-courseplan and agents read `check` and `export` without parsing translated text.
- MCP and command line share one schema; a change to a field is a change to both, and the `version` rule applies to
  the command line.
- A large project gives a large document, since the command line cuts nothing.

## Open points
- `--json` for the other commands. The result of `init --update` already derives `Serialize` (ADR 0084).
- A JSON Schema file, if a caller asks for one.
