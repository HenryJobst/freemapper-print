# `--json` for `check` and `export` implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `check --json` and `export --json` print the result of the MCP tools `check_project` and `export_project`, plus `version`, as one JSON document on stdout.

**Architecture:** Move `CheckOut`, `ExportOut`, `SheetOut`, `FileOut`, `Note` and their builders (`check_out`, `export_out`, note budget) from `mcp.rs` into a shared module; the builders take limits as parameters. CLI commands choose the wrapper `Versioned<T>`.

**Tech Stack:** Rust 2024, serde, clap; no new dependency.

**Spec:** `docs/superpowers/specs/2026-12-05-json-output-design.md` (read it first).

## Global Constraints

- stdout holds exactly one JSON document with `--json`, nothing else; human lines are not printed; exit codes unchanged; errors as text on stderr with empty stdout.
- `version` is the integer 1; the schema is the MCP schema; no `more_*` fields on the command line (no caps); MCP output byte-identical to before (its tests stay green, caps stay 200).
- Texts de and en; user-facing text through `unslop` and `humanizer`; source English. Gates: `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, full `cargo test --workspace`, `scripts/check.sh`, `scripts/check.sh doc`, `tests --fix`, `scripts/badges.sh` as a commit. Conventional Commits with the two trailer lines the session gives. ADR 0085 and both changelogs in the branch (the OCAD plan's ADR then becomes 0086).

## Review Focus

- A project with more than 200 notes or sheets prints all of them on the command line and still caps at 200 over MCP.
- A sheet that fails to draw: `outcome: "failed"` with its note, exit 1 as before.
- `export --json` into a folder that does not exist, a full disk, a cancelled run: stdout empty, non-zero exit.
- Window or corridor masks, back pages and single-file exports appear in the files list as in MCP (pages field).
- A course name or path with quotes, backslashes or non-ASCII characters is valid JSON.

## Task 1: Shared result module and `--json`

**Files:** Create `crates/freemapper-print-cli/src/report.rs`; modify `crates/freemapper-print-cli/src/mcp.rs` (use the module), `main.rs` (`CheckArgs.json`, `ExportArgs.json`, `check()`, `export()`), `i18n/{de,en}/freemapper-print.ftl` (help texts), tests `crates/freemapper-print-cli/tests/project_cli.rs`.

**Interfaces:**
- Produces: `pub(crate) struct Versioned<T> { pub version: u32, #[serde(flatten)] pub body: T }` with `const JSON_VERSION: u32 = 1`; `check_out(texts, &CheckResult, max_sheets: usize, max_notes: usize) -> CheckOut` and `export_out(texts, &ExportResult, max_files: usize, max_notes: usize) -> ExportOut` (old call sites in `mcp.rs` pass 200).

- [ ] **Step 1: Failing tests** (CLI tests with the existing fixtures; parse stdout with `serde_json`): `check_json_has_version_notes_and_exit_code_1`, `check_json_clean_project_exit_0`, `check_json_failed_sheet_outcome`, `export_json_lists_files_with_bytes_and_reminder`, `export_json_error_leaves_stdout_empty`, `json_texts_follow_lang_but_codes_do_not`, `json_has_no_more_fields_beyond_200` (builder unit test with 250 notes, and the same builder with MCP limits cuts at 200), `json_escapes_odd_course_names`.
- [ ] **Step 2: FAIL.** Step 3: implement; with `--json` no `eprintln!` report lines (progress, summary, reminder as text); the MCP tests stay green. Step 4: full tests PASS. Step 5: commit `feat(cli): --json for check and export`.

## Task 2: Documentation and finish

**Files:** Create `docs/adr/0085-json-output.md` (decision, field list of both documents with `version`, versioning rule, Rulings made while building) and index row; rename the OCAD plan's ADR number to 0086; modify manual de/en (new section: `--json`, fields, versioning, exit codes), `AGENTS.md` (callers: use `--json`; command table switches), both READMEs (usage), both changelogs, `docs/tests.json` via `tests --fix`.

- [ ] **Step 1:** write texts, then `unslop` and `humanizer`. Step 2: all gates. Step 3: whole-branch review (most capable model), one fix wave, merge `--no-ff`, gates on main, push both remotes, watch CI, remove worktree and branch, `cargo clean`, clean scratchpad.
