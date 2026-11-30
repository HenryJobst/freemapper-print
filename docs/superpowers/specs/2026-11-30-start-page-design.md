# Start without arguments: a start page in the browser, design

Date: 2026-11-30
Status: Draft for approval
Issue: #23

## Intent

A course setter on Windows double-clicks `freemapper-print.exe`. Today that prints the help in a console window that
closes at once. freemapper opens its selection page instead (`select`, area page). freemapper-print does the same
with a start page: choose a map, optionally the courses, a folder; the program creates the project like `init` and
opens the editor. A person who has worked before sees the last projects and reopens one with a click.

## Goals

1. On Windows, a start without arguments on a console (stdin and stdout are terminals) opens the start page. The
   test is the one freemapper uses (`opened_by_double_click(windows, arg_count, stdin_tty, stdout_tty)`), with a
   test that pins the four cases.
2. The start page offers three things: create a project (map `.omap`, optional courses `.ppen` or IOF XML `.xml`,
   folder), open a project (`freemapper-print.toml`), and the list of recent projects.
3. Creating a project does what `ops::init::init` does for the same inputs (same file, same notes, same errors),
   then shows the editor of that project.
4. Choosing files and folders works in the page itself: a file browser served by the program (decided with the
   person; no native dialog, no new dependency).
5. German and English texts, like the editor (`editor-*` messages, core ADR 0030 page rules).
6. Manual (de, en), `AGENTS.md`, both READMEs and both changelogs say what a start without arguments does on each
   system.

## Non-goals

- macOS and Linux: a start without arguments keeps showing the help (`arg_required_else_help`), so scripts and
  agents never start a server by accident. A `start` command or a flag is not added now.
- A start page for MCP or CLI use; they stay as they are.
- Choosing the layouts, the title or the kind on the start page: they come from `init`'s defaults; the editor
  changes them afterwards. (`--kind` is asked only when `init` cannot tell it; see Behaviour.)
- Copying or moving the map. The project refers to it as `init` does.

## Anti-goals

- A server started by an agent or a script.
- A path list of the person's disk leaving the machine: the server listens on 127.0.0.1 only and every request
  carries the random prefix of the suite server (as the editor's).
- Recent projects that hold anything but paths.

## Decisions

- **Entry:** `main` checks the bare start before it parses arguments, as freemapper does, prints one line with the
  address on the console (the console window is all the person sees besides the browser) and runs the start server
  until the page says `done` or Ctrl+C. The console stays open while the program runs.
- **One server, no port change:** the start server is the editor server with no project yet. The page calls
  `api/start/*` first; once a project is created or opened, the editor routes serve that project and the page
  switches to the editor view. The mechanism (a project slot in `Api`, an `Arc<RwLock<Option<...>>>`, or a second
  router nested behind the first) is left to the builder; the requirement is that the address stays the same, one
  start serves one project, and `Done` ends the program, as in freemapper.
- **File browser:** `GET api/start/browse?dir=<absolute path>&kinds=omap|courses|folder` returns the folders of
  `dir` and the files of the wanted kinds (`.omap`; `.ppen` and `.xml`; folders only), sorted, with the parent path
  and, when `dir` is empty, the start places: the documents folder, the home folder and, on Windows, the drive
  letters. Hidden entries are left out. A folder that cannot be read answers with a message the page shows; it does
  not fail the page. Links are listed as what they point to and never followed outside the browse call.
- **Create:** `POST api/start/create` with `{map, courses?, folder, kind?}` calls `ops::init::init` with
  `title: None`. The default folder is `<documents>/freemapper/<map name>-<date>` (the folder freemapper uses for its `karte-<date>`, so both programs keep their projects together) (then `-2`, `-3` if it
  exists), shown in the page and editable. A folder that holds a `freemapper-print.toml` is not overwritten: the
  answer says so and the page offers to open it. Errors of `init` come back as the same one-sentence message the CLI
  prints. When the map kind cannot be told (`OpError::KindUnknown`) the page asks for it with the three kinds and
  repeats the call with `kind`.
- **Open:** `POST api/start/open` with `{project}` (a `freemapper-print.toml` or its folder) checks that the file
  loads (the same load as `edit`) and switches to the editor.
- **Recent projects:** `recent.json` in `dirs::config_dir()/freemapper-print/` (the folder the update code already
  uses), a list of absolute project-file paths, newest first, at most 10, written when a project is created or
  opened, written atomically (temp file and rename), read leniently: a missing or broken file is an empty list and
  is never an error. The page shows the entries whose file still exists, with the folder name and the path. A
  write that fails is ignored with a line on stderr.
- **Nothing else is stored.** No title, no map content, no personal data.

## Approaches considered

1. **Browser-side file browser served by the program (chosen).** No dependency, the same on every system, testable
   with the Chrome test (`scripts/e2e.sh`). Looks plainer than a Windows dialog.
2. **Native file dialog (`rfd` or similar).** Familiar, but a new dependency, not testable in the browser test,
   and Windows-only value here.
3. **Typing or pasting a path.** Least work; unfriendly for a double-click start.

A second server on another port after creating the project was considered and dropped: the person sees the address
change and the start page and the editor cannot share a page state.

## Behaviour to test

- The four cases of the double-click test (Windows only; the others keep the help).
- `browse`: lists folders and the wanted kinds, hides hidden entries, parent, start places, an unreadable folder, a
  path that is no folder, a relative path (refused).
- `create`: the same result as `init` for the same inputs (compare the file); an existing project file is refused
  and offered; `KindUnknown` asks for the kind; a course file is applied; an error writes nothing.
- `recent`: written on create and open, newest first, no duplicates, cap of 10, broken file read as empty, deleted
  projects not shown.
- The page (Chrome test): start page appears without a project, creating a project from the fixtures reaches the
  editor, the recent list reopens it, `Done` ends the program.
- Existing `edit <project>` keeps working unchanged (its tests stay green).

## What is left to the builder

The exact layout of the start page (it follows the suite page rules and the editor's styles), the names of
messages and routes beyond those above, how `Done` closes the editor view, and how the Windows drive letters are
listed.

## Risks

- The `windows && tty` test also fires for a bare `freemapper-print` typed in a Windows terminal. That is the
  decision (freemapper does the same); the console line says what happens and Ctrl+C ends it.
- The program cannot be tested on Windows here; the double-click test is a pure function and the CI runs the
  Windows build. The person tries it once on a real Windows machine (the user has none, see memory): the check is
  left to the Windows CI job and to whoever has the machine.

## Calls made after the builder check

- **Exit (as in freemapper):** `Done` ends the program, on the start page and in the editor view alike, and so
  does Ctrl+C. The editor finishes its writes and cancels a running export first, as `edit` does today. A person who
  wants another project closes the program and starts it again; the recent list makes that one click. The editor page becomes
  two views of one page (start, editor); how much of `app.js` that touches is for the plan to find out first.
- **Courses filter:** by extension only (`.ppen`, `.xml`); `init` rejects a file that is no IOF XML 3.0 with its
  usual message.
- **Documents folder:** `dirs::document_dir()`, else the home folder, else the working folder, as freemapper does.
  `dirs` is already a dependency of the CLI crate.
- **Date:** local date, `YYYY-MM-DD`, as freemapper's `karte-<date>`.
- **Prefix:** the random prefix exists before any project and covers `api/start/*`.
- **`init` writes nothing on an error:** it is documented so (the course file is read before anything is created);
  the plan adds a test for the start page's `create` that pins it.
