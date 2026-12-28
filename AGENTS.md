# freemapper-print for AI agents

This file tells an AI agent how to install freemapper-print and how to use it for a person who wants a finished
orienteering map on paper. It ships in every release archive next to the program. People read
[README.en.md](README.en.md) (English) or [README.md](README.md) (German); the [user manual](docs/manual/en.md)
has the details. The suite website is <https://freemapper.de/en/>.

freemapper-print turns a finished OpenOrienteering Mapper map (`.omap`) or OCAD map (`.ocd`) and, if there are any, the courses from
Purple Pen (`.ppen`) or from any program that writes IOF XML 3.0 into exact-scale vector PDFs: 1 mm on paper is the
exact map distance at the print scale. One project file per event, `freemapper-print.toml`, holds the layouts
(paper, frame, passe-partout), the sheet elements (title block, texts, logos, scale check bar, credit line), the
mask variants for window and corridor orienteering and the assignment of each course to a layout. It also puts
the course overprint on the map, one sheet per course (one per part for a course with map exchanges), with the control
description from Purple Pen files. Per
course the description can go where the layout puts it, to a fixed spot, or to a free spot the program finds.

Tell the person before you start:

- It prints finished maps. It does not draw a map, and it does not design courses; for the first use freemapper
  and Purple Pen. It reads `.omap` maps and OCAD files (`.ocd`, OCAD 12 or later;
  older ones are refused). An `.ocd` map is read by symbol number against the built-in sets (ISSprOM 2019, school map
  2019; the numbers in the file choose the set, not the map kind), so a symbol the sets do not know is left out and
  `check` names it. Say so before you start, and tell the person what is left out once `check` has run. Maps with their
  own symbol numbers print few objects. A forest map drawn to ISOM is matched against the same sets and prints with
  sprint symbols, and forest symbols are missing; `check` warns (`ocd_forest_symbols`) when the map kind is `forest`.
  For both, the way out is to save the map as `.omap` in OpenOrienteering Mapper. An `.ocd` has no paper frames.
- Map kinds are `sprint`, `schoolyard` and `forest`. A print scale larger than the map scale enlarges the symbols
  as the standard prescribes. A scale that is not standard for the kind (a reduction) prints with a warning and
  is for training only.
- A course with forks and loops (Purple Pen variations) prints only the variations someone chooses, one sheet and
  one PDF per variation, named `<course> <code>`. Without a choice it is left out with a note that gives the
  number of variations and, up to 50, their codes. A course with alternative controls at one stop (IOF XML) is
  left out with a note.
- A Purple Pen course with map exchanges or map flips prints in parts, one sheet per part, so that runners do not see a
  later part early. After an exchange the next part is a PDF of its own; a flip gives one PDF with front and back. The
  print areas set in Purple Pen are not read.
- There is no automatic corridor for corridor orienteering, because no rule says where it runs. The person or
  you supply the line.
- The PDF is only exact if it is printed at actual size (100 %, no "fit to page").

## Install

freemapper-print is one executable without an installer and without dependencies. Do not build it from source
unless the user asks; the release archives are ready to run.

1. Find the newest version: `https://api.github.com/repos/HenryJobst/freemapper-print/releases/latest` returns
   JSON with `tag_name`, for example `v0.23.0`. The release page is
   <https://github.com/HenryJobst/freemapper-print/releases/latest>.
2. Pick the archive for the system. The name is `freemapper-print-<tag>-<platform>` plus the extension:

   | System (`uname -s` / `uname -m`) | Platform | Archive |
   |---|---|---|
   | macOS, `arm64` (Apple chip) | `macos-arm64` | `.tar.gz` |
   | macOS, `x86_64` (Intel) | `macos-x86_64` | `.tar.gz` |
   | Linux, `x86_64` | `linux-x86_64` | `.tar.gz` |
   | Linux, `aarch64` | `linux-arm64` | `.tar.gz` |
   | Windows, x64 | `windows-x86_64` | `.zip` |

   Each archive has a `<archive>.sha256` next to it. The Linux builds are static (musl) and run on any
   distribution.
3. Download, check and unpack. macOS and Linux, for example in `~/Applications` or `~/opt`:

   ```sh
   tag=v0.23.0; platform=macos-arm64
   base="https://github.com/HenryJobst/freemapper-print/releases/download/$tag"
   curl -fLO "$base/freemapper-print-$tag-$platform.tar.gz"
   curl -fLO "$base/freemapper-print-$tag-$platform.tar.gz.sha256"
   shasum -a 256 -c "freemapper-print-$tag-$platform.tar.gz.sha256"   # Linux: sha256sum -c
   tar -xzf "freemapper-print-$tag-$platform.tar.gz"
   ```

   Windows (PowerShell):

   ```powershell
   $tag = "v0.23.0"; $name = "freemapper-print-$tag-windows-x86_64.zip"
   $base = "https://github.com/HenryJobst/freemapper-print/releases/download/$tag"
   Invoke-WebRequest "$base/$name" -OutFile $name
   Invoke-WebRequest "$base/$name.sha256" -OutFile "$name.sha256"
   (Get-FileHash $name -Algorithm SHA256).Hash.ToLower()   # compare with the first word of the .sha256 file
   Unblock-File $name
   Expand-Archive $name -DestinationPath .
   ```

4. The archive unpacks to a folder `freemapper-print-<tag>-<platform>/` with `freemapper-print` (Windows:
   `freemapper-print.exe`), the READMEs, `LICENSE`, `FONT-LICENSE.txt`, `THIRD_PARTY.md`, this file and
   `docs/manual/`. The program is not signed:
   - macOS refuses to start it until the quarantine flag is gone:
     `xattr -d com.apple.quarantine freemapper-print-<tag>-<platform>/freemapper-print`. Tell the user you did
     this and why.
   - Linux: `chmod +x freemapper-print` if the executable bit got lost.
   - Windows may show "Windows protected your PC" on the first start. `Unblock-File $name` before
     `Expand-Archive` avoids it; otherwise the user confirms with *More info* > *Run anyway*.
5. Check: `<folder>/freemapper-print --version` prints `freemapper-print <version>`.

Remember the absolute path of the executable; the MCP registration needs it. Project files stay valid.

From 0.8.0 on (0.7.0 and earlier have no `update` command), you update an installed release build with
`freemapper-print update` instead of unpacking a newer archive: it checks the signature, replaces the program at the
same path (so the registration keeps working) and keeps the old version as `freemapper-print.previous` (on Windows
`freemapper-print.previous.exe`). Until then, unpack the new archive. Ask the person first, then add `--yes` (without a terminal it refuses to install
otherwise). `update --check` only looks and exits 10 when a newer version exists. `update --rollback` goes back one
version. A build from source, or a release built without the signing key, cannot update itself; `update` says so
and names the release page. If the program folder is not writable, `update` names it and changes nothing; then
unpack the new archive there by hand, and point the registration at a new path only if it changed.

Do not add the user's e-mail address, name or other personal data to any request, file name, project title or
setting. The program contacts GitHub only for the update check and for `update` itself, which downloads the new
program. The check runs at most once a day. Its request names the program, its version and the repository, and
sends no data about the person or the project. `freemapper-print update --mode off` or
`FREEMAPPER_PRINT_UPDATE=off` stops the check. Apart from that the program makes no network requests.

## Use it from the command line (preferred)

If you can run commands (Claude Code, Codex), use the command line. One command does one blocking job and
prints the result; with MCP every tool call is another turn that re-reads the whole conversation, which costs
tokens. For `check` and `export` read `--json` (below) instead of parsing the text; pass `--lang en` for the
commands that have no `--json`.

Do not repeat the switches from memory: `freemapper-print --help` lists the commands and
`freemapper-print <command> --help` the switches, in the language of `--lang`.

```sh
freemapper-print init <folder> --map /path/to/map.omap --courses /path/to/courses.ppen --title "Training"
freemapper-print check <folder>
freemapper-print export <folder> --out-dir /path/to/pdfs
```

| Command | Purpose |
|---|---|
| `render <map> --out <file.pdf>` | The map alone as one PDF. `--scale`, `--paper a6\|a5\|a4\|a3\|a2`, `--orientation auto\|portrait\|landscape`, `--kind`, `--show-sheet-objects`, `--view` (training view: `no-paths`, `brown-only`, `no-north-lines`, `no:<code>,…`, `only:<code>,…`; repeat to combine). |
| `init <folder> --map <file>` | Creates the project file. `--title`, `--kind sprint\|schoolyard\|forest`, `--courses <.ppen or .xml>`. |
| `init <folder> --update` | Takes what is new in the project's course file into an existing project: a layout per print scale that no course layout (`crop = true`) has, an assignment per course without one; nothing else changes, and an assigned course whose scale changed stays (delete its assignment in the file, run it again). `--courses` only if the project has no course file (a different file is refused, exit 2), `--dry-run`. The report goes to stdout; it also lists stale entries and removes none. `--map`, `--title`, `--kind` are refused. |
| `check <project>` | Draws every layout or course without writing a file and lists the notes. `--json` prints the result as one JSON document (below). |
| `export <project>` | One PDF per layout, or per course with a course file. `--layout <id>`, `--course <name>` (repeatable; `"<course> <code>"` is one variation of a course with forks or loops, `"<course>-<n>"` one part of a course with map exchanges), `--variant <code>` (repeatable, with exactly one `--course`: only these variations of that course, instead of the project's choice), `--single-file`, `--view <view>` (as for `render`; the PDFs then go to `out/<view>` unless you give `--out-dir`), `--out-dir <dir>` (default: `out` next to the project file, created if missing), `--json` (the files and notes as one JSON document, below). |
| `masks window <project> --course <name>` | For a course that prints in parts, name one part. `--controls`, `--radius`, `--radius-for CODE=MM`, `--gap`, `--no-start`, `--no-finish`, `--id`, `--assign`. Windows never overlap: `--gap` mm on paper (default 3) stay between two, and windows too close for that get a smaller radius, down to 5 mm. |
| `masks corridor <project> --points "x,y;x,y"` | `--width`, `--id`, `--course` (a course or a part), `--assign`. |
| `frames <project>` | Adds a layout for each paper frame of the map (`templates/paper-frame.omap`, A6 to A2) that no layout prints yet; `init` does it for a new project. `--dry-run` only reports. It never changes a layout. |
| `numbers accept <project> --course <name> --control <code> --layout-wide\|--sheet` | With `--direction` and `--gap`, or the proposal of `check`. For a course that prints in parts, name one part. |
| `descriptions <project>` | Lists per course its placement row, where the control description box went, its cell size and its notes. `--course` for one course with all its parts, or for one part. A project folder named `list`, `set` or `accept` needs `./` in front. |
| `descriptions set <project> --course <name>` | Writes the `[[description_placements]]` row of the course or part: `--at auto\|CORNER[:X,Y][:page\|:frame]`, `--fallback warn\|omit\|back`, `--cell-mm` (4 to 10), `--columns` (1 to 4), `--dry-run`. Keys left out keep their value. |
| `descriptions accept <project> --course <name>` | Turns the spot `auto` found into a fixed position at the nearest page corner, with the cell size used. `--dry-run`. Exits 2 when there is nothing to accept (no row, a fixed row, no free spot), like `numbers accept` without a proposal. For a course that prints in parts, name one part. |
| `edit <project>` | The browser editor, for people. `--port <n>`, `--no-browser`. |
| `update` | From 0.8.0 on: installs the newest signed release over this program. `--check` (exit 10 when a newer version exists), `--yes`, `--version <X.Y.Z>`, `--rollback`, `--mode notify\|install\|off`. |
| `mcp` | The MCP server. |

`<project>` is `freemapper-print.toml` or the folder that holds it. Most commands write their result and notes lines
to stderr, `check` and `export` included. Stdout holds the list of `descriptions`, the report of `init --update` and
the JSON document of `check --json` and `export --json`; errors go to stderr. Exit codes: 0 on success; 1 when a file cannot be loaded, drawn or written, when `check` finds notes
(notes marked Info do not count) or when `init` finds an existing project file; 2 when the command line is wrong,
for example an unknown layout, course, control or variation code, or a course with forks or loops and no variation
chosen; 10 when `update --check` finds a newer version. `export` exits 0 when every PDF is written, even with notes,
and 1 without writing anything when the project file chooses a variation that cannot print (a note of severity
`error`).

After `init`, `check`, `export` and `render` the program may print one line on stderr that a newer version exists. Pass
it on to the person in your own words and ask before you run `update --yes`; do not update on your own. In mode `install` the person has asked for updates
in advance: after a command that exits 0 the program installs by itself, and the progress and result lines go to
stdout, or to stderr when the command ran with `--json`. A program that calls freemapper-print sets
`FREEMAPPER_PRINT_UPDATE=off`, because in mode `install` the program replaces itself after a successful export.

`edit` starts a local server and a page in a browser for a person who wants to see the sheet and move things with
the mouse. It blocks until the person clicks Done or presses Ctrl+C and needs someone at the browser, so an agent
does not use it; an agent does the same work with the commands above or the MCP tools. The editor writes the same
project file through the same functions.

### Read `--json`, not the text

A program or an agent that reads the result of `check` or `export` uses `--json`: stdout then holds one JSON
document and nothing else. The text is translated and may change; the fields do not. The document is the result of
the MCP tools `check_project` and `export_project` with a top-level `version` and without the cap of 200 entries.
`version` is 1 and rises only on an incompatible change (a removed or renamed field, a changed meaning); added
fields do not raise it, so ignore fields you do not know. Read the codes (`kind`, `severity`) and numbers and show
`message` to the person. Exit codes stay as without `--json`: `check` exits 1 when `needs_attention` is true. On an
error stdout is empty and the message is text on stderr, so read stdout only after exit code 0 (for `check` also 1).
`check` exits 1 when `needs_attention` is true and then prints the document; exit 1 with an empty stdout is an error.
`paper` is left out for a layout with its own `page_mm`; `print.page_mm` (`[width, height]` in mm) is the real size.
`out_dir` and the file paths are absolute. For an `.ocd` map, `check --json` has the list `map_file` (notes about the
import; left out when empty) and `export --json` puts the same notes first in `notes`. The kinds are
`ocd_symbol_unmapped`, `ocd_mostly_unmapped`, `ocd_object_unsupported`, `ocd_objects_cut` and `ocd_forest_symbols` (warnings),
`ocd_template_ignored`, `ocd_hidden_ignored` and `ocd_sheet_objects_ignored` (info). A warning there sets
`needs_attention`. The field is additive, so `version` stays 1. A course that is left out of the print comes as a note of kind
`course_variations` (forks or loops, no variation chosen), `course_variations_unreadable` (forks or loops the
program cannot read) or `course_alternative_controls` in `course_file` (`check`) or `notes` (`export`), with the
course in `course`. A printed variation is a course of its own named `<course> <code>`. `check --json` has
`variations`: per course with forks or loops its `course`, `count`, `count_saturated` (true when there are too many
to count), `first_codes` (at most ten) and `chosen` (the codes that print). The notes about choosing have kinds
starting with `variation_`; `variation_unknown`, `variation_too_many`, `variation_too_many_in_all` and
`variation_name_taken` are errors that stop `export`. `stale_variation_row` means a row of the project file names a
variation and has no effect. `course_appearance` (info) names how the appearance settings of a Purple Pen file
(circle size, line width, numbers, centre dot, purple) differ from the standard; the sheets follow the file unless the
project file has `course_appearance = "standard"` under `[sources]`; then `course_appearance_unused` (info) names
the settings left aside. `course_appearance_range` and
`course_appearance_unread` are warnings that a setting does not apply. `description_texts_unread` (warning) says that
the description texts of the course file cannot be read, so the boxes show symbols only; `description_text_language`
(info) names symbols whose own texts exist only in another language than the sheet's. Texts from a Purple Pen file have
their `$(...)` placeholders filled per sheet: `course_text_placeholder_unknown` (warning) names one Purple Pen does not
have, which prints as written; `course_text_value_unknown` (info) one the file has no value for, which prints empty;
`course_text_relay` (info) says that `$(RelayTeam)` or `$(RelayLeg)` print as dashes. The sheet and the file of a part
have `base_course` and `part`, and front and back of one PDF have `page` (see "Map exchanges and flips"). The manual (chapters 5 and 8) lists
every field and every `kind`.

### Forks and loops

A Purple Pen course with forks or loops has variations, each named `<course> <code>` by the letters of its
branches in running order (`Gabel A`, `Schleife CAB`). Codes are case-sensitive. Only chosen variations print, and
there are three ways to choose:

- `variations = ["A", "B"]` on the course's `[[assignments]]` row in the project file (edit the file; over MCP,
  `set_variations`);
- a team table: `assignments = "teams.xml"` under `[sources]`, the IOF XML 3.0 relay export of Purple Pen; every
  variation a team runs counts as chosen, added to the row's codes;
- `export --course "Gabel" --variant B --variant A` (exactly one `--course`; replaces the row and the team table
  for this export), or `export --course "Gabel A"` for one variation. Over MCP: `export_project` with `variants`
  and one entry in `courses`.

Get the codes from the note of an unchosen course, from the `check` line of the course, from `check --json`
`variations` or from `variation_courses` of `list_courses`; do not guess them. A variation has no rows of its own:
the course's layout, mask, description placement and number corrections apply to every variation, and commands
given a variation name (`numbers accept`, `descriptions set`/`accept`, `masks window --assign`) write the course's
row. `masks window --course "Gabel A" --assign` builds windows around variation A and gives them to every variation
of `Gabel`; run `check` for controls of other variations under the mask. These commands also take a variation the
project file does not choose. `numbers accept`, `masks window` and `descriptions accept` refuse the course name
itself (exit 2, the message names its first codes); `descriptions --course Gabel` lists the chosen variations. Never
write a row for a variation (`course = "Gabel A"`): it has no effect, and `check` warns. A code in `variations` that
the course lacks stops `export` with exit 1, even when `--course` selects another course. At most 500 variations of
one course and 2000 over all courses print in one run. A team-table code the course lacks
is a warning; the export goes on. The manual, chapter 8 "Forks and loops", has the details.

### Map exchanges and flips

A Purple Pen course with map exchanges or map flips prints in parts, named `<course>-<n>` from 1 (`Wechsel-1`,
`Gabel A-2` for a variation). Nothing has to be chosen. The note `course_parts` (info) lists the parts and files:

- an exchange starts a new sheet of paper: `Wechsel-1.pdf`, `Wechsel-2.pdf`;
- a flip makes two parts front and back of one PDF: `Wende.pdf` with two pages, or `Dreifach-2+3.pdf` when the course has
  other parts. In `files` each side is an entry with the same `path` and `bytes` and with `page` 1 or 2;
- a part whose name another course has gets " (2)" in its file name.

`split = false` on the course's `[[assignments]]` row prints the whole course on one sheet. Suggest it only when the
person wants that, because runners then see the whole course from the start.

`--course X` means all parts and `--course "X-2"` one part. `--variant` takes whole codes; for one part of a variation
use `--course "Gabel A-2"`. `--variant` beside a part or a variation (`--course "Gabel A" --variant B`, over MCP
`variants`) is an error, exit 2: name the course with forks or loops, or leave out `--variant`. `masks window`,
`numbers accept` and `descriptions accept` refuse a course that prints in parts (exit 2, the message names its parts);
`descriptions set` and `masks corridor` take both. A command given a part writes a row for that part.

Rows for one part in the project file: `course` is the whole course (`"Wechsel"`, or `"Gabel"` for part n of every
variation, never `"Wechsel-2"`), with `part = 2` beside it, in `[[assignments]]`, `[[numbers]]` or
`[[description_placements]]`. Such a row replaces the course's row for this part; keys are not combined. Only the mask
stays the course's until the row has `mask` or `no_mask = true`. `split` and `variations` belong on the course's row.

A real course named `Wechsel-2` wins over part 2 of `Wechsel` in every command. Export that part with
`--course Wechsel`, and write its rows by hand; the note `number_conflict` then gives the `[[numbers]]` row instead of a
command. An export of selected courses has the note `course_parts` for those only, with the files it writes.

In JSON `course` is the printed name, `base_course` the course whose rows apply and `part` the number. Warnings:
`part_flip_page_differs` (front and back have different page sizes or orientations), `part_flip_third_side` (a second
flip in a row, so a new sheet begins), `part_back_taken` (the description cannot go on the back, `warn` applies),
`part_mask_uncovers` (the mask shows the map at controls that only other parts visit; make a mask for the part),
`parts_too_many` (over 50 parts of a course or 2000 in one run; the course prints whole) and `stale_part_row` (a row for
a part that does not exist). The manual, chapter 8 "Map exchanges and map flips", has the details.

### What the command line does not cover

The MCP tools `project_info`, `list_courses`, `set_layout`, `set_element`, `assign_mask` and `set_variations` have
no command. Over
the command line you do their work in the project file `freemapper-print.toml`, which is plain text with
comments: read it for the layouts, elements, masks and assignments; edit it for layout, element and assignment
changes. [The manual](docs/manual/en.md) (chapters 5 to 8) lists every key. Edit with care, keep the comments,
and run `check` afterwards: it loads the file again and names the line of a mistake. Courses and their
controls are listed by `check` and `export`, or read them from the course file.

### Workflow

1. Ask for the map file (`.omap` or `.ocd`) and, if there is one, the course file. Both must be on the computer; you
   need their absolute paths.
2. New event: `init` with `--map` and `--courses`. Existing project: read `freemapper-print.toml`. The course file has a new course, also at a new scale: `init --update`, then `check`.
3. `check`. Read every note to the person in plain words; do not paste the list. Warnings about a number that
   sits badly, a control under a mask or a map that does not fit the courses are worth a decision. Do not
   export yet if `check` exits 1, unless the person says so. An `.ocd` map is the exception to
   how you read the exit code: `init` prints no import notes, so `check` is where they appear, and it exits 1 for
   a warning there (an unmapped symbol is common) even when every sheet is clean. Read the import notes, tell the
   person which symbols or objects are left out, and export once they accept that. `export` itself exits 0.
4. Adjust: `masks window`, `masks corridor` (with `--assign`), `numbers accept`, `descriptions set`, or edit the
   project file for layouts, elements, rows for single parts and the `variations` of a course with forks or loops (ask
   the person which codes). Run `check` again.
5. `export` into a folder the person names (it must exist). Tell them where the PDFs are.

An export of many courses can take a while. A command that runs longer than your default command timeout needs
a longer timeout, or run it in the background and wait for it to end.

## Use it through MCP

For assistants that cannot run commands (Claude Desktop, for example), `freemapper-print mcp` is an MCP server on
stdin/stdout. Register it once with the absolute path:

```sh
claude mcp add freemapper-print -- /absolute/path/to/freemapper-print mcp          # Claude Code
```

```toml
# Codex: ~/.codex/config.toml
[mcp_servers.freemapper-print]
command = "/absolute/path/to/freemapper-print"
args = ["mcp"]
```

```json
{ "mcpServers": { "freemapper-print": { "command": "/absolute/path/to/freemapper-print", "args": ["mcp"] } } }
```

`--lang de|en` sets the language of the texts the tools return (default: `FREEMAPPER_LANG`, then `LC_ALL`,
`LC_MESSAGES`, `LANG`). Every tool also takes an optional `lang` argument.

### Tools

Every tool takes `project`, the absolute path of `freemapper-print.toml` or of the folder that holds it (except
`init_project`, which takes `folder`, and `check_update` and `install_update`, which take neither). All tools also take the optional `lang`. Lists are capped at 200 entries;
the `more_*` fields count the rest.

| Tool | Parameters (besides `project`, `lang`) | What it does |
|---|---|---|
| `project_info` | none | Title, map kind and scale, the map and course file, layouts with their elements, courses with layout and masks (printed variations included; a course that prints in parts comes as its parts, with `base_course` and `part`), mask variants, assignments, and `variation_courses` (as in `list_courses`). |
| `check_project` | none | Draws every sheet in memory and returns the notes (`kind`, `severity` `info`/`warning`/`error`, `course`, `message`) and `needs_attention`. A course with a `[[description_placements]]` row also gets `description`: `rect_mm` (`x`, `y`, `width`, `height`, mm from the top left of the page), `cell_mm`, `auto`, and `fallback` (true when `warn` placed it). `variations` lists the courses with forks or loops with `course`, `count`, `count_saturated`, `first_codes` and `chosen`; `more_variations` counts the rest. The sheet of a part has `base_course` and `part`. For an `.ocd` map `map_file` lists the import notes (kind, severity, message), and a warning there sets `needs_attention`. |
| `list_courses` | none | The courses that print, in file order, with number of controls, layout and masks; a printed variation is one of them. A course that prints in parts comes as its parts, each with `base_course`, `part` and `controls`, the number of controls on its own sheet; the control where the map is exchanged is on both, so do not add them up. `variation_courses` lists each course with forks or loops: `course`, `count` (number of variations), `first_codes` (at most ten) and `chosen` (the codes that print; empty means it does not print). `more_variation_courses` counts past 200. |
| `init_project` | `folder`, `map`; optional `courses`, `kind` (`sprint`, `schoolyard`, `forest`), `title` | Writes a new `freemapper-print.toml`. Refuses a folder that has one. With a course file: one layout per print scale and an assignment per course. |
| `update_project` | optional `courses`, `dry_run` | Like `init --update`: adds a layout per print scale that no course layout (`crop = true`) has and an assignment per course that the project lacks, from `[sources] courses`; changes nothing else and removes nothing, and an assigned course whose scale changed stays. `courses` only for a project without a course file; a different file is refused. Returns the added layouts and assignments (`course`, `layout`), `present`, the stale entries, `sources_added` and `messages`; lists are capped at 200, `more_*` count the rest. `dry_run` writes nothing. |
| `masks_window` | `course`; optional `controls`, `radius`, `radius_for`, `gap`, `no_start`, `no_finish`, `id`, `assign` | Round windows around the controls of a course or part (for a course that prints in parts, name one part). `controls`: codes `"31,32"` or places `"2-5"`. `radius` in mm on paper (1 to 100, default 15), `radius_for`: `["35=20"]`. `gap` in mm on paper between the edges of two windows (1 to 100, default 3); `reduced` in the result lists the windows that got smaller to keep it. Two controls too close even for 5 mm windows are refused with a message that says what to leave out. |
| `masks_corridor` | `points` (`"x,y;x,y;…"`, map mm, y up, at least 2); optional `width` (mm on paper, 1 to 100, default 10), `course`, `id`, `assign` | A corridor along a line. `course` (a course or a part) gives the print scale for the width; `assign` needs it. |
| `assign_mask` | `course`; optional `mask`, `layout` | Sets the mask a course prints with (a `[[masks]]` id or `whiteout-<n>`); without `mask` the course prints without one. For a part it writes the row of the part, and without `mask` that row gets `no_mask = true`. |
| `set_variations` | `course`; optional `codes`, `layout` | Writes `variations = [codes]` on the assignment of a course with forks or loops: the variations that print, in order, checked against the course file (case-sensitive, at most 500). The row keeps its mask; an empty list takes the choice back. Takes whole courses and whole codes only; all parts of a chosen variation print. The team table still adds its codes. |
| `numbers_accept` | `course`, `control`, `scope` (`sheet` or `layout_wide`); optional `direction` (degrees, 0 = east, counter-clockwise) with `gap` (mm on paper, above 0 up to 10) | Fixes where a control number is printed. For a course that prints in parts, name one part; `sheet` then writes a row for that part. Without `direction` and `gap` it takes the proposal of `check_project`. |
| `list_descriptions` | optional `course` | What `descriptions` lists: per course or part its `row` (`null` when the layout's element places the box), `placed` (as `check_project`'s `description`, or `null`) and the notes about the box, plus the CLI lines in `messages`. |
| `set_description_placement` | `course`; optional `at` (`"auto"`, `{to, corner, offset_mm}` or the `--at` text `CORNER[:X,Y][:page\|:frame]`), `fallback` (`warn`, `omit`, `back`), `cell_mm` (4 to 10), `columns` (1 to 4), `accept`, `dry_run` | Where the control description of a course or part goes, as `descriptions set` and `descriptions accept` (`accept` needs one part of a course that prints in parts). `auto` searches a free spot; `fallback` says what happens when there is none (print anyway and warn, leave it out, or print it on a back page). `accept: true` alone pins the spot `auto` found. Keys left out keep their value. `dry_run` checks everything and writes nothing. |
| `add_frame_layouts` | optional `dry_run` | Like the `frames` command: adds a layout per paper frame that no layout prints yet, never changes one. |
| `set_layout` | `id`; optional `paper` (`A6`, `A5`, `A4`, `A3`, `A2`), `page_mm` (`[width, height]` in portrait, 10 to 5080 mm each, instead of `paper`; `null` goes back), `orientation` (`auto`, `portrait`, `landscape`), `print_scale`, `margin_mm`, `border_mm`, `centre_map_mm`, `north_lines` (`auto`, `never`), `crop`, `hide_parts`, `view` (training view words, as for `--view`; `[]` prints the whole map), `hide_shared` | Adds a layout or changes the one with this id; keys left out keep their value. |
| `set_element` | `id`, `kind`, `anchor`; optional `layout`, `lines`, `size_pt`, `file`, `width_mm`, `cell_mm`, `content`, `columns`, `box_white` | Adds or replaces a sheet element. `kind`: `title_block`, `text`, `logo`, `scale_check_bar`, `credit_line`, `copyright_line`, `control_descriptions`. For the last, `content` (`course_file`, `symbols`, `text`, `symbols_and_text`) says what the box shows and `columns` (1 to 4) spreads its rows. Without `layout` it is shared by all layouts. `anchor`: `to` (`page` or `map_frame`), `corner`, `offset_mm`. |
| `check_update` | none | Whether a newer version exists, with the version numbers, the release date and the release notes. |
| `install_update` | optional `confirm` | Installs the newest release over this program. Without `confirm: true` it returns an error and installs nothing. The running server keeps the old version until the assistant restarts it; tell the person to restart it. |
| `export_project` | `out_dir`; optional `courses`, `layouts`, `single_file`, `views` (training view for this export, as `--view`), `variants` (codes of a course with forks or loops, with exactly one entry in `courses`; replace the project's choice for this export) | Writes the PDFs into `out_dir`, which must exist. Replaces PDFs of the same name. Returns files with size, notes and the reminder to print at actual size. `courses` also takes `"<course> <code>"` for one variation and `"<course>-<n>"` for one part. Front and back of a map flip are two entries in `files` with the same `path` and `page` 1 or 2. A course with forks or loops and no chosen variation, or a project file that chooses a code the course lacks, is a tool error. For an `.ocd` map the import notes come first in `notes`. |

### Workflow

The same steps as over the command line, with the tools:

1. Ask for the map file (`.omap` or `.ocd`) and, if there is one, the course file (absolute paths).
2. New event: `init_project` with `map` and `courses`. Existing project: `project_info`. The course file has a new course, also at a new scale: `update_project`, then `check_project`.
3. `check_project`. Read every note to the person in plain words; do not paste the list. Warnings about a number
   that sits badly, a control under a mask or a map that does not fit the courses are worth a decision. When
   `needs_attention` is true, do not export yet unless the person says so. For an `.ocd` map `init_project` reports no
   import notes, so `check_project` is where `map_file` shows them, and a warning there sets `needs_attention` even
   when every sheet is clean. Read them, tell the person which symbols or objects are left out, and export once they
   accept that.
4. Adjust: `set_layout`, `set_element`, `masks_window` or `masks_corridor` (with `assign`), `numbers_accept`,
   `set_description_placement`. For a course with forks or loops, ask the person which variations to print and
   write them with `set_variations`; take the codes from `list_courses` or `check_project`, do not guess them.
   Run `check_project` again after changes.
5. `export_project` into a folder the person names (it must exist). Tell them where the PDFs are. To print other
   variations for one export only, pass them as `variants` with the course as the one entry in `courses`.

Rules:

- The first tool result of a session may carry a note that a newer version exists. Pass it on to the person and ask
  before you call `install_update` with `confirm: true`; never set `confirm` without their yes. A release the update
  cannot install, or one whose signature does not verify, comes with a note that says so; do not install it some
  other way.
- Paths must be absolute. A relative path is refused with a message that says so.
- Writes are serialised in one server. A project file that is a link is not changed; give the path of the file
  the link points to. Comments the file already had stay, except in a few cases the manual lists.
- The program never replaces a mask or a number correction by itself: it adds. To change one, edit the project
  file or use a new id.
- A mask's radius or width is stored in map mm for the layout's print scale. After changing the print scale,
  delete the mask and create it again.
- Errors come back as tool errors with one sentence meant for the user. Relay it; do not retry the same call
  unchanged. The agent can cancel a long export; it stops after the sheet in hand.

## Result files

- `freemapper-print.toml`: the project file. Layouts, elements, masks, assignments, corrections. It is plain text
  with comments; the person may edit it.
- PDFs: one per layout (named after the layout id) or per course (named after the course; a course with map exchanges
  gives several, such as `X-1.pdf` and `X-2.pdf`), in `out/` next to
  the project file or in the folder you named. With `single_file`, one PDF named after the event title.
- The sheets carry a credit line that names freemapper-print and its GitHub link.

## What to tell the user

- Print the PDF at actual size (100 %). The scale check bar on the sheet lets them measure: 200 m is 50 mm at
  1:4000. A print that is scaled to fit is wrong.
- Look at the PDF before printing, and read the notes of `check_project`: a number that crowds a leg, a control
  under a mask, a map that cuts off at the frame.
- For an `.ocd` map, name the symbol numbers and object counts that `check` reports as left out, and say that
  background maps, graphics, images and OCAD's course-setting objects are not printed. A symbol is never guessed.
- Colour printing is best; the base area of sprint maps and the purple overprint rely on it.
- For window and corridor orienteering, say which controls got a window and how large it is on paper, and which
  windows came out smaller to keep the gap.
- For a course with forks or loops, say which variations got a PDF and which courses were left out because no
  variation was chosen.
- For a course with map exchanges or flips, say which PDFs belong to it and which are duplex: a PDF with front and back
  is printed double-sided, `X-1.pdf` and `X-2.pdf` are separate sheets. If the output folder holds an old `X.pdf` beside
  them, say that it still shows the whole course and ask whether to delete it (a course with a single flip keeps the name
  `X.pdf`, and the export replaces the file). A `single_file` PDF is for double-sided printing only when every sheet of
  paper in it is a front and back pair, so not after an odd number of pages, and not with the parts of a map exchange in
  it. Otherwise export separate PDFs.
- A course whose description went to a back page has a PDF of two pages. Tell them to print it double-sided if the
  description belongs on the back of the map. A description with cells under 5 mm is below the standard; say so.

## Troubleshooting

- "is a relative path; give an absolute path, because the server does not know the working folder of the agent":
  pass absolute paths.
- "exists already; init does not overwrite it": the folder has a project file. Use `project_info` instead, or
  another folder.
- "cannot tell the map kind from the file; pass --kind sprint, --kind schoolyard or --kind forest": pass `kind`.
- "OCAD file format version … is not supported": the `.ocd` is older than OCAD 12. Ask the person to save the map in
  OCAD 12 or later, or as `.omap` in OpenOrienteering Mapper.
- "None of the symbols in this OCAD file (…) is in the ISSprOM 2019 or school map 2019 set": the map uses its own
  symbol numbers. Ask the person to save it as `.omap` in OpenOrienteering Mapper. The program never guesses a symbol.
- "The OCAD file holds only graphics, images, line texts or course-setting objects", "has no map objects to print",
  "has no usable scale parameter" or "is damaged": the `.ocd` has nothing the program prints or cannot be read. Ask
  for the file again, or for an `.omap` of the map. The messages come in the language of `lang`.
- "the folder … for the PDFs does not exist; create it first": create `out_dir`.
- "not enough disk space for …": free space or choose another folder. A full disk leaves no half-written PDF.
- "a link leads out of the project folder, so nothing is written there": replace the link with a real folder.
- "the project file has a mask … already" or "prints with the mask … already": the program only adds masks. Use
  another `id` or edit the project file.
- "course … prints in parts, so name one of them": give a part, such as `X-1`. If the message says that a name means
  another course, write the row with `part = n` into the project file by hand.
- "--variant takes whole variations": give the code without the part number, or `--course "<course> <code>-<n>"`.
- "--variant needs a course with forks or loops, and … is only a part or a variation" ("variants needs …" over MCP): leave
  out the variant to export that sheet, or name the course itself.
- "the project file has a correction for control … already": `numbers_accept` only adds. Edit the file to change.
- macOS "cannot be opened" or "killed": remove the quarantine flag (install step 4).
- "This freemapper-print was built from source, or by a release without signed updates": `update` cannot install
  anything here. Tell the person to get the newest release from the releases page or to `git pull` and
  `cargo build --release --locked`.
- "cannot write to the program folder …": the program sits where the person has no write access. Unpack the new
  archive there by hand with the right permissions, or move the program to a folder they can write to.
- "the release could not be verified … nothing was installed": the signature did not verify. Tell the person and
  do not install that release another way.
- "the input is not a terminal, so freemapper-print cannot ask before installing": ask the person, then run
  `update --yes`.

## Suite

freemapper-print reads the `.omap` and the `freemapper.toml` that
[freemapper](https://github.com/HenryJobst/freemapper) writes (its [AGENTS.md](https://github.com/HenryJobst/freemapper/blob/main/AGENTS.md)
covers making the map). Of `freemapper.toml` it reads only `map_kind`, `scale_denominator`, `crs`, `provider`,
`title` and `[map_area]`. Courses come from Purple Pen or any IOF XML 3.0 program. The Android app
[freemapper-transfer](https://github.com/HenryJobst/freemapper-transfer) takes the map to a tablet for drawing in the
terrain and back; print the map that came back.

## Working on the freemapper-print code

This section is for coding agents in a clone of the repository, not for using the program.

- Build and check: `cargo build --release --locked`, `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`. The toolchain is
  pinned in `rust-toolchain.toml`. Read [`CLAUDE.md`](CLAUDE.md) first.
- The housekeeping gates: `scripts/check.sh` runs licence line, spelling, links, history, dependencies, action
  pins, ADR index and changelog pair; `scripts/check.sh doc coverage msrv` builds the workspace and checks
  rustdoc, line coverage and the MSRV. `scripts/check.sh sbom` compares `docs/sbom.cdx.json` (`sbom --fix`
  rewrites it); `architecture` keeps the library crate free of the CLI and of front-end and network crates;
  `complexity`, `hack` and `mutants` (diff against `github/main`; CI splits it into shards, `MUTANTS_SHARD=k/n`) have their own CI jobs. `tests` compares `docs/tests.json` with the
  declared `#[test]`s (`tests --fix` rewrites it) and CI holds the timed Linux test run to its `budget`. CI runs the
  same commands (ADR 0070, 0072, 0073, 0074).
- Source code and technical docs are English; terms follow [`docs/glossary.md`](docs/glossary.md). User docs are in
  German and English. German text says "Bundesland" for a state.
- Decisions are recorded in [`docs/adr/`](docs/adr/README.md); every change gets a changelog entry in
  `CHANGELOG.md` and `CHANGELOG.en.md`.
- A start without arguments: on Windows with a console it opens the start page (ADR 0083) and blocks until the
  page says Done. An agent never runs the program without a command: even in a pseudo-terminal on Windows it
  would wait for a person at the browser. On macOS and Linux a bare start prints the help. For tests,
  `FREEMAPPER_PRINT_FORCE_START=1` with no argument counts as a double click on every system: it prints the
  address and opens no browser.
- The browser tests of the editor run with `scripts/e2e.sh` (Node 22.12 or newer, Chrome; `CHROME` names another
  one; they also drive the start page through that switch). They are not part of `cargo test` or CI; run them after a change to the editor page (ADR 0082).
- Shared code comes from [freemapper-core](https://github.com/HenryJobst/freemapper-core), pinned by tag. Change a
  core crate there, not here.
