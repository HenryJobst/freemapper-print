# Start page for a start without arguments: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** On Windows, `freemapper-print.exe` started without arguments on a console opens a start page in the browser: create a project (map, optional courses, folder), open a project, or pick a recent one; then the editor.

**Architecture:** The editor server gets a start mode: routes `api/start/*` (recent, browse, create, open) and a project slot that the editor routes read once a project exists. `main` detects the bare Windows start and runs that server. `ops::init::init` does the creating; no logic of the page lives in `main.rs`.

**Tech Stack:** Rust 2024, axum (the editor's server), the editor's plain JS page, `dirs` (already a dependency), Playwright core for the browser test.

**Spec:** `docs/superpowers/specs/2026-11-30-start-page-design.md` (read it first; the plan argues from it).

## Global Constraints

- Windows only; macOS and Linux keep `arg_required_else_help` (help on a bare start). The test is `windows && arg_count == 1 && stdin_tty && stdout_tty`.
- `Done` ends the program (start page and editor view alike), as in freemapper; Ctrl+C too.
- Server on 127.0.0.1 only; every route under the random prefix; POSTs need the same-origin check the editor has.
- Create calls `ops::init::init` with `title: None`; same file, notes and errors as `init`. A folder with a `freemapper-print.toml` is never overwritten.
- Default folder: `<dirs::document_dir() else home else cwd>/freemapper/<map file stem>-<local date YYYY-MM-DD>`, then `-2`, `-3`.
- Recent list: `dirs::config_dir()/freemapper-print/recent.json`, absolute project-file paths only, newest first, at most 10, atomic write, a missing or broken file reads as empty.
- No new dependency. Texts de and en (`editor-*` ids) in `i18n/{de,en}/freemapper-print.ftl`. Source English; user-facing text through `unslop` and `humanizer`.
- Gates: `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test`, `scripts/check.sh` and `scripts/check.sh doc` before every push; `scripts/e2e.sh` after a page change; `tests --fix` and `scripts/badges.sh` as commits after committing.
- Commits: Conventional Commits with the two trailer lines the session gives. ADR 0083 and both changelogs in the same branch.

## Review Focus

- A bare start on macOS or Linux, or with any argument, or without a terminal, must not start a server: test the four cases of the pure function.
- `browse` with a relative path, a file instead of a folder, an unreadable folder, a link out of the tree, a path with `..`: refuse or answer with a message, never list outside what the call names and never panic.
- `create` into a folder that already has a `freemapper-print.toml`, into a folder that cannot be created, and with a map that is no `.omap`: nothing is written and the message is `init`'s.
- `recent.json` that is empty, truncated, holds relative paths, holds paths that no longer exist, or is not writable: the page still opens.
- Two quick `create` calls for the same folder (double click on the button): the second is refused, not merged.

---

### Task 1: Detection of the bare start and the start entry

**Files:**
- Modify: `crates/freemapper-print-cli/src/main.rs` (bare-start check before parsing, `arg_required_else_help` stays)
- Create: `crates/freemapper-print-cli/src/start.rs` (`pub fn opened_by_double_click`, `pub fn run`)

**Interfaces:**
- Produces: `start::opened_by_double_click(windows: bool, arg_count: usize, stdin_tty: bool, stdout_tty: bool) -> bool`; `start::run(texts: &Texts, lang: Option<String>) -> Result<(), OpError>` (filled in Task 4; here it calls `editor::run_start` stub that returns `Ok(())` after printing the address).

- [ ] **Step 1: Write failing tests** in `start.rs`: `a_bare_start_on_a_windows_console_counts_as_a_double_click` (`true,1,true,true` is true) and `other_starts_do_not` (`false,1,true,true`; `true,2,true,true`; `true,1,false,true`; `true,1,true,false` are all false).
- [ ] **Step 2:** `cargo test -p freemapper-print-cli start::` fails (function missing).
- [ ] **Step 3: Implement** the function (the body is the `&&` of the four) and wire `main`: when `opened_by_double_click(cfg!(windows), args.len(), stdin().is_terminal(), stdout().is_terminal())`, run `start::run` instead of parsing; print one console line (`start-console-line`, de/en) with the address.
- [ ] **Step 4:** the tests pass; `cargo run -p freemapper-print-cli` on macOS still prints help.
- [ ] **Step 5:** commit `feat(cli): detect a start without arguments on Windows`.

### Task 2: Recent projects

**Files:**
- Create: `crates/freemapper-print-cli/src/start/recent.rs` (turn `start.rs` into `start/mod.rs` if the file layout asks for it)

**Interfaces:**
- Produces: `Recent::load(dir: &Path) -> Vec<PathBuf>` (lenient), `Recent::push(dir: &Path, project: &Path) -> std::io::Result<()>` (dedupe, newest first, cap `MAX = 10`, absolute paths only, atomic write via temp file and rename), `Recent::visible(list: Vec<PathBuf>) -> Vec<PathBuf>` (drops paths whose file is gone), `recent_dir() -> Option<PathBuf>` (`dirs::config_dir()/freemapper-print`).

- [ ] **Step 1: Write failing tests** with `tempfile` dirs: `push_puts_the_newest_first_without_duplicates`, `the_list_holds_ten`, `a_broken_file_reads_as_empty`, `relative_paths_are_ignored_on_load_and_refused_on_push`, `a_deleted_project_is_not_visible`, `an_unwritable_dir_gives_an_error_not_a_panic`.
- [ ] **Step 2:** run, expect failures. **Step 3:** implement (serde_json is a dependency of the crate; JSON shape `{"projects": ["..."]}`). **Step 4:** pass. **Step 5:** commit `feat(cli): remember recent projects`.

### Task 3: Browse and default folder

**Files:**
- Create: `crates/freemapper-print-cli/src/start/browse.rs`

**Interfaces:**
- Produces: `browse(dir: Option<&Path>, kinds: Kinds) -> Result<Listing, BrowseError>` with `Kinds::{Omap, Courses, Folder}`; `Listing { dir: Option<PathBuf>, parent: Option<PathBuf>, folders: Vec<Entry>, files: Vec<Entry>, places: Vec<Place> }`; `places()` gives documents, home and on Windows the existing drive letters (`A:` to `Z:` with `Path::is_dir`); `default_folder(root: &Path, map: &Path, today: chrono::NaiveDate) -> PathBuf` (`<root>/<stem>-<date>`, `-2`, `-3` …). `BrowseError` has a one-sentence `Display`.

- [ ] **Step 1: Write failing tests** (tempdir): `lists_folders_and_the_wanted_files_sorted`, `omap_kind_shows_only_omap`, `courses_kind_shows_ppen_and_xml`, `hidden_entries_are_left_out`, `a_relative_path_is_refused`, `a_file_is_no_folder`, `an_unreadable_folder_gives_a_message` (unix only, mode 000), `without_dir_it_gives_places_only`, `default_folder_counts_up_when_it_exists`.
- [ ] **Step 2:** fail. **Step 3:** implement; extensions compared case-insensitively; symlinks listed by what they point to, never followed deeper. **Step 4:** pass. **Step 5:** commit `feat(cli): browse folders and files for the start page`.

### Task 4: Project slot and the `api/start/*` routes

**Files:**
- Modify: `crates/freemapper-print-cli/src/editor/api.rs` (the project path becomes a slot read once per request), `editor/server.rs` (routes, `serve_start`), `editor/mod.rs` (`run_start`), `start/mod.rs`
- Create: `crates/freemapper-print-cli/src/editor/start_api.rs` (handlers)
- Test: tests in `server.rs`/`start_api.rs` in the style of the existing `post_done` tests (real server on port 0)

**Interfaces:**
- Consumes: Tasks 2 and 3, `ops::init::init`.
- Produces: `GET api/start/recent` → `{ "projects": [{ "path", "folder" }] }`; `GET api/start/browse?dir=&kinds=` → the `Listing` as JSON, 400 with the message on `BrowseError`; `GET api/start/defaults?map=` → `{ "folder" }`; `POST api/start/create {map, courses?, folder, kind?}` → 200 `{ "project", "notes" }`, 409 `{ "exists": project }` when the folder has a project file, 422 `{ "need_kind": true }` on `KindUnknown`, 400 with `init`'s message otherwise; `POST api/start/open {project}` → 200 `{ "project" }` or 400. Both success paths set the slot and push the recent list (an error there goes to stderr only). Before the slot is set, editor routes answer 409 `{ "start": true }`. `editor::run_start(texts, lang, out, open)` serves until `api/done` or Ctrl+C. `edit <project>` keeps working: it fills the slot at start.

- [ ] **Step 1: Write failing tests**: `the_editor_routes_answer_409_before_a_project`, `create_makes_the_same_file_as_init` (compare with an `ops::init::init` run into another folder: byte equal after the folder-relative paths), `create_refuses_an_existing_project_file` (409, file untouched), `create_asks_for_the_kind_when_it_cannot_tell` (422, then ok with `kind`), `a_failed_create_writes_nothing`, `a_second_create_for_the_same_folder_is_refused`, `open_sets_the_slot_and_the_editor_routes_answer`, `open_refuses_a_file_that_does_not_load`, `done_ends_the_server_in_start_mode`, `a_post_without_the_origin_is_refused` (403).
- [ ] **Step 2:** fail. **Step 3:** implement: slot as `Arc<RwLock<Option<Arc<Api>>>>` or equivalent (builder's choice, see spec), one `create` lock so two calls cannot race; keep `Api::new` for `edit`. **Step 4:** pass, plus the whole existing editor test set. **Step 5:** commit `feat(editor): start mode with a project slot and the start routes`.

### Task 5: The start view of the page

**Files:**
- Modify: `crates/freemapper-print-cli/src/editor/web/{index.html,app.js,app.css}`, `i18n/{de,en}/freemapper-print.ftl`, `editor/page_tests.rs`
- Create: `crates/freemapper-print-cli/src/editor/web/start.js`

**Interfaces:**
- Consumes: the routes of Task 4. Produces: the page asks `api/project` first; on 409 `{start:true}` it shows the start view (recent list, "Create project": map picker, courses picker, folder field with default and a folder picker, kind question when asked; "Open project": picker for `freemapper-print.toml`), after success it runs the editor's `loadProject()`. The file picker is one dialog component for `omap`, `courses`, `folder`, `project`.

- [ ] **Step 1: Write failing page tests** (source-text checks in the style of `page_tests.rs`): every `editor-start-*` id used in `start.js` exists in both ftl files; `index.html` loads `start.js`; the picker asks only the three `kinds` and never builds an absolute path from a user string other than through `api/start/browse` answers.
- [ ] **Step 2:** fail. **Step 3:** implement the view with plain DOM like `forms.js`; texts through the page's `t()`; `Done` stays `close()`. **Step 4:** pass; run `scripts/e2e.sh` (existing eight scenarios stay green). **Step 5:** commit `feat(editor): the start view`.

### Task 6: Browser test, documentation, ADR

**Files:**
- Modify: `tests/e2e/editor.test.mjs`, `docs/manual/{de,en}.md`, `AGENTS.md`, `README.md`, `README.en.md`, `CHANGELOG.md`, `CHANGELOG.en.md`, `docs/glossary.md` (row "start page"), `docs/adr/README.md`
- Create: `docs/adr/0083-start-page-without-arguments.md` (with the Rulings of the SDD ledger), spec status to "Accepted"

**Interfaces:** consumes everything above.

- [ ] **Step 1:** e2e scenario `the start page creates a project and reopens it from the list`: start the editor in start mode (a hidden test flag `--start` on `edit`'s sibling is not added; the test starts the binary through a documented env switch `FREEMAPPER_PRINT_START=1` that `run_start` honours only in debug and test builds, or via `start::run` called by a small `start-test` helper, builder's choice and ruling), pick the fixture map in the browser, create, see the editor, `Done`, start again, click the recent entry. Run `scripts/e2e.sh`; expect nine scenarios green.
- [ ] **Step 2:** write the texts (manual: new section "Start without arguments"; `AGENTS.md`: a bare start on Windows opens the page, an agent never meets it because it has no terminal, elsewhere it prints the help; READMEs; changelogs under "Unreleased"). Apply `unslop` and `humanizer`.
- [ ] **Step 3:** ADR 0083 (decision: one server with a slot, browser-side file browser, Windows only, `Done` ends the program, recent list file) and the glossary row.
- [ ] **Step 4:** `scripts/check.sh`, `scripts/check.sh doc`, `scripts/check.sh tests --fix`, `scripts/badges.sh`, commits `docs: …`.
- [ ] **Step 5 (controller, not a task agent):** merge `--no-ff` into `main`, gates on `main`, push both remotes, wait for green CI; release later only on the user's wish. Windows is tested by CI only; say in the report that nobody has tried a real double click.
