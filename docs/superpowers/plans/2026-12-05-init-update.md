# `init --update` implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `freemapper-print init <folder> --update` and the MCP tool `update_project` add layouts for new print scales and assignments for new courses of the course file to an existing project, and change nothing else.

**Architecture:** A new operation `ops::init::update` beside `init`, reusing `plan_courses` and `project::fit_starter`, writing through `project::set_layout` and `project::set_assignment` (comment-preserving, as `ops::frames` does). CLI and MCP are thin wrappers over it.

**Tech Stack:** Rust 2024, clap, rmcp; no new dependency.

**Spec:** `docs/superpowers/specs/2026-12-05-init-update-design.md` (read it first).

## Global Constraints

- With `--update`, `--map`, `--title`, `--kind` are refused with exit 2; the folder argument is the project folder or file.
- The course file is the project's `[sources] courses`. A given `--courses` naming the same file is accepted; a project without a course file takes the given one into `[sources]`; a different file is refused with exit 2 and a sentence that says to edit `[sources] courses` by hand.
- Only additions: new layouts (id `<paper>-<scale>`, then `-2`, `-3` if taken; `crop`; description box unless IOF XML; fitted with `fit_starter`) and new assignments (to the existing layout with that print scale, else the new one). Existing layouts, assignments, masks, comments, `[sources] map` stay byte for byte.
- Stale entries (assignment for a course not in the file; assigned course whose file scale differs from its layout's) are reported, never changed or removed.
- Nothing new: exit 0, file byte-identical. `--dry-run` computes and reports the same and writes nothing. Everything is fitted before the first write; an error before the first write writes nothing.
- The result type derives `Serialize` (for #21). CLI and MCP give the same answers for the same input.
- Texts de and en (`ftl`), user-facing text through `unslop` and `humanizer`. Source English. Gates: `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test`, `scripts/check.sh`, `scripts/check.sh doc`, `tests --fix`, `scripts/badges.sh` as commits. Conventional Commits with the two trailer lines the session gives. ADR 0084 and both changelogs in the branch (the OCAD plan's ADR becomes 0085).

## Review Focus

- Hand-edited layout, comments and key order survive an update byte for byte (diff the file).
- Running `--update` twice: the second run is "nothing new" and the file is unchanged.
- A new course whose scale has no layout yet, and one whose scale has several layouts (takes the first in file order).
- Course file that no longer fits the map, a missing course file, a folder without a project: errors, nothing written.
- IOF XML (every course at the map scale, no description box).
- A layout id collision (`a4-5000` exists as a hand-made layout with another print scale): suffix, no overwrite.

## Task 1: The operation

**Files:** Modify `crates/freemapper-print-cli/src/ops/init.rs` (add `UpdateArgs`, `UpdateResult`, `pub fn update`), `crates/freemapper-print-cli/src/ops/mod.rs` if it needs a new `OpError` variant (`UpdateCoursesDiffer { given, project }`).

**Interfaces:**
- Produces: `pub struct UpdateArgs { pub project: PathBuf, pub courses: Option<PathBuf>, pub dry_run: bool, pub sheet_lang: SheetLang }`; `pub struct UpdateResult { pub path: PathBuf, pub layouts_added: Vec<InitLayout>, pub assignments_added: Vec<(String, String)> /* course, layout */, pub present: usize, pub stale: Vec<StaleEntry>, pub written: bool }`; `pub enum StaleEntry { NoCourse { course: String }, ScaleDiffers { course: String, layout: String, layout_scale: u32, file_scale: u32 } }` (all `Serialize`); `pub fn update(args: &UpdateArgs, progress: &mut dyn FnMut(InitProgress<'_>)) -> Result<UpdateResult, OpError>`.

- [ ] **Step 1: Failing tests** in the module's `tests` (fixtures as the existing init tests use): `adds_layout_for_new_scale_and_assignments`, `new_course_on_existing_scale_takes_existing_layout`, `nothing_new_leaves_file_byte_identical`, `hand_edits_and_comments_survive`, `second_run_is_nothing_new`, `different_courses_file_is_refused`, `missing_project_writes_nothing`, `dry_run_reports_and_writes_nothing`, `stale_entries_reported_not_changed`, `layout_id_collision_gets_suffix`, `iof_xml_adds_no_description_box`.
- [ ] **Step 2: Run them, expect FAIL.**
- [ ] **Step 3: Implement** `update`: load the project (`load_project`), resolve the course file, read the map, `plan_courses`, derive layouts present per print scale from the layouts' own scale (look at how `LayoutSpec` carries it; the layout `init` writes names the scale in its id and `map_frame` scale, use what the loader exposes), fit new layouts as `init` does (extract the shared per-scale fitting into one private function used by both), then write with `set_layout` and `set_assignment` unless `dry_run`.
- [ ] **Step 4: PASS.** Step 5: commit `feat(init): update an existing project from its course file`.

## Task 2: Command line

**Files:** Modify `crates/freemapper-print-cli/src/main.rs` (`InitArgs`: `--update`, `--dry-run`, `--map` optional but `required_unless_present = "update"`, `conflicts_with = "update"` for `--map`, `--title`, `--kind`; `init()` dispatch; report lines), `i18n/{de,en}/freemapper-print.ftl`.

- [ ] **Step 1: Failing tests** in `crates/freemapper-print-cli/tests/project_cli.rs`: `init_update_adds_and_reports` (stdout lists layouts and assignments, exit 0), `init_update_nothing_new_exit_0`, `init_update_with_map_is_exit_2`, `init_update_different_courses_exit_2`, `init_update_dry_run_writes_nothing`, de and en wording.
- [ ] **Step 2: FAIL.** Step 3: implement; help texts de and en. Step 4: PASS. Step 5: commit `feat(init): init --update on the command line`.

## Task 3: MCP tool

**Files:** Modify `crates/freemapper-print-cli/src/mcp.rs` (tool `update_project`: `project`, optional `courses`, `dry_run`, `lang`; result with `layouts_added`, `assignments_added`, `present`, `stale`, `written`, `messages`), tool list and required-parameters tables near line 2354, and the one-to-one test that runs binary and server on the same input.

- [ ] **Step 1: Failing tests:** `update_project_matches_command_line` (files, messages, exit/error), `update_project_relative_path_refused`, tool list contains `update_project`.
- [ ] **Step 2: FAIL.** Step 3: implement through `with_project_lock`. Step 4: PASS. Step 5: commit `feat(mcp): update_project tool`.

## Task 4: Documentation and finish

**Files:** Create `docs/adr/0084-init-update.md` (and index in `docs/adr/README.md`); modify manual de/en, `AGENTS.md` (command table row, MCP tool table, 17 tools), both READMEs if they list commands, both changelogs, `docs/glossary.md` if a term is new, `docs/tests.json` via `tests --fix`; renumber the OCAD plan's ADR to 0085.

- [ ] **Step 1:** write texts, run `unslop` and `humanizer`. Step 2: all gates, `scripts/e2e.sh` not needed (no page change). Step 3: whole-branch review (most capable model), one fix wave, merge `--no-ff`, gates on main, push both remotes, watch CI, remove worktree and branch, `cargo clean`, clean scratchpad.
