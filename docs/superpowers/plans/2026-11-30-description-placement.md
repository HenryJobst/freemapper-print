# Control Description Placement per Course Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Place the control description box per course (by hand or automatically, at the standard's 6 mm, shrinking within the norm), with a fallback when nothing fits (`warn`, `omit`, `back`), usable from the command line, MCP and the editor.

**Architecture:** A new project table `[[description_placements]]` and the key `[print] min_cell_mm` hold the settings. The automatic search is a pure geometry module that gets the obstacles and an ink function and returns a deterministic spot. `render_course_sheet` skips the description element for `auto` rows, resolves the spot after the overprint and the other elements are known, and adds the box (or the fallback) afterwards. The back page is a second page of the course PDF.

**Tech Stack:** Rust 2024, toml/serde project file with comment-preserving edits (`crates/freemapper-print/src/project/edit.rs`), clap CLI, rmcp MCP, the browser editor (`editor/web/app.js`), Fluent texts (de/en).

**Spec:** `docs/superpowers/specs/2026-11-30-description-placement-design.md` (approved 2026-11-30; read it first, it holds the rules this plan only names).

## Global Constraints

- Branch `feat/description-placement`, worktree `.worktrees/description-placement`. Never touch `main`'s checkout or other sessions' branches.
- Source code, comments, specs, ADRs and plans in English; READMEs, manual, changelog bilingual (de/en). German text says „Bundesland“.
- User-facing text (ADR, manual, README, changelog, CLI help, notes longer than a short phrase) goes through the `unslop` and `humanizer` skills; a subagent that writes it reads both SKILL.md files.
- Glossary row before or with the code of a new term (`docs/glossary.md`). ADR 0081 records the decisions in the same branch. Changelog entries under "Unveröffentlicht"/"Unreleased" in both files.
- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` green; `scripts/check.sh`; after changing tests `scripts/check.sh tests --fix`, after docs/ADRs `bash scripts/badges.sh`. Chain gates and pushes with `&&`, never `;`.
- Standard cell size 6 mm; norm range 5 to 7 mm; a ladder step under 5 mm only with a warning; `[print] min_cell_mm` 4 to 7, default 4.0.
- A project file without the new table or key prints byte-identical PDFs to before.
- Commits: Conventional Commits with scope, English subject, then a blank line and the lines `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>` and `Claude-Session: https://claude.ai/code/session_01BW25YpQzNgpyx83gc57xBg`.
- Core crates are pinned at v0.34.0; no core change in this plan. If a task finds it needs one, stop and report (BLOCKED).
- Never put the user's e-mail anywhere; nothing private in the public repo.

## Review Focus

1. A project without `[[description_placements]]` and `min_cell_mm`: the exported PDFs and the notes are as before (Task 4 test).
2. Two courses on one layout, one `auto`, one fixed: each gets its own spot, neither changes the other or the layout element (Task 4).
3. A map so full of obstacles that no spot exists even at the smallest allowed size: each of `warn`, `omit`, `back` behaves as the spec says, and `min_cell_mm = 5.0` stops the ladder at 5 mm (Tasks 2, 3, 4).
4. Determinism: the same project gives the same spot twice and in any course order (Task 3).
5. A row for a course the course file does not have (stale), or a course from IOF XML (no descriptions): the row is kept and ignored, with the existing `NoDescriptionBox` note for IOF XML; `descriptions set` refuses an unknown course (Tasks 1, 4, 6).
6. A fixed `at` that covers a logo warns with `DescriptionCoversElement` and never shrinks the box (Task 4).

---

### Task 1: Project model, validation and edit function

**Files:**
- Modify: `crates/freemapper-print/src/project.rs` (structs, validation, accessors, round trip), `crates/freemapper-print/src/project/edit.rs` (set/replace one row)
- Test: the `tests` modules of both files

**Interfaces:**
- Produces in `project.rs`:
  - `pub struct DescriptionPlacement { pub course: String, pub at: DescriptionAt, pub fallback: DescriptionFallback, pub cell_mm: Option<f64> }` (serde, `deny_unknown_fields`, `at` and `fallback` default, `cell_mm` skipped when `None`).
  - `pub enum DescriptionAt { Auto, Fixed(Anchor) }`, written as the string `"auto"` or an inline table `{ to, corner, offset_mm }` (custom serde or an untagged enum; default `Auto`).
  - `pub enum DescriptionFallback { Warn, Omit, Back }` (`#[serde(rename_all = "lowercase")]`, default `Warn`).
  - `Project.description_placements: Vec<DescriptionPlacement>` (`#[serde(default, skip_serializing_if = "Vec::is_empty")]`).
  - `PrintSettings.min_cell_mm: Option<f64>`, `PrintSettings::min_cell_mm(&self) -> f64` (4.0 when `None`), `MIN_DESCRIPTION_CELL_MM: f64 = 4.0`, `MAX_DESCRIPTION_MIN_CELL_MM: f64 = 7.0`.
  - `impl Project { pub fn description_placement(&self, course: &str) -> Option<&DescriptionPlacement> }`.
- Produces in `project/edit.rs`: `pub fn set_description_placement(path: &Path, row: &DescriptionPlacement) -> Result<Change, EditError>` (adds the row, or replaces the row of the same course; keeps comments and the rest of the file as the existing edit functions do; follow `numbers`' edit function for the shape of `Change` and the error type).

- [ ] **Step 1: Write failing tests** in `project.rs`: (a) a file with `[[description_placements]]` rows `{course = "A", at = "auto", fallback = "omit"}` and `{course = "B", at = { to = "page", corner = "top_right", offset_mm = [3.0, 4.0] }, cell_mm = 5.5}` loads with those values and writes back to the same text; (b) a file without the table and without `min_cell_mm` writes back unchanged and `PrintSettings::default().min_cell_mm()` is 4.0; (c) errors that name the key and line: two rows for course "A"; `cell_mm = 3.9` and `= 10.1`; `min_cell_mm = 3.9` and `= 7.1`; `min_cell_mm` larger than a row's `cell_mm`; a non-finite `offset_mm`; (d) a row for a course nobody has loads fine (stale).
- [ ] **Step 2: Run** `cargo test -p freemapper-print description_placement` and see them fail to compile.
- [ ] **Step 3: Implement** the types and `validate` additions in `project.rs` per the Interfaces block; the corner and anchor types are the existing `Corner` and `Anchor`.
- [ ] **Step 4: Write failing tests** in `project/edit.rs`: adding a row to a file with comments keeps every comment; setting the same course twice leaves one row; the file loads again.
- [ ] **Step 5: Implement** `set_description_placement`; run the tests of both modules until green.
- [ ] **Step 6: Commit** `feat(project): description placement rows and min_cell_mm`.

### Task 2: Size ladder and notes

**Files:**
- Create: `crates/freemapper-print/src/sheet/description_size.rs` (declare `mod description_size;` in `sheet/mod.rs`)
- Modify: `crates/freemapper-print/src/sheet/mod.rs` (`SheetNote` variants), `crates/freemapper-print-cli/src/main.rs` (note → message id mapping), `crates/freemapper-print-cli/i18n/{de,en}/freemapper-print.ftl`, `crates/freemapper-print-cli/src/text.rs` (`sample_args` for new variables)

**Interfaces:**
- Produces:
  - `pub const STANDARD_MIN_CELL_MM: f64 = 5.0;` and `pub const LADDER_MM: [f64; 6] = [7.0, 6.5, 6.0, 5.5, 5.0, 4.0];`
  - `pub fn size_ladder(start_mm: f64, min_mm: f64) -> Vec<f64>`: the sizes of `LADDER_MM` that are at most `start_mm` and at least `min_mm`, largest first; when `start_mm` is itself not in the list it comes first (a start of 8 gives `[8, 7, ...]` only if the row asked for 8; a start of 6.2 gives `[6.2, 6.0, ...]`); a start under `min_mm` gives `[start_mm]` alone.
  - `SheetNote::DescriptionBelowStandard { course: String, cell_mm: f64 }` (warning), `DescriptionBelowMinimum { course: String, cell_mm: f64, min_mm: f64 }` (warning), `DescriptionOmitted { course: String }` (info), `DescriptionOnBackPage { course: String }` (info), `DescriptionCoversElement { course: String, id: String }` (warning). Severity follows how the existing variants are classified in `mod.rs`.
  - `pub fn size_notes(course: &str, cell_mm: f64, min_mm: f64) -> Vec<SheetNote>`: `DescriptionBelowStandard` when `cell_mm < 5.0`, `DescriptionBelowMinimum` when `cell_mm < min_mm`.

- [ ] **Step 1: Write failing tests** in `description_size.rs`: `size_ladder(6.0, 4.0) == [6.0, 5.5, 5.0, 4.0]`; `size_ladder(6.0, 5.0) == [6.0, 5.5, 5.0]`; `size_ladder(7.0, 5.0) == [7.0, 6.5, 6.0, 5.5, 5.0]`; `size_ladder(6.2, 5.0) == [6.2, 6.0, 5.5, 5.0]`; `size_ladder(4.0, 5.0) == [4.0]`; `size_notes("A", 4.0, 4.0)` has only `DescriptionBelowStandard`; `size_notes("A", 4.5, 5.0)` has both; `size_notes("A", 6.0, 5.0)` is empty.
- [ ] **Step 2: Run** them and see them fail.
- [ ] **Step 3: Implement** the module and the five `SheetNote` variants; give each note its message id (`note-description-below-standard`, `note-description-below-minimum`, `note-description-omitted`, `note-description-on-back-page`, `note-description-covers-element`) in both `.ftl` files with variables (`$course`, `$cell_mm`, `$min_mm`, `$id`) and extend `sample_args`.
- [ ] **Step 4: Run** `cargo test --workspace` (the catalog test checks de/en parity and variables) until green; `scripts/check.sh tests --fix`.
- [ ] **Step 5: Commit** `feat(sheet): description size ladder and notes`.

### Task 3: Automatic spot search

**Files:**
- Create: `crates/freemapper-print/src/sheet/description_spot.rs` (declare in `sheet/mod.rs`)
- Test: same file

**Interfaces:**
- Consumes: `PaperBox` (page mm, `min`/`max` tuples, `crate::render::page::PaperBox`).
- Produces:
  - `pub struct SpotQuery<'a> { pub page: PaperBox, pub margin_mm: f64, pub frame: PaperBox, pub hard: &'a [PaperBox], pub round: &'a [(Pt, f64)], pub ink: &'a dyn Fn(PaperBox) -> f64 }` where `hard` are other elements' boxes and `round` are course symbols as centre and radius (control circles, start, finish, control numbers as boxes go into `hard`), `Pt = (f64, f64)`.
  - `pub fn find_spot(q: &SpotQuery<'_>, width_mm: f64, height_mm: f64) -> Option<PaperBox>`: grid step 2 mm over `page` shrunk by `margin_mm`, box top-left on the grid; a candidate is out when it intersects any `hard` box, any `round` circle (`distance from centre to the box < radius`), or leaves the shrunk page; the best candidate has the smallest `ink(box)`; ties go to the candidate nearest a corner of `frame`, then the smaller grid index (row-major). Pure and deterministic.
  - `pub fn find_with_ladder(q: &SpotQuery<'_>, ladder: &[f64], size_of: &dyn Fn(f64) -> (f64, f64)) -> Option<(f64, PaperBox)>`: the first size of `ladder` for which `find_spot` has a result; `size_of(cell_mm)` gives the box's width and height at that cell size.

- [ ] **Step 1: Write failing tests**: an empty 210 × 297 page with margin 8 and zero ink gives a spot at a frame corner (assert the exact box for the corner tie-break: top-left of the frame); a hard box over the top-left corner moves the result to another corner; ink 0 in the lower right and 1 elsewhere gives the lower right; a circle on the only free area removes it (`None`); two runs and a reversed `hard` order return the same box; `find_with_ladder` with a page where only a 5 mm box fits returns `(5.0, box)`.
- [ ] **Step 2: Run** and see them fail, **Step 3: implement**, **Step 4: run** green.
- [ ] **Step 5: Commit** `feat(sheet): find a free spot for the description box`.

### Task 4: Course sheet integration

**Files:**
- Modify: `crates/freemapper-print/src/sheet/course_sheet.rs` (`render_course_sheet`, `place_descriptions`, `DescriptionSource`), `crates/freemapper-print/src/sheet/mod.rs` (`SheetReport` fields, `render_body` to skip an `auto` description element), possibly `crates/freemapper-print/src/numbers.rs` for the ink source
- Test: `course_sheet.rs` tests (use its fixtures, see the existing description tests near line 1158)

**Interfaces:**
- Consumes: Tasks 1 to 3.
- Produces on `SheetReport`: `pub description: Option<DescriptionResult>` and `pub back_page: bool`, with `pub struct DescriptionResult { pub course: String, pub rect: PaperBox, pub cell_mm: f64, pub auto: bool }`.
- Behaviour (spec sections "Design", "Fallback", "Calls made"):
  - A course with no row: today's path, nothing changes (first Review Focus line).
  - Row with fixed `at`: the box is placed at that anchor with the row's `cell_mm`, else the element's, else the profile's; never shrunk; `ElementCoversCourse` as today; `DescriptionCoversElement` for each other element (footer included, by id) its box intersects; left out with `NoDescriptionBox` when it would leave the page. A row works without a `control_descriptions` element on the layout.
  - Row with `auto`: `render_body` leaves the description element out; after the overprint and the numbers are placed, the other elements' boxes (`rects` of `render_body`), the course symbols (the shapes `elements_over_course` uses) and the control numbers' boxes are the obstacles; the ink function sums map ink under the box weighted by the rule `placement_weights` (look in `crate::placement` and `numbers::place_on_sheet` for how number scoring reads the page's drawn objects, and reuse that; map text objects count with the highest class factor); size ladder from `size_ladder(start, profile.min)`; `profile.min` is `[print] min_cell_mm`. A size under 5 mm or under the minimum adds `size_notes`. The box items are appended to the page after the rest, `report.description` is set.
  - No spot at any size: `warn` places the box at the best candidate of the start size ignoring the course and element exclusions (the ink and frame rules still apply) and adds `ElementCoversCourse` as today; `omit` draws nothing and adds `DescriptionOmitted`; `back` draws nothing on the sheet, sets `report.back_page = true` and adds `DescriptionOnBackPage`.
  - A course from IOF XML or without descriptions: row ignored, existing `NoDescriptionBox` note.

- [ ] **Step 1: Write failing tests** with a descriptions-capable fixture course: (a) no row: the page items and notes equal those of a run on the same project value before this change (compare against a freshly built project without the table; also assert `report.description` is `None`); (b) `auto`: `report.description` is `Some`, `cell_mm == 6.0`, `auto == true`, its rect intersects no other element rect and no control circle; (c) the same project twice gives the same rect; (d) a fixed row on a layout with a logo at the same spot gives `DescriptionCoversElement` with the logo's id and the box stays 6 mm; (e) an `auto` row on a page where a project forces tight space (add large text elements to leave only a 5 mm spot) gives `cell_mm == 5.0` and no `DescriptionBelowStandard`; with space for 4 mm only gives 4.0 and the warning; with `min_cell_mm = 5.0` and space for 4 mm only it takes the fallback; (f) the three fallbacks as in the Behaviour block; (g) two courses on one layout, one `auto` and one fixed, differ and the layout's element position is unchanged; (h) a row for a course from IOF XML leaves the sheet without a box and with `NoDescriptionBox`.
- [ ] **Step 2: Run** and see them fail. **Step 3: Implement** in the order: row lookup and fixed path, then auto path, then fallbacks. Keep `place_descriptions`' drawing code as the one drawer; give it the cell size and the anchor point as parameters instead of reading them from the element spec only.
- [ ] **Step 4: Run** `cargo test -p freemapper-print` green; `cargo clippy`; `scripts/check.sh tests --fix`.
- [ ] **Step 5: Commit** `feat(sheet): place the description box per course`.

### Task 5: Back page in the export

**Files:**
- Modify: `crates/freemapper-print/src/export.rs` (course export per course and single file), `crates/freemapper-print/src/sheet/course_sheet.rs` (or a new `description_back.rs` in `sheet/`) for the back sheet
- Test: `export.rs` tests

**Interfaces:**
- Consumes: `SheetReport.back_page` (Task 4).
- Produces: `pub fn render_description_back(project, map, courses, course, layout, logos) -> Result<(RenderedPage, SheetReport), SheetError>`: a white page of the layout's page size, the description box at the start cell size (the ladder if it does not fit the page), upper left inside the layout's `map_frame.margin_mm`, with the box's event and course rows as it already carries them, plus the credit line of the sheet so every output names freemapper-print.
- Behaviour: a course sheet with `back_page` becomes two pages. `export_courses` writes both pages into the course's one PDF; `export_courses_single_file` appends the back page after the course's front page. Reuse the page-merging the single-file path already has; if the page builder cannot emit such a page without a core change, report BLOCKED.

- [ ] **Step 1: Write failing tests**: a course with fallback `back` exports a PDF with two pages (count pages by the existing helper the single-file tests use), the second page holds the description (assert a non-empty sheet item list on the back page), the first holds none; single file has `courses + backs` pages in the right order; a course without `back_page` is unchanged (one page).
- [ ] **Step 2 to 4: run, implement, run green.**
- [ ] **Step 5: Commit** `feat(export): description on a back page`.

### Task 6: Command line and MCP

**Files:**
- Create: `crates/freemapper-print-cli/src/ops/descriptions.rs` (`pub mod descriptions;` in `ops/mod.rs`)
- Modify: `crates/freemapper-print-cli/src/main.rs` (`Commands::Descriptions`, subcommands `set`, `accept`, `list`), `crates/freemapper-print-cli/src/mcp.rs` (tool `set_description_placement`, `check_project` reports the resolved position), `ops/error.rs`, i18n files, tests `tests/project_cli.rs`/`tests/mcp_cli.rs` (tool count)
- Test: `ops/descriptions.rs` and the CLI/MCP test files

**Interfaces:**
- Consumes: Tasks 1 and 4.
- Produces: `pub struct DescriptionArgs { pub project: PathBuf, pub course: Option<String>, pub at: Option<AtSpec>, pub fallback: Option<DescriptionFallback>, pub cell_mm: Option<f64>, pub dry_run: bool }` with `AtSpec::{Auto, Fixed(Anchor)}`, `pub fn set(args) -> Result<DescriptionSet, OpError>`, `pub fn accept(project, course) -> Result<DescriptionSet, OpError>`, `pub fn list(project, course: Option<String>) -> Result<Vec<DescriptionLine>, OpError>` where `DescriptionLine { course, at_auto: bool, rect_mm, cell_mm, fallback, notes: Vec<String> }`.
- Commands: `descriptions <project> [--course <name>]` lists; `descriptions set <project> --course <name> [--at auto|<corner>:<x>,<y>[:page|frame]] [--fallback warn|omit|back] [--cell-mm <mm>] [--dry-run]`; `descriptions accept <project> --course <name>`. `set` refuses a course the course file does not have, a missing project, `--cell-mm` outside 4 to 10. `accept` writes a fixed `at` (page, nearest corner, offset) and `cell_mm` only when `auto` found a spot; with a fixed row or a `warn`, `omit` or `back` result it writes nothing and exits 1 with a message (as `numbers accept`).
- MCP: `set_description_placement` with `course`, optional `at` (`"auto"` or `{to, corner, offset_mm}`), `fallback`, `cell_mm`, `accept`, `dry_run`; the tool count goes 14 → 15 in `mcp.rs` tests and `tests/mcp_cli.rs`.

- [ ] **Step 1: Write failing tests**: `set` adds a row and the project loads; `set --dry-run` writes nothing; `set` for an unknown course exits 2 with the course name; `accept` after `auto` makes `check`'s sheet equal the auto one (compare `list` before and after); `accept` on a fixed row exits 1; `list` shows position, size and notes; the MCP tool does the same and appears in the tool list.
- [ ] **Step 2 to 4: run, implement, run green.** Texts through unslop and humanizer; `--lang de|en` parity.
- [ ] **Step 5: Commit** `feat(cli): descriptions command and MCP tool`.

### Task 7: Editor

**Files:**
- Modify: `crates/freemapper-print-cli/src/editor/web/app.js` (key steps, selecting and moving the description on a course sheet), `editor/web/forms.js` (description form), `editor/edits.rs` (op `set_description_placement`), `editor/server.rs` tests, i18n files (`editor-*` keys)
- Test: server tests in `editor/server.rs`; a JS-level check only if the repo has one

**Interfaces:**
- Consumes: Task 6's `ops::descriptions::set`.
- Produces: in `app.js` two constants `SNAP_MM = 0.5` (exists) and `JUMP_MM = 5.0`; `onSheetKey` moves the selected element by `SNAP_MM` per arrow press and by `JUMP_MM` with Shift, for every element kind. A move of the description on a course sheet sends the op `set_description_placement` with a fixed anchor (nearest page corner and offset) for that course; on a layout sheet it moves the element as before. The form of the selected description shows the course, `auto` or fixed with a button "Back to automatic", `fallback`, `cell_mm` and the resolved size, and shows its notes.

- [ ] **Step 1: Write failing server tests**: the op writes the row, the sheet's description rect follows the new anchor, undo restores the file, a second move is a second undo step; the op for an unknown course is refused; the op leaves the layout's element offset and other courses untouched.
- [ ] **Step 2: Run** and see them fail. **Step 3: Implement** the op in `edits.rs` and the front end; the key step change affects all elements.
- [ ] **Step 4: Run** `cargo test -p freemapper-print-cli` green, and read `app.js` once for the consistency of both step sizes (every key move uses the two constants). Say in the report that no real browser was clicked unless it was.
- [ ] **Step 5: Commit** `feat(editor): move the description box by mouse and keys`.

### Task 8: Documentation

**Files:**
- Create: `docs/adr/0081-description-placement-per-course.md` (and its row in `docs/adr/README.md`)
- Modify: `docs/glossary.md` (rows: Platzierung der Beschreibung / description placement, Rückseite / back page), `docs/manual/de.md` and `docs/manual/en.md` (project file keys `[[description_placements]]` and `[print] min_cell_mm`, the command, the tool table, the check-notes table, the editor chapter's key steps 0.5 mm and 5 mm, an example), `AGENTS.md` (commands table, tools table), `README.md`/`README.en.md` (what works), `CHANGELOG.md`/`CHANGELOG.en.md` ("Unveröffentlicht"/"Unreleased"), `docs/sbom.cdx.json` and `docs/tests.json` if the gates ask
- Test: `scripts/check.sh`

**Interfaces:** the ADR records every `Ruling:` line of this plan's SDD ledger and the spec's "Calls made" section; Berlin/Brandenburg 5 mm appears as the manual's example for `min_cell_mm = 5.0` (a hint, not a rule the program applies).

- [ ] **Step 1:** write the ADR, glossary rows and manual text (the writing subagent reads the `unslop` and `humanizer` SKILL.md files and applies both).
- [ ] **Step 2:** `bash scripts/badges.sh && scripts/check.sh sbom --fix && scripts/check.sh tests --fix && scripts/check.sh` all green.
- [ ] **Step 3: Commit** `docs: description placement per course (ADR 0081)`.
