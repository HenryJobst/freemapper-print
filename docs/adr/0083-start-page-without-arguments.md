# 0083. Start page without arguments

Date: 2026-11-30
Status: Accepted

## Context
A course setter on Windows double-clicks `freemapper-print.exe`. Until now that printed the help in a console
window that closed at once. freemapper opens a selection page in that case. The person asked for the same here
(issue #23): choose a map, optionally the courses and a folder, and land in the editor; a person who has worked
before sees the last projects and reopens one with a click. macOS and Linux keep the help, so scripts and agents
never start a server by accident. The design is `docs/superpowers/specs/2026-11-30-start-page-design.md`.

## Decision
- `main` checks the bare start before it parses the arguments. It counts as a double click when the system is
  Windows, there is no argument besides the program name, and both stdin and stdout are terminals (the test of
  freemapper, a pure function with a test for the four cases). The program prints one line with the address and
  runs the start server until the page says `done` or Ctrl+C.
- The start server is the editor server without a project. The editor's `Api` sits in a slot
  (`RwLock<Option<Arc<Api>>>`); the routes under `api/start/*` fill it, the editor routes answer 409 `{start:true}`
  while it is empty. The address and the random prefix stay the same. One start serves one project: a second
  `create` or `open` with a filled slot answers 409 `{started:true}`. `Done` ends the program in the start view and
  in the editor view alike, as in freemapper; the editor page is one page with two views.
- Files and folders are chosen in a browser-side picker that lists what `GET api/start/browse` returns: the folders
  of a directory and the files of the wanted kind (`.omap`; `.ppen` and `.xml`; folders only), sorted, hidden
  entries left out, with the parent path and the start places (documents folder, home folder, on Windows the
  drive letters). An unreadable folder, a path that is no folder and a relative path come back as a message. Links
  are listed as what they point to and never followed outside the call. No native dialog, no new dependency.
- `POST api/start/create` with `{map, courses?, folder, kind?}` calls `ops::init::init` with `title: None`, so file,
  notes and errors are those of the command. The default folder is `<documents>/freemapper/<map name>-<date>`
  (`dirs::document_dir()`, else the home folder, else the working folder), with `-2`, `-3` while the name exists.
  A folder that holds a `freemapper-print.toml` is never overwritten: the answer is 409 `{exists}` and the page
  offers to open it. `KindUnknown` answers 422 `{need_kind}` and the page asks for sprint, schoolyard or forest.
  `init` writes nothing on an error, and a test pins that.
- `POST api/start/open` with `{project}` (a project file or its folder) loads it as `edit` does and switches to the
  editor.
- `recent.json` in `dirs::config_dir()/freemapper-print/` holds absolute project-file paths, newest first, at most
  10, no duplicates, written when a project is created or opened, atomically (temporary file and rename), read
  leniently (a missing or broken file is an empty list), shown only for files that still exist. A failed write is
  ignored with a line on stderr. Nothing else is stored.
- For tests, `FREEMAPPER_PRINT_FORCE_START=1` with no argument counts as a double click on every system and opens no
  browser. It is no command and no flag and is named in `AGENTS.md` for people who work on the code.
- Texts are German and English like the editor's (`editor-start-*`, `start-*` in the `.ftl` files).

## Rulings made while building
- Task 1 creates `src/start/mod.rs` from the start (no `start.rs` first), which avoids a rename in Task 2. Cost:
  none.
- Task 1's `start::run` printed the console line and returned `Ok(())` until Task 4 served the page. Cost: a
  trivial placeholder commit.
- The e2e test starts start mode with `FREEMAPPER_PRINT_FORCE_START=1`, read by `main` only when there are no
  arguments. It counts as a double click without the terminal test, on every system. This respects the spec (no new
  command or flag) and can be tested. Cost: one env var that the user documentation does not mention.
- The default folder uses the UTC date, not the local date. The CLI crate has no local-time facility and the spec
  forbids a new dependency. Cost: between midnight and one or two in the morning local time the folder name is a day
  off. The manual says so.
- A forced start prints the address but opens no browser, so tests and scripts never launch one. Cost: none.
- A second `create` or `open` with a filled slot answers 409 `{started:true}`: one start serves one project. Cost:
  none.
- The notes of `create` are not shown in the start view, because the editor has no place for them and its check
  view shows the same notes after opening. Cost: a person misses an `init` note until they look at `check`.
- "Open project" uses the folder picker (`browse` has no project kind) and posts `api/start/open` with the folder.
  Cost: the person picks the folder, not the toml file.
- The start view guards against double clicks (one request at a time, buttons off while it runs) and the picker
  moves focus to its first entry after each listing. Cost: none.
- The browser test of the start page lives in its own file, `tests/e2e/start.test.mjs`, which sorts after
  `editor.test.mjs` and gets the program from `E2E_BIN`. Each start runs with `HOME`, `XDG_CONFIG_HOME` and
  `XDG_DOCUMENTS_DIR` in a temporary folder, so the test never touches the real `recent.json`. Cost: on Windows
  `dirs` reads known folders, not these variables; the test is for macOS and Linux, like `scripts/e2e.sh`. On
  Linux `dirs` finds the documents folder in `$XDG_CONFIG_HOME/user-dirs.dirs` (checked in `dirs-sys` 0.5.0), not in
  `XDG_DOCUMENTS_DIR`, so the test writes that file into its temporary config folder.

- The fix round 1 of Task 1 (three Minors, a nine-line mechanical diff) was checked by the controller, who read the
  diff and ran the new tests instead of a scoped re-review. Cost: a mechanical miss would have reached the final
  review.
- Final fix wave. The refusals of the start routes (`BrowseError`, the 400 texts), the start places "Documents" and
  "Home" and the stderr line about the recent list come from the `.ftl` files in the language of the request (the
  fixed language for the console). Cost: ten more message ids in both files.
- Once the slot is filled, every `api/start/*` route answers 409 `{started:true}` and does nothing else, and
  `create` and `open` check `started` before `exists`. This also covers `edit <project>`, which fills the slot at
  its start. Cost: the recent list cannot be read after the start; the page does not need it then.
- Keys (Ctrl+Z, Ctrl+Y, arrows) and `step` do nothing while the start view shows, and a 409 `{started:true}` to
  `create` or `open` switches the page to the editor instead of reporting a lost connection. Cost: none.
- After a double click, an error ends the program only after Enter (`start::hold_console`), so the console window
  stays readable. A forced start never waits. The check is a pure function with a test; the Windows console itself
  is untested. Cost: one more message id.
- The browser tests also cover Done on the start page. The question for the kind of a map (`need_kind`) has no browser
  test: `init` infers the kind of every fixture map, and a map it cannot read would need a new fixture. The server
  test and the page-text test cover it.
- Drive letters on Windows are probed with `Path::is_dir`, which can stall for seconds on a disconnected network
  drive. Accepted; the cost is a slow first listing.
- The recent list removes duplicates by the literal path, so one project reached by two spellings (a link, another
  case) appears twice. Accepted.
- A bare start skips the daily update check, like `edit`. Accepted.

## Calls made after the builder check
- `Done` ends the program, on the start page and in the editor view alike, and so does Ctrl+C. The editor finishes
  its writes and cancels a running export first, as `edit` does today. For another project the person closes the
  program and starts it again; the recent list makes that one click.
- The courses filter works by extension only (`.ppen`, `.xml`); `init` rejects a file that is no IOF XML 3.0 with its
  usual message.
- The documents folder is `dirs::document_dir()`, else the home folder, else the working folder, as in freemapper.
  `dirs` is already a dependency of the CLI crate.
- The random prefix exists before any project and covers `api/start/*`.

## Consequences
- A double click on Windows leads to a map, a project and the editor without a command line. The same server and
  page serve `edit` and the start, so the editor tests keep covering both.
- Nobody has tried the Windows double click by hand. The Windows build compiles the start and tests the pure
  function that detects a double click; the first person with a Windows machine confirms the rest.
- The bare `freemapper-print` typed in a Windows terminal starts the page too, as in freemapper. The console line
  says what happens and Ctrl+C ends it.
- `FREEMAPPER_PRINT_FORCE_START` is a second way to start a server without arguments; it needs an explicit
  environment variable, so an agent or script does not meet it by accident.
