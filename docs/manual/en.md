# freemapper-print user manual

[Website](https://freemapper.de/en/) · [Deutsch](de.md) · [README](../../README.en.md)

This manual grows with the program. Chapters 2, 3 and 5 to 12 are written. In the end it should lead step by
step from the finished OOM map and the Purple Pen file to the printed sheets, without needing experience with
the command line.

Chapters:

1. What freemapper-print does
2. [Installation](#2-installation)
3. [With an AI agent](#3-with-an-ai-agent)
4. Without an agent: editor and command line
5. [Setting up an event](#5-setting-up-an-event)
6. [Layouts: paper size, scale, map frame](#6-layouts-paper-size-scale-map-frame)
7. [Title, logos and other sheet elements](#7-title-logos-and-other-sheet-elements)
8. [Courses](#8-courses)
9. [Printing at the right scale at home and in a copy shop](#9-printing-at-the-right-scale-at-home-and-in-a-copy-shop)
10. [Messages and what to do](#10-messages-and-what-to-do)
11. [Masks for window and corridor orienteering](#11-masks-for-window-and-corridor-orienteering)
12. [The editor in the browser](#12-the-editor-in-the-browser)

The program speaks German or English. It takes the language from `--lang de` or `--lang en`, else from the
environment variables `FREEMAPPER_LANG`, `LC_ALL`, `LC_MESSAGES` and `LANG`. The messages quoted in this manual
are the English ones.

## 2. Installation

Download the archive for your system from the [release page](https://github.com/HenryJobst/freemapper-print/releases/latest), unpack it and check the program with `freemapper-print --version`. The steps for each system, including the warning about an unsigned program on first start, are in the README, section "Installation". An AI agent can do them for you (chapter 3).

### Updates

A release build updates itself. One command installs the newest release in place:

```sh
freemapper-print update
```

It looks up the newest release, says what is new and asks "Install it now? [y/N]". On yes it downloads the program for your system, checks the signature and the checksum and replaces the running program at the same path, so a registration of the MCP server keeps working. Nothing unsigned or unverified is installed. If the signature does not verify, the command ends with an error and changes nothing.

| Switch | What it does |
|---|---|
| `--check` | Only checks. Exit code 10 when a newer version exists, 0 when this one is current. |
| `--yes` | Installs without asking. Needed when the input is not a terminal, for example in a script. |
| `--version <X.Y.Z>` | Installs this version instead of the newest one, also an older one. |
| `--rollback` | Goes back to the version the last update replaced. |
| `--mode notify\|install\|off` | Stores what the daily check does when it finds a newer version (default: `notify`). |

A release that was published before the update existed cannot update itself; install the first one with the update by hand once. If the newest release needs a newer updater than the one you run, `update` says so and names the version to install by hand.

#### The daily check

After `init`, `check`, `export` and `render`, and at the start of `mcp` and `edit`, the program checks once for a newer release, at most once in 24 hours. It runs alongside the command and gets 3 seconds. A slow or unreachable GitHub changes neither the output nor the exit code of your command; the attempt counts as failed and the next one comes a day later. `numbers`, `masks` and `update` do not check. The check does nothing when the environment variable `CI` is set.

What it reports depends on the mode:

- `notify` (the default): one line on standard error, "freemapper-print 1.2.3 is available (you have 1.2.2). Update with: freemapper-print update". `edit` prints it once at its start, and the MCP server hands it to the agent with its first result (chapter 3).
- `install`: installs the newer version after a command that ended with exit code 0. A `check` that finds notes ends with exit code 1 and so installs nothing. `mcp` and `edit` never install. The new version applies from the next start.
- `off`: no check and no request.

`freemapper-print update --mode off` writes the setting, and `FREEMAPPER_PRINT_UPDATE=off` (or `notify`, `install`) overrides it for as long as it is set.

#### What is sent

The check requests the update manifest `freemapper-print-update.json` and its signature `freemapper-print-update.json.minisig` from the GitHub releases, and `update` also downloads the program itself. The requests carry the fixed User-Agent `freemapper-print/<version> (+https://github.com/HenryJobst/freemapper-print)`: program, version and repository. They carry no data about you or your project, and the program has no telemetry. Apart from the check and `update`, the program makes no network requests.

#### Folders

| What | Where | Override |
|---|---|---|
| The setting `[update] mode` | `settings.toml` in `freemapper-print` in the system's configuration folder | `FREEMAPPER_PRINT_CONFIG_DIR` names the folder that holds `settings.toml` |
| The time and result of the last check | `update-check.json` in `freemapper-print` in the system's cache folder | `FREEMAPPER_PRINT_CACHE_DIR` names the folder |

Deleting `update-check.json` makes the next command check again.

#### Rollback and the folder of the program

An update keeps the replaced version next to the program as `freemapper-print.previous` (Windows: `freemapper-print.previous.exe`). `freemapper-print update --rollback` swaps the two back and prints where the version you left is kept. Another update replaces the file.

The program does not ask for administrator rights. If its folder is not writable, for example `/usr/local/bin` or `C:\Program Files`, `update` names the folder, changes nothing and ends with exit code 1. Unpack the new release there by hand, or move the program to a folder you can write to.

#### Builds from source

A program built from source, and a release built without the signing key, cannot update itself. `update` says so, names the [release page](https://github.com/HenryJobst/freemapper-print/releases/latest) and the way to update a clone (`git pull`, then `cargo build --release --locked`) and ends with exit code 0. The daily check stays silent in such a build. `--mode` works anyway, since it only writes the setting.

## 3. With an AI agent

freemapper-print comes with an MCP server. Through it an AI agent such as Claude Code can read and check a
project, write masks, number positions, description placements, layouts and sheet elements into the project file, and write the PDFs. You
tell the agent in your own words what you need, for example "turn the training into window orienteering with
12 mm windows", and it calls the tools that do it. The server calls no language model itself. It does what the
command-line commands do and returns their messages.

### Setting it up

`freemapper-print mcp` starts the server. It reads requests from standard input and answers on standard output
until the agent closes the connection. You do not start it by hand; the agent's program does. For Claude Code,
put a file `.mcp.json` into the folder you start Claude Code in, for example the folder with your events:

```json
{
  "mcpServers": {
    "freemapper-print": {
      "command": "/home/user/bin/freemapper-print",
      "args": ["--lang", "en", "mcp"]
    }
  }
}
```

`command` is the absolute path of the program, wherever you unpacked it (README, section "Installation"). On
Windows it reads like `C:\\Users\\name\\freemapper-print\\freemapper-print.exe`, with double backslashes because
the file is JSON. `--lang en` picks English messages; without it the system language applies, as on the command
line. After the next start of Claude Code, `/mcp` shows the server with its eighteen tools.

### Let the agent set it up

An agent that can run commands, such as Claude Code or Codex, also does the download, the check, the unpacking and
the registration of the server. It follows [AGENTS.md](../../AGENTS.md), which sits next to the program in the
archive. Say, for example: "Read AGENTS.md from github.com/HenryJobst/freemapper-print and set up
freemapper-print." On macOS it removes the block on unsigned programs and tells you so. Depending on its
settings it asks before each command. Claude Desktop runs no commands; there you register the server yourself, as
described above.

### The tools

Every tool also takes `lang` (`"de"` or `"en"`) to pick another language for that one call. `project` is the
project folder or the file `freemapper-print.toml` in it.

| Tool | Like | Required | Optional | Result |
|---|---|---|---|---|
| `project_info` | | `project` | | title, map kind and scale, map and course file, layouts with their elements, courses with layout and masks, the masks and the assignments; `variation_courses` lists the courses with forks or loops (chapter 8). A course that prints in parts comes as its parts, each with `base_course` and `part` |
| `check_project` | `check` | `project` | | the notes of each sheet with `kind`, `severity` (`info`, `warning`, `error`), `course` and `message`; `needs_attention` is true when `check` would end with exit code 1. A course with a `[[description_placements]]` row also gets `description`: the box as `rect_mm` (`x`, `y`, `width`, `height` in mm from the top left of the page), `cell_mm`, `auto` and `fallback` (true when `warn` placed the box). `variations` lists the courses with forks or loops with `course`, `count`, `count_saturated`, `first_codes` and `chosen`. The sheet of a part has `base_course` and `part` |
| `list_courses` | | `project` | | the courses that print with number of controls, layout and masks, printed variations included; `variation_courses` lists each course with forks or loops with `course`, `count` (number of variations), `count_saturated`, `first_codes` (at most ten) and `chosen` (the codes that print). A course that prints in parts comes as its parts, each with `base_course`, `part` and as `controls` the number of controls on its own sheet. The control where the map is exchanged counts on both sheets |
| `list_descriptions` | `descriptions` | `project` | `course` | per course or part its `row` from `[[description_placements]]` (`null` when the layout's element places the box), `placed` (the box as `check_project` reports it under `description`, or `null`) and the notes about the box; `messages` holds the lines `descriptions` prints |
| `init_project` | `init` | `folder`, `map` | `title`, `kind`, `courses` | the layouts written, where the map kind came from, and the messages of `init` |
| `update_project` | `init --update` | `project` | `courses`, `dry_run` | the layouts and assignments added (with `dry_run`: that would be), the courses already present, the stale entries and the messages of `init --update` |
| `masks_window` | `masks window` | `project`, `course` | `controls`, `radius`, `radius_for`, `gap`, `no_start`, `no_finish`, `id`, `assign` | the mask id, the windows and the messages |
| `masks_corridor` | `masks corridor` | `project`, `points` | `width`, `id`, `assign`, `course` | the mask id and the messages |
| `numbers_accept` | `numbers accept` | `project`, `course`, `control`, `scope` (`sheet` or `layout_wide`) | `direction` and `gap`, only together | the correction written and the message |
| `add_frame_layouts` | `frames` | `project` | `dry_run` | `found`, `skipped`, the layouts added (with `dry_run`: that would be) and `present` |
| `set_layout` | | `project`, `id` | `paper`, `page_mm`, `orientation`, `print_scale`, `centre_map_mm`, `margin_mm`, `border_mm`, `crop`, `north_lines`, `score_points`, `hide_parts`, `view`, `hide_shared` | the layout as the file now holds it, and `change` |
| `set_element` | | `project`, `id`, `kind`, `anchor` | `layout`, `lines`, `size_pt`, `box_white`, `file`, `width_mm`, `cell_mm`, `content`, `columns` | the element and `change` |
| `assign_mask` | | `project`, `course` | `mask`, `layout` | the assignment and `change` |
| `set_variations` | | `project`, `course` | `codes`, `layout` | writes `variations` on the assignment of a course with forks or loops (chapter 8); the assignment and `change` |
| `set_description_placement` | `descriptions set`, `descriptions accept` | `project`, `course` | `at`, `fallback`, `cell_mm`, `columns`, `accept`, `dry_run` | the row as the file now holds it (or would hold it, with `dry_run`), `change` and the message |
| `export_project` | `export` | `project`, `out_dir` | `courses`, `layouts`, `single_file`, `views`, `variants` | the PDFs written with their size, the notes of the sheets and the reminder to print at actual size. The two parts on one sheet of paper are two entries with the same `path` and `page` 1 or 2 |
| `check_update` | `update --check` | | | whether a newer version exists, with the version numbers and the release notes |
| `install_update` | `update --yes` | | `confirm` | Installs only with `confirm` set to `true`; without it the tool returns an error. Installs the newest release and says that the running server keeps the old version until it is restarted |

The inputs are named like the options of the commands (chapters 5, 8 and 11) and the keys of the project file
(chapters 6 and 7), with underscores: `radius_for` for `--radius-for`, `points` as the text `"x,y;x,y"` as with
`--points`. `change` says whether the tool added something (`added`), changed it (`changed`) or had nothing to do
(`unchanged`).

`set_layout` changes only the keys the call names; the others keep their value, and a new layout gets the
defaults for them. `null` for `print_scale` prints at the map scale again, and for `centre_map_mm` it centres the
map frame again. Only `set_element` changes the elements of a layout. It replaces the element with the same id as
a whole; without `layout` the element is shared by all layouts (`[[shared]]`). A logo names its `file` by absolute
path, and the project file stores it relative to itself. `assign_mask` sets the mask of a course even when it has
one already; without `mask` the course prints without one. For a part without `mask` it writes `no_mask = true`, so that
the part does not take the mask of its course. `masks_window` and `masks_corridor` with `assign`
replace no mask.

Every `course` also takes the name of a part, such as `Wende-2` or `Gabel A-2`. The exception is `set_variations`,
because variations are chosen for a whole course. `masks_window`, `numbers_accept` and `set_description_placement` with
`accept` need one part of a course that prints in parts (chapter 8, "Map exchanges and map flips").

`set_description_placement` writes the row of one course under `[[description_placements]]` (chapter 8). `at` is
`"auto"`, an anchor `{ "to": "page", "corner": "top_right", "offset_mm": [5, 5] }`, or the text that `--at` takes,
such as `"top_right:5,5:frame"`. Keys the call leaves out keep their value; a new row starts with `"auto"`.
`accept: true` does what `descriptions accept` does and takes no `at`, `fallback`, `cell_mm` or `columns`. `dry_run` makes
every check of the write and writes nothing, for `accept` too. `list_descriptions` returns what `descriptions`
prints. For the description placement the command line and the tools take the same values, check them the same
way and answer with the same rows, numbers and messages; where `descriptions` ends with exit code 1 or 2, the tool
returns an error with the same message.

`check_update` and `install_update` need no `project`. `check_update` says whether a newer version exists. `install_update` installs it only with `confirm` set to `true` and returns "Nothing was installed. Ask the person first, then call install_update with confirm: true once they agree." without it. The first result of a server session carries a note when a newer version exists. The agent passes it on and asks you before it installs. A server keeps running the old version after an install until the assistant restarts it.

The results are JSON. The tools that write return in `messages` the sentences the command prints on the command
line. Where the command names an option, the server names the tool and the input: "Call check_project to see the
result" instead of "Run check to see the result".

### Rules

- All paths are absolute. The server does not know the agent's working folder, so it refuses a relative path
  with a message that says so. `~` counts as relative.
- When something goes wrong, the message is the one the command line would print, and the project file stays as
  it was. The tools that change layouts, elements, assignments and description placements check the changed file before they write it.
  An export that fails at one sheet keeps the PDFs it wrote before, and its message names them.
- An input the tool does not know is an error that names it, so a typo such as `print_scal` does not pass as a
  call that changed nothing.
- Writes happen one after the other. All tools that write, and `export_project`, wait for each other, also when
  the agent calls several at once, so each call sees what the one before wrote. `project_info`, `check_project`
  and `list_courses` do not wait.
- Comments in the project file stay, with three exceptions. A key whose value changes gets a new line, so a
  comment at the end of that line is lost, and so is one inside a value that spans several lines, such as between
  the entries of `lines = [ … ]`. A sub-table such as `[layouts.map_frame]` or `[layouts.elements.anchor]` becomes
  one line in the short form `map_frame = { … }`: the comment lines above and inside it move above that line, and
  comments at the end of its lines are lost. When the key goes away instead, its comments go with it. A new line
  also loses the indentation of the old one.
- When the project file is a link, the server does not change it and says so. The command line replaces the link
  with a file in that case, which an agent would not notice. A project folder that is a link works.
- `export_project` writes into `out_dir`, a folder that exists already. It replaces a PDF of the same name there.
  `layouts` does not go with `courses` or `single_file`. `variants` needs exactly one entry in `courses` (chapter 8,
  "Forks and loops").
- Results stay small for large course files. `export_project` lists at most 200 files, `check_project` 200
  sheets, `project_info` 200 courses, mask variants and assignments, `list_courses` 200 courses, and
  `init_project` 200 course names over its layouts. `check_project` and `export_project` return at most 200
  notes. `project_info` and `list_courses` list at most 200 courses with forks or loops, and `check_project` as
  many as it lists sheets. `more_files`, `more_sheets`, `more_courses`, `more_variation_courses`,
  `more_variations`, `more_masks`, `more_assignments` and `more` count the rest.
  `needs_attention` covers every sheet, also those left out, and `more_sheets_needing_attention` counts the sheets
  left out that need attention.
- Only `export_project` can be cancelled. When the agent cancels the call, the export stops after the sheet it is
  drawing. The PDFs before it stay whole, and no partial file is left. With `single_file` no PDF is written then.
  When the agent closes the connection, the server draws for up to five more seconds and then stops the same way.
  The other tools run to the end. For `check_project` on a very large course file (1000 courses of 200 controls
  each) that takes almost two minutes. A tool that writes and is cancelled while it waits for another write
  changes nothing. Closing the connection counts as a cancel: a write sent just before the agent closes it may be
  left out. After such a session, `project_info` shows what the file holds.
- A map may be an `.omap` or an OCAD `.ocd`. After `init_project` on an `.ocd`, call `check_project` before the first
  export: `init_project` does not report what the import leaves out, and `check_project` returns it in `map_file`.
  It sets `needs_attention` for a warning there. The assistant tells the person which symbols are left out.
- Standard output belongs to the protocol. Errors of the server itself go to standard error.

What no tool changes, such as `[event]`, `[print]` or an existing correction under `[[numbers]]`, the agent
changes in the file with its own means, or you do. `check_project` then shows whether the file still holds.

### An example

The example [examples/rummelsburg-mcp-session](../../examples/rummelsburg-mcp-session/README.en.md) records a real
session. The request to the agent is roughly: "Turn it into window orienteering with 12 mm windows and put the PDF
into the folder out." The map and course T (8 controls, 2.0 km) are already in the folder.

1. `init_project` creates the project from the map and the course file, with `kind` "sprint". The result reports
   one layout `a4-4000` with course "T", and `fits` is false: no sheet shows the whole map.
2. `check_project` reports three warnings, and `needs_attention` is true. On the A4 sheet the title block covers
   the start, the number of control 31 covers the line symbol 520.1 of the map, and every sheet carries the note
   that the font Arimo replaces Calibri.
3. `set_layout` switches the layout to A3. The layout id `a4-4000` stays, because `set_layout` renames nothing.
4. `masks_window` with `course` "T", `radius` 12 and `assign` writes the mask `window-T` with ten windows around
   start, controls 31 to 38 and finish, and gives it to the course. No window gets smaller, because no two points
   of the course lie closer than 134 m.
5. `check_project` no longer reports the title block. The font and the number of control 31 remain, so
   `needs_attention` stays true. The agent exports anyway.
6. `export_project` writes `T.pdf` (1,091,820 bytes, A3 landscape, 1:4000) and reminds you to print at actual
   size.

The session ran with a build after version 0.8.0 that already keeps the gap between windows (ADR 0063).

## 5. Setting up an event

Each event has a folder with a project file, `freemapper-print.toml`. It names the event, the map, the layouts
and the sheet elements. Without a course file the program prints the map with title, logos and scale check bar.
With one, it prints a sheet for every course, with the course overprint, and several for a course with map exchanges
(chapter 8).

The work takes three commands:

1. `init` creates the project file.
2. You edit the file in a text editor and run `check` until the sheets look as they should.
3. `export` writes one PDF per layout, or one per course when the project has a course file. A course with map
   exchanges gets several (chapter 8).

The example [examples/rummelsburg-competition-layouts](../../examples/rummelsburg-competition-layouts/README.en.md)
shows the whole way with every command and its output.

### Map files: `.omap` and OCAD `.ocd`

Wherever a command takes a map, it takes an OpenOrienteering Mapper map (`.omap`) or an OCAD file (`.ocd`) saved
in OCAD 12 (2018) or later. The program tells them apart by their first bytes, not by the file name. An older OCAD
file is refused with its format version, and the message says to save the map in OCAD 12 or later, or as `.omap`.

An OCAD file stores symbols as numbers. The program looks each number up in the symbol sets it carries, ISSprOM 2019
and the school map 2019, and prints the map with the colours and symbols of that set. The numbers in the file choose
the set, not the map kind: the school map 2019 when the file has number 410.002 or more of its objects fit that set
than ISSprOM 2019, otherwise ISSprOM 2019. Colours and symbol shapes of the file itself are not read. What this means:

- A map drawn to the standard prints as it would from an `.omap`. A symbol whose number the sets do not know is left
  out, and `check` names its number and counts the objects. The program never guesses a symbol.
- A map with its own symbol numbers, such as a club's own set, prints few objects. If fewer than half of the objects
  get a symbol, `check` says so. If none gets one, the program refuses the file and names the numbers it saw. Open
  the map in OpenOrienteering Mapper, save it as `.omap`, and print that file.
- A forest map drawn to ISOM is read against the same two sets, because the program carries no ISOM set. ISOM shares
  many numbers with ISSprOM (contours, water, vegetation, paths, buildings), so those objects print with sprint
  symbols, and the symbols that only forest maps have are missing. Without a warning this would look like a finished
  map, so `check`, `export`, `render` and the editor give the note `ocd_forest_symbols` whenever the map kind is `forest`
  and the map is an OCAD file. The note hangs on the map kind: an ISOM map at 1:5000 without a `freemapper.toml` is
  taken for a sprint map and gets no warning, and neither does one you label `--kind sprint`. From 1:7500 on the
  program cannot tell the kind, you pass `--kind forest`, and the warning shows. For a correct print, open the map in OpenOrienteering Mapper, save it as `.omap`, and print that file. Translating ISOM
  symbols is planned for a later version.
- An OCAD file has no paper frames and no map parts. `frames` and `init` treat it as a map without frames, with
  layouts from the print scale and the paper, and `frames` reports no frames without an error.
- Sprint maps that freemapper wrote as an OCAD file print the same areas and lines as their `.omap`, the base area
  included. The title, the texts and the scale bar that freemapper puts around the map are left out.
- Rotated area patterns, double-line gaps and virtual borders are not read. Background maps (templates) of the
  OCAD file are not printed. Graphics, images, line texts, rectangles and objects of OCAD's course setting are not
  printed either. Courses come from Purple Pen or IOF XML as before.
- Texts with a frame or a format print as plain text.

The sheet is printed at the same scale and with the same checks as for an `.omap`, and it is exact only at actual
size (100 %), as always.

`init` does not print what the import leaves out. After `init` on an `.ocd`, run `check` before the first
`export`: it lists the import notes (chapter 10, "Notes about OCAD files") before the notes of the sheets. `check` exits 1
when one of them is a "Note:", also when every sheet is clean. Most real club maps have a symbol the sets do not
know, so expect exit code 1 and read the notes before you export. `export` itself ends with 0 as before.

### Creating the project file: `init`

```sh
freemapper-print init citysprint --map maps/rummelsburg.omap --title "Stadtsprint Rummelsburg"
```

This creates the folder `citysprint` if it does not exist yet, and `freemapper-print.toml` in it. `init` never
overwrites an existing project file. The file stores the path to the map relative to itself, so you can move the
folder as long as the map moves with it.

The new file holds:

- the title from `--title`, or the file name of the map without the option;
- the map kind. It comes from `--kind`, else from the `freemapper.toml` next to the map, else from the symbol
  set and the scale of the map, and `init` says which. If none of these gives one, the program stops and asks
  for `--kind sprint`, `--kind schoolyard` or `--kind forest`;
- a contour interval. If the `freemapper.toml` next to the map names one (freemapper writes it when the interval differs
  from the standard of the map kind), `init` takes that. Otherwise it proposes one: 2 m for sprint maps, 5 m for forest
  maps, none for schoolyard maps. A comment in the file says which of the two it is. Look up the map's contour
  interval and correct it;
- a title block with `{event}` and `1:{print_scale} · {contour_interval}` at the top left of the map frame and a
  scale check bar at the bottom right;
- one layout at the scale of the map. `init` tries A4 with an 8 mm passe-partout, then A4 with a wider one (in
  2 mm steps up to 24 mm), then A3, and takes the first sheet `check` has nothing to report about. The map
  "Rummelsburger Bucht" is a strip that fits no A4 or A3 sheet. If no sheet fits, the file keeps A4 with 8 mm, and
  `init` starts its message with "Warning:" and prints what `check` will report.

`init` sets the sheet language, used for the date, the decimal separator and the credit line on the sheet, to
the program language. It is stored in `event.lang`.

### The project file

The file is [TOML](https://toml.io/en/). Each line has the form `key = value`, and sections stand in square
brackets. A key the program does not know is an error that names file, line and column, so a typo is never
ignored silently. A value out of range is an error with the line and column of the value. Paths are relative
to the project file.

```toml
format = 1

[event]
title = "Stadtsprint Rummelsburg"
date = 2027-05-15                  # optional, for {date}
organiser = "OL-Verein Musterstadt" # optional, for {organiser}
lang = "de"                        # sheet language: de or en, default de

[sources]
map = "rummelsburg.omap"

[map]
kind = "sprint"                    # sprint, schoolyard or forest
contour_interval_m = 2.0           # contour interval in metres, for {contour_interval}

[print]
copyright = """
Karte: Rummelsburger Bucht, Remo Madella, MOO Challenge Berlin 2025
"""                                # optional, replaces the sources from the map

[[shared]]                         # shared sheet elements, chapter 7
id = "title"
kind = "title_block"
lines = ["{event}", "1:{print_scale} · {contour_interval}"]
anchor = { to = "map_frame", corner = "top_left", offset_mm = [2.0, 2.0] }

[[layouts]]                        # one or more layouts, chapter 6
id = "a4-4000"
paper = "A4"
print_scale = 4000
```

| Section | Key | Meaning |
|---|---|---|
| top | `format` | always `1`. The program refuses any other number and names the version it knows. |
| `[event]` | `title` | name of the event, for `{event}` |
| | `date` | date as `YYYY-MM-DD` without quotes, for `{date}` |
| | `organiser` | organiser, for `{organiser}` |
| | `lang` | sheet language `de` or `en`: "15.05.2027" or "15 May 2027", "2,5 m" or "2.5 m", "Erstellt mit" or "Created with" |
| `[sources]` | `map` | path to the map (`.omap` or OCAD `.ocd`) |
| `[map]` | `kind` | map kind: `sprint`, `schoolyard` or `forest`. It decides how the symbols grow at another print scale (chapter 9) and how far apart north lines lie. |
| | `contour_interval_m` | contour interval in metres, larger than 0 and at most 100 |
| `[print]` | `copyright` | copyright lines, one per line. Without the key the program takes the map notes. |
| | `rule_profile` | rule profile with the print rules, default `iof-print`, the only one so far. `crates/freemapper-printrules/rules/README.md` in [freemapper-core](https://github.com/HenryJobst/freemapper-core) describes the profiles. |
| | `rule_overlays` | overlays on the rule profile, as a list in the order they apply. Default: none. |
| | `min_cell_mm` | the smallest cell of the description box that the automatic placement may use, 4 to 7 mm. Default: 4. See "Placing the description per course" in chapter 8. |
| `[[shared]]` | | one shared sheet element; the section may appear many times |
| `[[layouts]]` | | one layout; at least one, any number |
| `[[assignments]]` | | the layout and mask of one course, or of one part of it; at most one per course and part (chapter 8) |
| `[[numbers]]` | | a correction of a control number, for a layout, a course or a part of a course (chapter 8) |
| `[[masks]]` | | a mask (chapter 11) |
| `[[description_placements]]` | | where the control description of one course, or of one part of it, goes; at most one per course and part (chapter 8) |

### Checking: `check`

```sh
freemapper-print check citysprint
```

`check` takes the project file or its folder. It draws every layout in memory, writes no file, and prints one
line per layout with paper, orientation, scale and factors, followed by the notes. It ends with "Checked 1
layout, no notes." or "Layouts with notes: 1 of 2."

The exit code is 0 when no layout has anything to report, and 1 when one has a note or cannot be drawn. Lines that
start with "Info:", for added north lines and an intended crop (`map_frame.crop`), do not count. For an OCAD file the notes
about the map file count in the same way (chapter 10, "Notes about OCAD files"). A script can
therefore run `check` before `export`. A note never stops the export; the one exception is an error about the
variations of a course with forks or loops (chapter 8). Some notes are expected, such as the overflow
of a map larger than the sheet. Chapter 10 explains each note.

### Writing the PDFs: `export`

```sh
freemapper-print export citysprint
freemapper-print export citysprint --layout a4-4000
freemapper-print export citysprint --out-dir ~/Desktop/print
```

`export` writes one PDF per layout and names it after the layout id, for example `a4-4000.pdf`. Without
`--out-dir` the PDFs go into the folder `out` next to the project file, which the program creates when needed.
A folder given with `--out-dir` must exist. `--layout` exports only that layout and can be repeated. A PDF of the
same name is overwritten.

For each layout `export` prints the same lines as `check`, with the path of the PDF in the first one. The
layouts are drawn one after another, so only one sheet is in memory at a time. The exit code is 0 once all PDFs
are written, also when there were notes.

Before writing, the program checks the free space: it needs the size of the PDF plus a 50 MB reserve. The PDF is
first written as a partial file (`<name>.pdf.….part`) and gets its name only when it is complete on the disk. On a
full disk an older PDF of the same name stays as it was, and no half-written PDF is left behind; the same holds
for any other error. The message says how much space is needed and how much is free, or that the disk does not say.
The partial file is named `<name>.pdf.<process id>.<counter>.part`, so two exports into the same folder do not
share it. `export` removes partial files older than an hour from the folder `out` of the project.

If `out`, or a folder inside the project that you give with `--out-dir`, is a link that leads out of the project
folder, the program writes nothing there and says "a link leads out of the project folder". Replace the link with
a real folder. An `--out-dir` outside the project, also on another drive, works.

### Results for programs: `--json`

```sh
freemapper-print check citysprint --json
freemapper-print export citysprint --json
```

A program that calls freemapper-print should read `--json` and not the text of `check` and `export`, because the
text is translated and may change. With `--json`, stdout holds one JSON document and a newline, nothing else: no
layout lines, no summary, no reminder. The document is the same one the MCP tools `check_project` and
`export_project` return, with one extra field and without their limit of 200 entries.

`version` is the first field. It is 1 now. It rises when a field is removed or renamed or when a field or value
changes its meaning. A field that is added does not raise it, so a reader should ignore fields it does not know.
Field names, `kind` and `severity` stay as they are; `message` and `reminder` are text in the language of `--lang`
and may change, so a program reads the other fields.

`check --json` has these fields:

| Field | Meaning |
|---|---|
| `version` | The version of the document. |
| `map_scale` | The scale denominator of the map. |
| `needs_attention` | `true` when a note is not Info or a sheet could not be drawn. The exit code is 1 then. |
| `course_file` | The notes about the course file as a whole, a list of notes; `null` without a course file. |
| `map_file` | The import notes about the map file, a list of notes. Only for an OCAD file that has such notes; otherwise left out, so the document of an `.omap` project does not change. A note with severity `warning` sets `needs_attention`. |
| `courses` | One sheet per course, or per part of a course with map exchanges. |
| `layouts` | Each layout once as a sheet without a course, as `export --layout` writes it. With a course file the courses are drawn on their layouts as well, in `courses`. |
| `variations` | The courses with forks or loops, each with `course`, `count` (the number of variations), `count_saturated`, `first_codes` (at most ten) and `chosen` (the codes that print, in the order chosen). An empty list without such courses. `count_saturated` is `true` when there are more variations than a 64-bit number holds; `count` is then 18446744073709551615, which a JavaScript reader cannot hold exactly. `variation_courses` of `project_info` and `list_courses` has the same fields. |

A sheet has `outcome` (`drawn`, or `failed` when it could not be drawn), `course` (`null` for a layout), `base_course` and
`part` (only for a part of a course, see below), `layout`,
`paper` and `print` (both left out when `failed`; `paper` is also left out when the layout sets its own `page_mm`, because a nominal paper would name the wrong size), `needs_attention`, `description` (only for a course with a
`[[description_placements]]` row) and `notes`. `print` has `page_mm` (an array `[width, height]` in mm, the real size of the page in the orientation printed), `print_scale`,
`geometry_factor` and `symbol_factor`. `description` has `rect_mm` (`x`, `y`, `width`, `height` in mm from the top
left of the page), `cell_mm`, `auto` and `fallback`. A note has `kind` (a stable name such as `overflow`),
`severity` (`info`, `warning` or `error`), `course` (or `null`) and `message`.

`export --json` has these fields:

| Field | Meaning |
|---|---|
| `version` | The version of the document. |
| `out_dir` | The folder the PDFs went to. |
| `files` | The PDFs written, in the order written. |
| `notes` | The import notes of an OCAD file, then the notes of the course file, then those of each sheet in the order drawn. |
| `reminder` | The reminder to print at actual size; left out when nothing was written. |
| `message` | Why nothing was written, when the course file has no course to export. Otherwise left out. |

`out_dir` and every `path` are absolute, also when `--out-dir` was relative: the program joins it with the working folder. A file has `path` and `bytes` (`null` when the size could not be read). A PDF per layout or course also has `layout`,
`paper` and `print`, and `course` unless it is a layout without a course. The single file of `--single-file` has
`pages` instead: its pages may use several layouts, so it names none.

A part of a course (chapter 8, "Map exchanges and map flips") has its printed name in `course`, for example `Wende-2`.
Two more fields say what it belongs to, on a sheet in `courses` and on a file in `files`:

| Field | Meaning |
|---|---|
| `base_course` | The course whose rows in the project file apply: `Wende` for `Wende-2`, `Gabel` for `Gabel A-2`. |
| `part` | The number of the part, from 1. |
| `page` | Only on a file: 1 for the front and 2 for the back when two parts share one PDF. Both entries then have the same `path` and `bytes`, so add up the sizes per `path`. |

A course that prints whole has none of the three. A note on the sheet of a part has the printed name of the part in
`course`. A note in `course_file` about the parts of a course has the name of the whole course.

Notes of a sheet that has no course carry `course: null`, so in a project without a course file all notes do. The texts of `message` and `reminder` use the wording of the command line, with its switches (`--out-dir`, say), not the wording of the MCP tools.

The `kind` of a note is one of these names. Notes from the print: `non_standard_scale`, `overflow`, `skipped_objects`, `unknown_type_objects`, `truncated_objects`, `page_limit`, `dropped_pattern_objects`, `substituted_fonts`, `missing_glyphs`. Notes from the sheet: `element_outside_page`, `element_overlaps_map`, `larger_than_a3`, `missing_scale_or_contour`, `footer_overlaps_map`, `footer_outside_page`, `footer_covers_element`, `missing_scale_check_bar`, `map_cropped`, `map_cropped_to_course`, `north_lines_added`, `north_lines_without_symbol`, `copyright_truncated`, `copyright_line_cut`, `logo_skipped`, `logo_simplified`, `unknown_placeholder`, `unknown_part`, `credit_line_moved`, `course_outside_frame`, `default_layout`, `element_covers_course`, `no_description_box`, `description_below_standard`, `description_below_minimum`, `description_omitted`, `description_on_back_page`, `description_covers_element`, `description_covers_number`, `unknown_description_symbol`, `overprint_cut`, `masks_capped`, `overprint_in_masked_area`, `control_in_masked_area`, `mask_covers_nothing`, `white_outs_cover_nothing`, `element_covers_window`, `mask_leaves_no_window`, `mask_check_limited`, `course_value_unknown`, `course_placeholder_not_filled`, `number_conflict`, `number_gap_out_of_range`, `number_search_limited`, and `sheet_failed` for a sheet that could not be drawn. Notes from an OCAD file (`map_file` in `check`): `ocd_symbol_unmapped`, `ocd_mostly_unmapped`, `ocd_object_unsupported`, `ocd_objects_cut`, `ocd_forest_symbols`, `ocd_template_ignored`, `ocd_hidden_ignored`, `ocd_sheet_objects_ignored` (chapter 10, "Notes about OCAD files"). Notes from the course file: `course_unknown_element`, `course_forked`, `course_alternative_controls`, `course_notes_truncated`, `course_white_out`, `course_no_descriptions`, `course_variations`. Notes about the appearance settings of the course file: `course_appearance`, `course_appearance_unused`, `course_appearance_range`, `course_appearance_unread`. Notes about the texts of the control description: `description_texts_unread` (warning), `description_text_language` (info). Notes about placeholders in texts from Purple Pen: `course_text_placeholder_unknown` (warning), `course_text_value_unknown` and `course_text_relay` (info). Notes about courses with forks or loops: `course_variations_unreadable`, `variation_unknown`, `variation_too_many`, `variation_assignments_unmatched`, `variation_family_unknown`, `variation_name_taken`, `variation_control_not_visited`, `variation_team_rows_unmatched`, `variation_too_many_in_all` (chapter 8, "Forks and loops"). Notes about the parts of a course: `course_parts` (info), `parts_too_many`, `part_flip_page_differs`, `part_flip_third_side`, `part_back_taken`, `part_mask_uncovers` (chapter 8, "Map exchanges and map flips"). Notes about the course fit: `fit_y_up_detected`, `fit_orientation_assumed`, `fit_axis_against_format`, `fit_scale_unchecked`, `fit_georef_checked`, `fit_georef_skipped`, `fit_georef_check_off`, `fit_placed_by_georef`. Notes about leftovers in the project file: `stale_assignment`, `stale_correction`, `stale_changed_base`, `stale_mask`, `stale_variation_row`, `stale_variations`, `stale_part_row`. Notes about masks: `mask_unused`, `white_out_by_number`. A new version may add kinds, so a program treats a name it does not know as a note of unknown meaning and shows the `message`.

Three kinds mean that a course is left out of the print: `course_variations` (a course with forks or loops and no variation chosen), `course_variations_unreadable` (forks or loops the program cannot read) and `course_alternative_controls` (alternative controls at one stop). They come as notes with severity `warning` and the name of the course in `course`. With a course file they are in `course_file` of `check` and in `notes` of `export`; the course has no sheet in `courses`, and no file in `files`. A chosen variation prints as a course of its own named `<course> <code>`, with a sheet in `courses` and a file in `files`. `course_forked` only informs: the variants of a fork in IOF XML each print as a sheet of their own.

`variation_unknown`, `variation_too_many`, `variation_too_many_in_all` and `variation_name_taken` have severity `error`: the project chooses something that cannot print, and `export` stops before it writes anything (exit code 1, empty stdout). `variation_family_unknown` and `variation_control_not_visited` are `info`, the others `warning`.

The exit codes are the same as without `--json`. `check` ends with 1 when `needs_attention` is true, and it then prints the document. Exit code 1 with an empty stdout is an error, not a result. `export` ends with 0
once the PDFs are written, also with notes. When something goes wrong, for example a project that does not load or a
PDF that cannot be written, the program prints the message as text on stderr, stdout stays empty and the exit code is
not 0. A program therefore reads stdout only when the exit code is 0, or for `check` also 1. `export --json` prints the
document once at the end; if it fails halfway, the PDFs already written stay in the folder. In update mode `install`
the lines about the installation go to stderr with `--json`, so stdout stays the document.

```sh
freemapper-print --lang en check citysprint --json | jq '.layouts[].notes[].kind'
```

## 6. Layouts: paper size, scale, map frame

A layout is a template for a map sheet. An event usually has one to five, for example A4 at 1:4000 for the
older classes and A3 at 1:3000 for the youngest. Each layout becomes one PDF.

```toml
[[layouts]]
id = "a3-3000"
paper = "A3"
orientation = "landscape"
print_scale = 3000
north_lines = "auto"
hide_parts = []
hide_shared = []
map_frame = { margin_mm = 10.0, border_mm = 0.25 }
```

| Key | Default | Meaning |
|---|---|---|
| `id` | | name of the layout and of its PDF (`a3-3000.pdf`), required |
| `paper` | `"A4"` | `"A6"`, `"A5"`, `"A4"`, `"A3"` or `"A2"` |
| `page_mm` | paper | a page of any size instead, `[width, height]` in portrait, each side 10 to 5080 mm: `page_mm = [500.0, 700.0]`. For a map that fits none of the papers. The orientation applies to it. Larger than A3, the check says so, because an office printer will not take it |
| `orientation` | `"auto"` | `"portrait"`, `"landscape"` or `"auto"`: the orientation in which less of the map is cut off |
| `print_scale` | scale of the map | denominator of the print scale, `3000` for 1:3000 |
| `north_lines` | `"auto"` | `"auto"` adds north lines when the map has none; `"never"` never does |
| `score_points` | `"off"` | For a score course: `"dash"` writes the points behind the control code on the map (`33-5`), `"parentheses"` writes `33(5)`; `"off"` leaves the code alone. A control without points keeps its code, and a normal course ignores the key |
| `hide_parts` | empty | map parts the sheet leaves out, by their exact name in OOM |
| `hide_shared` | empty | ids of shared elements this layout does not show |
| `view` | empty | training view: `"no-paths"`, `"brown-only"`, `"no-north-lines"`, `"no:505,506"` or `"only:101,102"`; several entries combine, and a view without north lines also stops the generated ones. The information block, the credit lines, the course overprint and the masks stay. `render --view` and `export --view` set it from the command line; `export` then writes to `out/<view>`. The MCP tool `set_layout` and the editor form set the key; `export_project` takes `views` for one export |
| `elements` | empty | this layout's own sheet elements, chapter 7 |
| `map_frame.margin_mm` | 8 | width of the passe-partout in mm, the same on every side; less than half the shorter paper side |
| `map_frame.border_mm` | 0.25 | width of the frame line in mm, at most 20; 0 draws none |
| `map_frame.centre_map_mm` | middle of the map | map point `[x, y]` in the centre of the map frame, as OOM shows it |
| `map_frame.crop` | `false` | `true`: the frame cuts the map on purpose; the overflow is a note only |

The layout id becomes a file name. It must therefore not contain any of `/ \ : * ? " < > |`, must not start or
end with a dot, and must not be a Windows device name (`con`, `nul`, `com1` …). The program refuses two ids that
differ only in upper and lower case, because their PDFs would be one file on macOS and Windows.

### Map frame and passe-partout

The map frame is the sheet without the passe-partout. The program cuts the map to it and never shrinks it,
because that would falsify the scale. If the map reaches beyond it, `check` says by how many millimetres
(chapter 9). The frame line is centred on the edge of the map frame: one half covers the cut edge of the map,
the other lies on the passe-partout.

![An A4 landscape sheet with a wide white passe-partout around the map frame, a title block at the top left and the credit line below the frame](img/sheet-passe-partout.webp)

*An A4 sheet with a 30 mm passe-partout and `crop = true`: the map ends at the frame line, and the credit line sits below it in the passe-partout. Map: Remo Madella, MOO Challenge Berlin 2025.*

Without `centre_map_mm`, the middle of what is printed lands in the middle of the frame. With
`centre_map_mm = [x, y]` that map point lands there. The numbers are millimetres on the map at map scale, exactly
as OOM shows them in its status bar when the coordinate display is set to map coordinates: point at the spot in
OOM and copy both numbers. OOM shows y pointing up (its source prints `x` and `-y` in
`MapWidget::updateCursorposLabel`); the program converts that to the y-down coordinates of the `.omap` file
itself. Each number may be at most 2 000 000 mm from the map origin. For a map larger than the sheet, this is
how you put the frame on the competition area.

If the sheet is meant to show only part of the map, set `crop = true` as well
(`map_frame = { centre_map_mm = [120.0, -80.0], crop = true }`). The overflow is then a note for information,
and `check` still ends with 0.

How wide the passe-partout must be depends mostly on the footer (chapter 7): it goes below the map frame only
when all of it fits there. Two lines fit into 8 mm, five need about 14 mm.

### Print scale

Without `print_scale` the layout prints at the scale of the map. Another scale changes the symbol sizes as the
standard says (chapter 9). A sprint map prints at any scale from 1:500 to 1:8000, a forest map from 1:5000 to 1:25000; the standards name sizes for 1:3000, 1:4000 and 1:5000 (sprint) and 1:5000 to 1:20000 (forest).
Sheet elements keep their size in millimetres: a 14 pt title is as large on the A3 sheet at 1:3000 as on the A4
sheet at 1:4000.

### North lines

North lines (symbol 601) belong to the map. If the map has them, the program prints them as drawn, with their
gaps at small features. If it has none and `north_lines` is `"auto"`, the program adds vertical lines across the
whole map frame at the ground spacing of the map kind: 120 m for sprint maps (30 mm at 1:4000, 40 mm at
1:3000), 300 m for forest maps, 37.5 m for schoolyard maps. They use the map's own 601 symbol and so lie under
walls and fences like drawn ones. They still run without gaps; the mapper sets those in OOM. A layout that hides
the map part holding the map's own north lines with `hide_parts` gets no added ones.

On a sheet with a mask (chapter 11) the north lines of the map, drawn or added with the 601 symbol, are hidden
with the rest of the map. If the symbol set has no 601 symbol, the program draws plain black lines on the sheet
layer instead, and those stay visible across the masked white paper.

### Hiding map parts

`hide_parts = ["peripheral information"]` leaves out the map part of that name. Upper and lower case count. A
name the map does not have gives a note. freemapper's information block (title, scale, scale bar) never prints
on a layout's sheet; the sheet elements take its place.

### Training views: contour and ultimate orienteering

A layout can leave a class of symbols out of the map before it is drawn. `view` takes the words of `--view`:
`no-paths` leaves out all paths (502 to 507), `brown-only` keeps the brown symbols, `no-north-lines` the north lines,
`no:<codes>` leaves the listed codes out and `only:<codes>` keeps only them. Several entries combine. The title block,
the credit lines, the frame, the course overprint and the masks stay.

For a contour orienteering sheet (only the contours), `only:101,102,103` keeps contour, index contour and form line;
add `601.1` to keep the north lines of the map (a list names exact codes, `601` does not take in `601.1`). For
a sheet without paths use `no-paths`.

The example [`siebengebirge-views`](../../examples/siebengebirge-views/README.en.md) prints one forest map three
times, complete, as contour orienteering and without paths:

![The same forest map three times at 1:7500: complete, contours only and without paths](../../examples/siebengebirge-views/preview.webp)

```toml
[[layouts]]
id = "isohypsen"
view = ["only:101,102,103,601.1"]

[[layouts]]
id = "ultimate"
view = ["no-paths"]
```

Without a project file, `render --view` does the same for one map, and `export --view` adds a view to every layout and
writes into `out/<view>`, so that the full sheets stay as they are.

### Paper frames from freemapper

freemapper can keep paper frames for a map: sheets of A6, A5, A4, A3 or A2, landscape or portrait, which the course
setter places on the map. It writes them next to the map as `templates/paper-frame.omap`. freemapper-print turns each
frame into a layout of the same paper and orientation, centred on the frame and printed at the map scale, so the
printed sheet is the frame.

- `init` adds these layouts next to the first one, as `frame-a4-portrait`, `frame-a5-landscape` and so on. With a
  course file they stay without an assignment; assign a course to one with the project file, or print them with
  `export --layout`.
- In the editor, the button "Add the paper frames as layouts" under the layout form does the same as `frames`;
  undo takes the new layouts back.
- `freemapper-print frames <project>` adds the layouts a project lacks, for example after you placed a new frame
  in freemapper. `--dry-run` only says what it would add. The MCP tool `add_frame_layouts` does the same.
- The command never changes or replaces a layout. A frame that a layout prints already (same page, orientation and
  centre) adds nothing. If you moved a frame in freemapper, delete the old layout and run `frames` again, or change
  `map_frame.centre_map_mm`.
- Each frame becomes a layout with its paper (`paper = "A5"` and so on). The layout keeps the passe-partout of your first layout, and `crop = true`, because the frame cuts the map on
  purpose.

### The base area of sprint maps

Newer sprint maps from freemapper lie on a base area: one area in the colour "walkable area", a light brown like
that of paved areas, in the map part `base`. It belongs to the map and always prints, cut at the map frame. It
cannot be switched off, and the program refuses `hide_parts = ["base"]` with an error. As it reaches a little beyond
the map, it does not count for the centre of the map frame, the overflow, the added north lines or the placement
of control numbers. Print such maps in colour: in greyscale the light brown is hard to tell from paper white and
from paved areas. Schoolyard maps have no base area.

## 7. Title, logos and other sheet elements

Sheet elements stand on the sheet but are not part of the map. Shared elements go under `[[shared]]` and appear
on every sheet. A layout hides single ones with `hide_shared` and has its own under `[[layouts.elements]]`. The
ids of the shared elements and of one layout's elements must be unique together. `footer` is taken.

Every element has:

| Key | Meaning |
|---|---|
| `id` | the name notes use for the element |
| `kind` | `title_block`, `text`, `logo`, `scale_check_bar`, `copyright_line`, `credit_line` or `control_descriptions` (chapter 8) |
| `anchor.to` | `"page"` (the sheet) or `"map_frame"` |
| `anchor.corner` | one of nine positions: `top_left`, `top`, `top_right`, `left`, `centre`, `right`, `bottom_left`, `bottom`, `bottom_right` |
| `anchor.offset_mm` | `[x, y]`, distance in mm from that position inward |

Each offset lies between -2000 and 2000 mm. From a left or top edge the offset counts right or down, from a right
or bottom edge left or up, from a middle right or down. The element sits on the inner side of its position:
`top_right` with `[2, 2]` puts its top-right corner 2 mm left of and 2 mm below the top-right corner.

An element hung on the map frame lies on the map and covers it, as intended. An element hung on the page that
reaches into the map frame gets a note, and so does an element that reaches past the page edge.

Other keys apply only to some kinds. A key on the wrong kind is an error.

![An A4 sheet with a title block at the top left, a round logo at the bottom left, a scale check bar at the bottom right and the credit line below the frame](img/sheet-elements.webp)

*A layout sheet with title block, logo, scale check bar and credit line (the logo is a mark drawn for this example). Map: Remo Madella, MOO Challenge Berlin 2025.*

### Title block and text

```toml
[[shared]]
id = "title"
kind = "title_block"
lines = ["{event}", "{date} · {organiser}", "1:{print_scale} · {contour_interval}"]
anchor = { to = "map_frame", corner = "top_left", offset_mm = [2.0, 2.0] }
```

A title block sets its first line in 14 pt bold (`size_pt` changes that, up to 200) and the others in 9 pt. A
`text` sets all lines in 9 pt or in `size_pt`. Both stand on a white box with a 1 mm margin; `box_white = false`
leaves it out. The font is Arimo, the same as for map texts.

The program fills in these placeholders:

| Placeholder | becomes |
|---|---|
| `{event}` | `event.title` |
| `{date}` | `event.date`, "15.05.2027" on German sheets, "15 May 2027" on English ones |
| `{organiser}` | `event.organiser` |
| `{print_scale}` | the layout's print scale, from five digits on with a thin space: "4000", "10 000" |
| `{map_scale}` | the scale of the map |
| `{contour_interval}` | `map.contour_interval_m` with its unit: "2 m", "2.5 m" |
| `{layout}` | the layout id |
| `{course}` | on a course sheet, the name of the course |
| `{length_km}` | on a course sheet, the length of the course in kilometres, without unit |
| `{climb_m}` | on a course sheet, the climb in metres, without unit |
| `{controls}` | on a course sheet, the number of controls |

An unknown placeholder, such as the typo `{evnet}`, stays as written and gives a note. The four course
placeholders are known everywhere, but only course sheets fill them (chapter 8). On a layout sheet they stay empty,
and `check` says so as Info.

The IOF requires the scale and the contour interval on every sheet. If no text of a layout has `{print_scale}`
or `{contour_interval}`, or `map.contour_interval_m` is missing, `check` says so.

### Logo

```toml
[[shared]]
id = "club_logo"
kind = "logo"
file = "logos/club.svg"
width_mm = 35.0
anchor = { to = "map_frame", corner = "top_right", offset_mm = [2.0, 2.0] }
```

`width_mm` is the width on paper, at most 2000; the height follows from the aspect ratio. The program takes PNG,
JPEG and SVG:

- **PNG and JPEG** stay pixel images, and a PNG keeps its transparency. For print the image should have about
  300 pixels per inch, so around 400 pixels for 35 mm.
- **SVG** becomes fills and lines in CMYK and stays sharp at any size. It is the best choice when the logo
  consists of fills, lines and gradients only.

Not every SVG can be printed. An SVG can hold much more than shapes: masks, filters, patterns, embedded images,
text, style sheets. Some files use that to demand minutes of computing time or gigabytes of memory from a few
kilobytes. So the program accepts only a fixed list of plain elements: `svg`, `g`, `path`, `rect`, `circle`,
`ellipse`, `line`, `polyline`, `polygon`, `defs`, `linearGradient`, `radialGradient`, `stop`, `use`, `title`,
`desc`, `metadata` and `clipPath` (in user coordinates only). If a logo holds anything else, the program leaves
it out and says so. Typical reasons:

- Text as `<text>`: convert the text to paths (Inkscape: "Path › Object to Path", Illustrator: "Type › Create
  Outlines").
- Masks, filters, shadows, patterns, embedded pixel images, style sheets in `<style>`: save the logo without
  these effects.
- A document type declaration (DTD) holding more than comments and short text entities as Illustrator writes
  them.
- Too large or nested too deep: over 10 MB, over 20 000 path segments, over 256 levels.

The note then suggests exporting the logo as a plain SVG, in Inkscape for example with "Save As › Plain SVG".
The rest of the sheet still prints.

What the sheet cannot draw exactly as the SVG describes it, it draws simplified and reports: a gradient prints in
its first colour, transparency prints opaque, dashes print solid, and clip paths have no effect. A PNG or JPEG
over 25 megapixels or over 65 535 pixels on a side, a file over 10 MB, and a missing or broken file are left out
with a note. The exact limits are in the [glossary](../glossary.md) under "Logo" and in ADR 0026.

The program reads and decodes each logo file once per `check` or `export`, however many elements and layouts
use it, and the PDF holds it once. One sheet takes at most 50 megapixels of PNG and JPEG logos and 1 000 000
units of SVG work, each logo counted as often as it is placed. A logo past that is left out with a note. Two
logos at the largest allowed size fit; a club logo of a few hundred pixels uses almost nothing.

### Scale check bar

```toml
[[shared]]
id = "scale_check_bar"
kind = "scale_check_bar"
anchor = { to = "map_frame", corner = "bottom_right", offset_mm = [2.0, 2.0] }
```

A black and white bar on a white box, labelled for example "200 m = 50 mm". Its length is the largest round
distance (5, 10, 20, 50, 100, 200, 250, 500 or 1000 m) that is at most 50 mm long at the print scale: 200 m at
1:4000, 100 m (33.3 mm) at 1:3000. A ruler on the printout shows whether the printer scaled the page
(chapter 9).

### Footer: copyright and credit lines

Every sheet has a footer in 5 pt at the bottom left, on a white box, so that nothing drawn under it hides
it; below the map frame the box is white on white paper. At the top come the copyright lines, one per line, from
`print.copyright` or from the map notes. Below them is the credit line "Created with freemapper-print –
https://github.com/HenryJobst/freemapper-print" ("Erstellt mit …" on German sheets). The credit line cannot be
switched off.

The footer goes below the map frame when all of it fits there. Otherwise it goes inside the map frame at the bottom
left, and `check` reports that it covers part of the map. In either place `check` names any element the footer
covers. To fix that, widen the passe-partout (`margin_mm`) or shorten `print.copyright`. The program shows at most
six copyright lines: five and a sixth that counts the rest. A line wider than the map frame is cut with "…", and
`check` names it.

A `copyright_line` or `credit_line` element takes that part out of the footer and puts it at its own anchor, in
5 pt or `size_pt`. It only moves the lines; the credit line stays on the sheet, on its own white box. A `credit_line`
must be at least 5 pt. If it would not lie wholly on the page, the credit line stays in the footer, and `check`
says so. The credit line is drawn after everything else on the sheet, so no element can cover it.

## 8. Courses

A course sheet is a layout with the course drawn on the map in purple. The project file links to the file from
your course-setting program, and `check` and `export` do the rest: one sheet per course, with control numbers and,
for Purple Pen files, the control descriptions. A course with map exchanges gets a sheet for each of its parts. The example
[examples/rummelsburg-competition-courses](../../examples/rummelsburg-competition-courses/README.en.md) goes through
all of it with every command and its output. [examples/gleisdreieck-training](../../examples/gleisdreieck-training/README.en.md)
is a smaller one, a club training with two courses.

### Where courses come from

The program reads two kinds of files:

- A Purple Pen project, `.ppen`. It holds the controls, the courses, bends and gaps of the legs, circle gaps per
  scale, the control descriptions, special objects such as out-of-bounds areas, forbidden routes and marked
  routes, the position of each control number, and the print scale of each course.
- IOF XML 3.0 with `CourseData`, from Purple Pen, Condes, the OCAD course setting or any other program that
  writes it. It holds controls, courses, the positions of the controls and, if the writer sets them, the position
  of each number, the course length and the climb.

IOF XML has no control descriptions, special objects, bends or print scales. A sheet from an IOF XML file shows the
controls, the legs and the numbers, nothing else. If you want the description box or an out-of-bounds area on the
sheet, export the project from Purple Pen and use the `.ppen`. The program picks the reader from the file extension, `.ppen` or `.xml`; any other extension is an error.
If your program offers both, the `.ppen` gives the fuller sheet.

Not everything in a file is printed yet:

- A course with forks or loops (Purple Pen variations) prints only the variations you choose; without a choice it
  is left out, and `check` says how to choose (see "Forks and loops" below).
- A course with alternative controls at one stop is left out. `check` says which.
- An element the program does not know is skipped, with a note.
- The print areas set in Purple Pen, for a course or for one part of it, are not read. The sheet centres on the course or
  part; `map_frame.centre_map_mm` of the layout moves it.

Special objects from Purple Pen look on the sheet as they do there. Lines, rectangles, ellipses and texts have the
colour, width and line kind of the file, and texts are bold, italic and as large as in the file. The font is always
Arimo, whose letters are as wide as those of Arial; `check` says when it replaces another font. Images print when they
are PNG or JPEG. The program does not take the place of the control description from the file, because the layout and
`[[description_placements]]` say where it goes.

In text objects from Purple Pen the program fills in the placeholders for each sheet (ADR 0098):

| Placeholder | Becomes |
|---|---|
| `$(EventTitle)` | event title from the course file |
| `$(CourseName)` | course name, for a variation without its code and for a part without its number |
| `$(Variation)` | code of the variation, else empty |
| `$(CourseLength)` | length in km as in the control description, without the unit; on a part that of the whole course |
| `$(CourseClimb)` | climb in metres, rounded to 5 m, without the unit |
| `$(ClassList)` | secondary title of the course |
| `$(PrintScale)` | scale the sheet prints at, for example `1:4000` |
| `$(CoursePart)` | number of the part, from 1; empty on a sheet that shows the whole course |
| `$(FileName)`, `$(MapFileName)` | file names of the course file and of the printed map |
| `$(RelayTeam)`, `$(RelayLeg)` | `--` and `-`, because there is one sheet per variation and not one per team |

Upper and lower case count. The program prints an unknown placeholder as written, and `check` warns. If the course file
lacks the title, the climb or the secondary title, the place stays empty, and `check` says so as Info. The program
computes a missing length from the legs; only for a score course it stays empty. The
`{…}` placeholders of chapter 7 work only in the text elements of the layout.

The program also takes the appearance settings of Purple Pen (ADR 0096):

| Setting | On the sheet |
|---|---|
| Control circle size | Circle, start, finish and the other point symbols grow or shrink by the factor. |
| Line width | The factor applies to circles, start, finish, legs, marked routes and out-of-bounds boundaries. |
| Control numbers | Height, bold type and white outline. |
| Centre dot | A dot in the centre of each control circle. |
| Purple | The file's own colour, if it has all four CMYK values. |

The factor comes on top of the enlargement the standard sets for the print scale. With a factor of 1.2, a control
circle on a forest map at 1:10000 is 9 mm wide (5 mm × 1.2 × 150 %). Factors apply from 0.25 to 4, outline and centre
dot up to 5 mm; the program leaves other values out, and `check` says so. `check` also names every difference from the
standard, as Info. Not taken over are the scaling of the symbols, the font, the blending, the automatic gap in legs
and the colour of the control descriptions.

If the sheets should follow the standard whatever the course file says, set this in the project file:

```toml
[sources]
course_appearance = "standard"   # default: "file"
```

White-out areas print as masks of the courses they belong to, each on its own, also where they overlap (ADR 0045).
The map is missing there; the course overprint, the description box and the footer stay. When a course's
assignment names a mask of its own, only that one applies. `check` lists the white-out areas for information.
Chapter 11 describes masks for window and corridor orienteering.

### Linking the file: the live link

In the project file, `[sources]` gets the key `courses`:

```toml
[sources]
map = "rummelsburg.omap"
courses = "courses.ppen"
```

The path is relative to the project file. The program reads the course file again on every `check` and every
`export`. If you move a control in Purple Pen, add a course or change a description, save the file and run
`export`. Nothing needs refreshing in the project.

The project file keeps only what the course file does not know. Two kinds of entries refer to it:

- `[[assignments]]` says which layout a course prints on. It names the course as the course file does:

  ```toml
  [[assignments]]
  course = "A"
  layout = "a4-4000"
  ```

  A course without an assignment takes the first layout, and `check` says so as Info.
- `[[numbers]]` corrects the position of a control number, either for a layout or for one course (see "Number
  positions" below). It names the control by its code.

On both, `part = 2` next to `course` makes the entry count for part 2 of a course with map exchanges only (see "Map
exchanges and map flips" below).

When the course file changes, these entries can name something that no longer exists, for example a renamed course
or a deleted control. The program does not drop them. It reports each one with a note and keeps it in the project
file, so a renamed course does not cost you its settings. The other courses load as usual. Fix the name in the
project file, or delete the entry. If a position in the course file has moved since you made a correction, `check`
tells you that too. The correction still applies, and you decide whether it still fits.

### Coordinates and the fit

Before it prints, the program fits the course to the map, and it stops when the fit looks wrong. A course on the
wrong map or upside down would send runners to the wrong place. These checks run:

- **The y axis.** Purple Pen, Condes and OCAD write the y axis upwards, OOM counts downwards. Purple Pen always
  writes it upwards, so the program reads a `.ppen` that way. If the course does not fit the map like that, the
  fit stops; it never prints a Purple Pen course mirrored. An IOF XML file does not say which axis it uses. The
  program tries both readings and takes the one that puts every control on the map. With latitude and longitude
  in the file and a georeferenced map, the coordinates decide. If both readings fit and nothing decides, the
  program takes "up" and warns, because a course near the middle of the map fits both ways. Look at a sheet, then
  confirm the axis in the project file:

  ```toml
  [sources]
  course_y_axis = "up"      # or "down"
  ```

  An IOF XML file that was written downwards and fits both ways prints upside down until you set it. That is the
  one case where the program asks you to look. A Purple Pen project needs no `course_y_axis`. If you set
  `"down"` for a `.ppen` anyway, the program follows it and warns, because the course then prints mirrored.
- **The map scale.** If the course file names a map scale, it must equal the scale of the map. If it differs, the
  fit stops with "the course file is drawn for 1:…, the map is 1:…". Export the courses from the course-setting
  program for the map's scale. The program never rescales positions. A file without a map scale gets an Info line.
  A map that states no scale of its own stops the fit with "the course file is drawn for 1:…, and the map states
  no scale"; set the scale in OOM.
- **The georeference.** If the map is georeferenced in UTM and a control has both a map position and latitude and
  longitude, the program compares them. A control more than 20 m from where its latitude and longitude put it
  stops the fit with "control … lies … m from where its lat/lng put it". Latitude and longitude from a GNSS reading
  in the field are good to 5 or 10 m. A wrong map, zone or datum shifts every control by hundreds of metres. What to
  do depends on the cause:
  - The map's georeferencing is wrong or belongs to another map. Fix it in OOM.
  - The course file belongs to another map. Take the right file.
  - Only the latitude and longitude are wrong or unwanted. Set `course_georef_check = false` under `[sources]`.
    The map positions then place the course alone, and `check` tells you with an Info line that it ignored the
    coordinates.

  Other coordinate systems than UTM are not checked yet; `check` says so as Info.
- **Outside the map.** If no reading of the y axis puts all controls on the map, the fit stops with "only … of …
  controls lie on the map; the course file belongs to another map, uses another origin or another y axis". Check
  that you linked the right course file and the right map. If you set `course_y_axis`, check that it is right.
  Controls that sit up to 10 mm outside the drawn map still count, so a start or finish at the edge of a cut-out
  works.
- **Latitude and longitude only.** A control with latitude and longitude but no map position is placed through the
  map's georeferencing. If the map cannot do that, or you switched the check off, the fit stops with "controls …
  have only lat/lng and cannot be placed", followed by the reason.

When a check fails, `check` and `export` print the error with the file and stop for the whole course file, so a
bad file never produces a sheet. The exit code is 1.

### Course sheets and the overprint

![An A4 portrait sheet with the map, the purple course A with eight controls and numbers, the title block at the top left and the description box at the top right](img/course-sheet.webp)

*The sheet of course "A" (2.4 km, eight controls) at 1:4000 with overprint, numbers, title block and description box. The course was made with freemapper-courseplan 0.14.1. Map: Remo Madella, MOO Challenge Berlin 2025.*

With a course file, `export` writes one PDF per course, or several for a course with map exchanges, instead of one per
layout (see "Export" below). A course
sheet is the layout the course is assigned to, with these changes:

- The map frame centres on the course, or on the part the sheet shows, unless the layout sets `map_frame.centre_map_mm`. The program centres on
  the controls and bends and widens the frame for a special object only if the object still fits. Course sheets are
  usually cut from a larger map, so set `map_frame.crop = true`, as `init --courses` does. A map larger than the
  frame is expected on a course sheet and is only an Info line. A control that lies outside the frame or across its
  edge is a note.
- Unless the course file has appearance settings of its own (see above), the standard applies:
  the program draws the course over the map in purple (35/85/0/0 CMYK in the rule profile) and with the symbol sizes
  that the rule profile sets for the map kind, from ISSprOM 2019-2 and ISOM 2017-2. These are the sizes at the base
  scale (1:4000 sprint, 1:15000 forest). On the sheet they take the size the standard sets for the print scale,
  the course factor: 133 % at 1:3000 on a sprint map, 150 % at 1:10000 on a forest map. That does not depend on the
  scale the map file is drawn at. A forest map drawn at 1:10000 gets 7.5 mm circles at 1:10000 and 5.0 mm circles
  at 1:15000. The summary line names the symbol factor, which is for the map's own symbols.
- The purple has two layers, as the IOF's "Printing and Colour Definitions" (Rev. 4) require. The lower purple
  holds the start, the controls, the legs, the finish, forbidden lines and crossing points. It lies below black,
  brown and blue 100 %, so the map's black detail stays readable over the circle. The upper purple holds the control
  numbers, map exchanges, out-of-bounds areas, forbidden routes, marked routes and texts. It lies over the whole map.
- Both layers are painted in `Multiply` blend mode. The map shows through the purple everywhere, and black under
  the purple stays black. An office printer has no spot colour and no overprint flag, so the PDF has to show the
  result itself.
- The text elements know four more placeholders: `{course}` (the course name), `{length_km}` (the length in
  kilometres, without unit), `{climb_m}` (the climb in metres, without unit) and `{controls}` (the number of
  controls). A placeholder stays empty, with an Info line, if the file has no value for the course or if the sheet
  has no course. For example `"{event} · Course {course}"` names the course in the title block.
  `init --courses` writes `{event} · {course}`. On the sheet of a part, `{course}` is the name with the number of the
  part (`Wende-2`), and the other three have the values of the whole course.
- If the course's assignment names a mask, or the course has white-out areas from Purple Pen, the map is missing
  in the masked area. The overprint and the sheet elements stay (chapter 11).

The program also checks that no sheet element hides part of the course. If a title block, logo, text, scale check
bar, footer line or the description box covers a control, the start or the finish, the check warns and names the
element and the controls. Move the element with its anchor.

### The control description box

A layout element of kind `control_descriptions` shows the control descriptions of the course as the IOF defines
them:

```toml
[[layouts.elements]]
id = "descriptions"
kind = "control_descriptions"
cell_mm = 6.0                        # optional, 4 to 10, default from the rule profile
content = "course_file"              # optional: course_file, symbols, text or symbols_and_text
columns = 1                          # optional, 1 to 4
anchor = { to = "map_frame", corner = "top_right", offset_mm = [2.0, 2.0] }
```

The box is laid out the way Purple Pen lays it out. It shows the event title, the course with its length and
climb, the start, one row per control with number, code and the symbols for the columns C to H, the rows for marked
routes and map exchanges with their length, and the finish. The secondary title of a course from Purple Pen gets
its own row, and a map flip the row 15.6. A map issue point stands before the start with the length of the marked route to it (13.6); on the map it is a bar across that route. If only the beginning of a leg is flagged, its row (13.1) gives the length of that part. If only the end of the last leg is flagged, the finish row has the symbol 14.2. A score course lists its controls the way Purple Pen does: by points, lowest first, and by code where the points are equal or missing. The points of a control go into the column that the course's `score-column` names (A unless it says otherwise; B replaces the code, H the extra text, `none` shows no points), and a control without points leaves it empty. On the map the layout key `score_points` can write the points behind the code.

![A table with the title, course A with 2.4 km, the start, eight rows with number, code and symbol, and the finish row](img/description-box.webp)

*The description box of course "A" with title, length (2.4 km), start, eight controls and finish. Map: Remo Madella, MOO Challenge Berlin 2025.*

The box has a white background and is drawn in Arimo. A cell is 6 mm by default. `cell_mm` sets it from 4 to 10 mm.
The box keeps its size at every print scale, as an element on paper should. If a 1:3000 sheet needs more room for
the map, make the cells smaller.

The box does not appear if it would reach past the page edge, because a cut-off description could hide a control.
`check` warns about that, and about a course where no control has descriptions. A layout without the element
simply has no box, and `check` says so as Info. The same holds for IOF XML. A symbol that the course file's
description standard does not know leaves its cell empty, and `check` names it. The description standards 2004,
2018 and 2024 are read.

#### Texts, text lines and key

The texts you enter in Purple Pen also stand on the sheet (ADR 0097):

- Text lines above and below a control. A line that belongs to the control appears on every course that visits it, a
  line at one visit only there. `|` starts a new line. A printed variation shows the lines of its own route.
- The key at the end of the box, for example "▪ = warehouse", for symbols with a text of their own that Purple Pen
  marks for it. It is left out as soon as the box shows texts.
- Texts for the symbols, when the course is set to "Text" or "Symbols and text" in Purple Pen: "N side of boulder". If
  a control has a description text of its own, that text stands there. Own symbol texts replace the built-in ones.

`content` sets what the box shows for a layout, whatever the course file says: `symbols` for symbols, `text` for texts
in their place, `symbols_and_text` for both. The texts are in the language of the sheet (`lang` under `[event]`), not in
the language that Purple Pen has set for descriptions. If a symbol has own texts only in another language, the
built-in text applies, and `check` says so as Info. A long text is wrapped and made smaller until it fits its row. Look
at long texts of your own in the PDF.

`columns` spreads the rows of a long course over two to four columns side by side. The first columns take the rows left
over by the division. With 6 mm cells the box gets this wide:

| Content | 1 column | 2 columns |
|---|---|---|
| `symbols` or `text` | 48 mm | 100 mm |
| `symbols_and_text` | 78 mm | 160 mm |

### Placing the description per course

The element puts the box in the same place on every course sheet of its layout. If the box covers part of one
course, or map detail the runners need, give that course a row of its own:

```toml
[print]
min_cell_mm = 5.0                    # optional, 4 to 7, default 4

[[description_placements]]
course = "A"
at = "auto"                          # the program finds a spot
fallback = "back"                    # warn, omit or back, default warn
cell_mm = 6.0                        # optional, 4 to 10

[[description_placements]]
course = "B"
at = { to = "map_frame", corner = "top_right", offset_mm = [5.0, 5.0] }
```

| Key | Meaning |
|---|---|
| `course` | the course, named as in the course file. One row per course; a second row is an error. |
| `part` | optional: the row counts only for this part of a course with map exchanges, from 1. One row per part. |
| `at` | `"auto"` (default) or an anchor as for elements (chapter 7): `to` (`page` or `map_frame`), `corner` and `offset_mm`. |
| `fallback` | what `auto` does when no spot is free: `warn` (default), `omit` or `back`. A fixed `at` ignores it. |
| `cell_mm` | the cell size to start from, 4 to 10 mm. Without it the element's `cell_mm` applies, else the 6 mm of the rule profile. |
| `columns` | the number of columns for this course, 1 to 4. Without it the element's `columns` applies, else one column. |

A course without a row prints as before. A row also draws a box on a layout that has no `control_descriptions`
element. For a course from IOF XML, or one without descriptions, the row has no effect. A row for a course the
course file no longer has stays in the file and does nothing.

**Automatic.** With `at = "auto"` the program places the box after the map and every other element. It tries spots
on a 2 mm grid over the whole page, 2 mm in from the edge, the passe-partout included. On a page larger than A2
the grid gets coarser, so that a side has at most 300 spots. A spot is out when the box
would touch a control circle, the start, the finish, a leg, a control number, another element, the footer or the
line of the map frame. A box may lie against the frame line; with `border_mm = 0` it can sit flush against the
frame. Of the spots left it takes the one with the least map ink under the box, weighted by colour
as for control numbers. Map text such as names counts most, so the box avoids it where it can. North lines and the
base area of a sprint map do not count. When two spots tie, the one nearer a corner of the map frame wins. The same
project gives the same spot every time, but the spot moves when the map or the course changes.

Some consequences to know:

- White passe-partout has no ink. If the box fits there, it goes there, even when a spot on the map would also be
  free.
- Masks do not count. Map under a mask counts as ink, although it prints white.
- Because of the 2 mm grid, a box near the right or bottom edge can sit up to 2 mm short of it.

If the box fits nowhere at the start size, the program makes the cells smaller. It tries 7, 6.5, 6, 5.5, 5 and 4 mm,
only the sizes below the start size and not below `[print] min_cell_mm`. At 5 mm and above there is no note. Below
5 mm the box is smaller than the standard allows, and `check` warns. A box with a start size below `min_cell_mm`
prints at that size, with a warning; this happens when the element's `cell_mm` or the 6 mm of the rule profile lies
below `min_cell_mm`. These size notes come only for a course with a row; without one the element's box prints as
before, without them.

`min_cell_mm` is where you decide whether 4 mm is acceptable at all. Berlin and Brandenburg, for example, ask for at
least 5 mm, so a project there sets `min_cell_mm = 5.0`. The program knows no regional rules; the value is your
choice. A row's `cell_mm` below `min_cell_mm` is an error that names both keys.

**When no spot is free**, even at the smallest size, `fallback` decides:

- `warn` prints the box anyway, at the start size, where it covers the least map ink. Course, control numbers and
  elements no longer count there, so `check` warns about each element, control and control number it covers.
- `omit` leaves the box off the sheet. `check` says so as Info.
- `back` leaves the box off the sheet and prints it on a back page. The PDF of the course then has two pages of the
  same size: the sheet, then a white page with the box at the top left (inside the layout's `margin_mm`) and the
  credit line. When the margin is too narrow for the credit line below it, the line sits inside the margin and the
  box stays above it, with smaller cells if need be. With `export --single-file` the back page follows the course's sheet. `check` says so as Info. Print
  the PDF double-sided if the description belongs on the back of the map. Where the back already holds another part of the
  course (after a map flip), `back` acts like `warn`, and `check` says so.

**A fixed position** (`at` with an anchor) is your decision. The box keeps its size and never falls back. If it
reaches past the page edge, the sheet leaves it out, as for the element. If it covers the course or another element,
`check` warns.

The command `descriptions` shows and writes the rows:

```sh
freemapper-print descriptions examples/rummelsburg-competition-courses
freemapper-print descriptions set examples/rummelsburg-competition-courses --course Kurz --at auto --fallback back
freemapper-print descriptions set examples/rummelsburg-competition-courses --course Mittel --at top_right:5,5:frame
freemapper-print descriptions accept examples/rummelsburg-competition-courses --course Kurz
```

`descriptions` alone (or `descriptions list`) prints one line per course with its row, where the box went, its
cell size and the notes about the box, for example:

```text
Course "Kurz" (position automatic, fallback back): box 48.3 by 48.3 mm at 360 mm, 12 mm from the top left of the page, cells of 6 mm.
Course "Mittel" (position at the top right corner of the map frame, 5 mm and 5 mm inward, fallback warn): box 48.3 by 66.3 mm at 356.7 mm, 15 mm from the top left of the page, cells of 6 mm.
Course "Lang": no placement row, so the layout's control_descriptions element places the box.
```

These lines come from a copy of the example `rummelsburg-competition-courses` after the two `set` commands above
(the commands change the project file, so try them on a copy). Both boxes have the 6 mm cells of the rule profile
and are 48.3 mm wide.

`--course` limits it to one course, with all its parts if it prints in parts, or to one part. The position is the top left corner of the box, in mm from the top left of the
page, to 0.001 mm. A box that `warn` put down says so in its line. A project folder named `list`, `set` or `accept`
needs `./` in front (`descriptions ./set`), or the command takes it for the subcommand.

`descriptions set` writes the row of `--course`. `--at` takes `auto` or `CORNER:X,Y`, with `:page` (default) or
`:frame` for the map frame after it; X and Y are mm inward from the corner, and without them the box sits on the
corner itself (`top_right`, `top_right:frame`). The corners are `top_left`, `top`,
`top_right`, `left`, `centre`, `right`, `bottom_left`, `bottom` and `bottom_right`. `--fallback` takes `warn`,
`omit` or `back`, `--cell-mm` a size from 4 to 10, `--columns` a number from 1 to 4. Options you leave out keep their value; a new row starts with
`auto`. `--dry-run` prints the row and what would change, with every check of the write, and writes nothing.

`descriptions accept` keeps the spot that `auto` found: the row gets a fixed `at` at the nearest page corner and, as
`cell_mm`, the size the program used. A size under `min_cell_mm` stays out of the row, because a row's `cell_mm`
under the minimum is an error; the fixed box takes the same start size from the element or the profile. The sheet looks the same, but the box no longer moves when the map or the
course changes, and you can move it yourself from there. The fallback stays. The command refuses when the course
has no row, when its row is fixed already, or when `auto` found no free spot. `--dry-run` prints the row it would
write.

Like `numbers accept`, both commands change only their row and keep the rest of the file, comments included. A new
row goes to the end of the file. The exit code is 0 when the row is written (or, with `--dry-run`, worked out), 2
when the command line is wrong, the course is unknown, the project has no course file or `descriptions accept`
finds nothing to accept (as `numbers accept` without a proposal), and 1 when the project cannot be loaded or
written.

### Number positions

Where a control number sits matters on a crowded sprint map, and several people may want to decide. The program
looks at five levels, and the more specific one wins:

1. Automatic placement. It applies only to a numbered control for which the course file gives no position.
2. The course file. Purple Pen stores the position per course, relative to the control. For a `.ppen`, the
   program converts the offset at the course's print scale and with Purple Pen's setting for scaling course
   objects ("Scale sizes of items"). For IOF XML, it takes `MapTextPosition`.
3. A correction for the layout: a `[[numbers]]` table with `layout`.
4. A correction for one course: a `[[numbers]]` table with `course`. For a course with map exchanges it counts on the
   sheet of every part that shows the control.
5. A correction for one part of a course: a `[[numbers]]` table with `course` and `part`.

A correction names the control, a direction in degrees (0 is east, counter-clockwise) and optionally a gap:

```toml
[[numbers]]
control = "49"
course = "A"
direction = 161.0
gap_mm = 0.5
```

The gap is the shortest distance in mm at the base scale between the outer edge of the circle line and the
number's box. It grows with the course factor like the circle, so a number keeps its look at every print scale. A `gap_mm` lies
above 0 and at most 10 mm. Without it, the correction keeps the gap of the level below. `numbers accept` also writes
a `[numbers.base_seen]` table with the position the file had when you made the correction.

The rule profile sets the range in which a gap should lie. In `iof-print` it is 0.5 to 5 mm. A number outside the
range prints where it is, and `check` warns. A profile rule with only a minimum makes automatic placement keep to
that gap, as freemapper-courseplan does; `check` then accepts any larger gap up to 10 mm.

When the program places a number itself, it follows four rules. The user rules of orienteering come first:

1. The number covers no point symbol and no line symbol of the map. This rule is hard.
2. The number goes behind the control, in line with the leg that comes in. For the first control that leg comes
   from the start.
3. If the box behind the control would come within half a line width of the outgoing leg, the number goes on the
   outer bisector, between the two legs on their outer side.
4. If the preferred place is blocked, the free place that deviates least from it wins.

![A detail of the sheet with controls 4, 5 and 6, their circles, the purple legs between them and the numbers beside them](img/course-detail.webp)

*Controls 4 to 6 of course "A" with circle, leg and number. Map: Remo Madella, MOO Challenge Berlin 2025.*

The program never moves a number on its own. It prints where the level puts it, and `check` scores every number
against the overprint, the sheet elements, the edge of the map frame and the map's own symbols. If a number lies
on one of them, the note names what it covers (map symbols by their code) and proposes a direction and a gap.
Where no place is free, the proposal is the least covered one.

The search has a limit per sheet: 2 million candidate positions, and 200 million for all sheets of one course
file, shared equally. Real courses stay far below it. A sheet that reaches it says so in a note; the numbers the
search did not get to stay where their level puts them, and their conflicts come without a proposal.

To take a proposal:

```sh
freemapper-print numbers accept citysprint --course A --control 49 --sheet
```

`--sheet` makes the correction for this course (level 4), or for a part when `--course` names one (level 5). Other
variations of the course and other courses of the same name share it. `--layout-wide` makes it for every course that
prints on the course's layout (level 3). Exactly one of the two is needed. Without `--direction` and `--gap`, the
command takes the proposal from `check`. With both, it writes your values. If `check` has no proposal because the
number has no conflict, the command stops and asks for the two values.

The proposal was found on the sheet of the course you name. With `--layout-wide` and no values of your own, the
command draws every other course on that layout that prints the number with the correction added, and writes it
only when none of them gets a conflict there. Otherwise it names those courses and stops with exit code 2. Use
`--sheet` to correct the course you named instead of the whole layout, or give `--direction` and `--gap` for all of them.

`numbers accept` appends a `[[numbers]]` table to the end of the project file as text. Everything before it stays
as it is, comments included. The new lines end like the file's (CRLF or LF), a project file that is a link is
replaced by a regular file (the link's target keeps its content), and the file keeps its permissions. It then
loads the file again, and if that fails, it restores the old content. It
refuses a second correction for the same control and scope. To change one, edit the file. Afterwards run `check`
to see the result.

### Export

```sh
freemapper-print export citysprint
freemapper-print export citysprint --course A --course B
freemapper-print export citysprint --single-file
freemapper-print export citysprint --layout a4-4000
```

With a course file, `export` writes one PDF per course or part into the folder `out`, named after it: `A.pdf`.
A course with map exchanges gives several PDFs, and the two sides of a map flip share one (see "Map exchanges and map
flips" below).
Characters that a file name cannot hold become `-`. Names that differ only in case get " (2)".

- `--course <NAME>` exports only the named course. It can be repeated. A name the file does not have is an error
  that lists the courses it does have, with exit code 2. For a course with forks or loops it exports the chosen
  variations, and `--course "<NAME> <CODE>"` exports one variation. For a course that prints in parts it exports all
  parts, and `--course "<NAME>-<N>"` exports part N.
- `--variant <CODE>` exports only these variations of the one course that `--course` names (see "Forks and loops"
  below).
- `--single-file` writes all courses into one PDF, one page per course or part, each on the paper of its layout. The file
  is named after the event title with " - all courses" ("- alle Bahnen" on German sheets). It cannot be combined
  with `--layout`. A course whose description goes on a back page takes two pages there, as in its own PDF.
- `--layout <ID>` exports a layout as before, without any course, the map alone with title and scale check bar.
  With a course file it cannot be combined with `--course` or `--single-file`.
- `--out-dir` works as before.

A project without a course file exports exactly as in chapter 5.

### Forks and loops

A Purple Pen course with forks or loops (Purple Pen calls them variations) stands for many routes. A fork lets
the runner take one of its branches; a loop sends the runner round every branch, in some order. Each route through
the course is a variation, named by its code: the letters of the branches it takes, in running order. The program
gives the letters by Purple Pen's rule (`A` to `Z`, then `a` to `z`), so the codes match Purple Pen's.
Upper and lower case count. A course "Gabel" with one fork of two branches has the variations `Gabel A` and
`Gabel B`; a loop of three branches gives six orders, `ABC` to `CBA`.

Only the variations you choose print. A course without a choice is left out, and `check` says how many variations
it has, lists their codes (when there are at most 50) and names the ways to choose. For each such course `check`
also prints a line with the count, the variations that print and the first codes:

```text
Gabel: 2 variations; printed: none; first codes: A, B
```

There are three ways to choose:

1. On the course's `[[assignments]]` row in the project file:

   ```toml
   [[assignments]]
   course = "Gabel"
   layout = "a4-4000"
   variations = ["A", "B"]
   ```

   Over MCP the tool `set_variations` writes this key. The codes belong on the row of the course itself. A row
   for a variation, such as `course = "Gabel A"`, has no effect, and `check` warns about it
   (`stale_variation_row`), as it does about `variations` on a course without forks or loops (`stale_variations`).

2. From a team table. For a relay, Purple Pen's IOF XML 3.0 export says which team runs which variation on which
   leg. Name that file under `[sources]`:

   ```toml
   [sources]
   map = "map.omap"
   courses = "courses.ppen"
   assignments = "teams.xml"
   ```

   Every variation a team runs counts as chosen. The program reads the file again on every `check` and `export`,
   like the course file. Codes from the row and from the team table add up: first the row, then the team table
   in its order, each code once.

3. On the command line, for one export:

   ```sh
   freemapper-print export relay --course Gabel --variant B --variant A
   freemapper-print export relay --course "Gabel A"
   ```

   `--variant` names codes of the one course that `--course` names. It needs exactly one `--course`, can be
   repeated, and replaces the codes of the project file and the team table for this export. `--course "Gabel A"`
   exports that one variation, also when the project file does not choose it. If the course file has a plain
   course named "Gabel A", `--course` takes that one. `--course Gabel` alone exports the variations chosen for
   the course, in the order chosen. If none is chosen, that is an error with exit code 2 that names the count and
   the first codes. Over MCP, `export_project` takes `variants` with exactly one entry in `courses`, and
   `courses` takes `"Gabel A"` too.

Each chosen variation prints as a course sheet of its own, named `<course> <code>`: in the title block
(`{course}`), in the file name (`Gabel A.pdf`) and in the lines of `check` and `export`. Its control numbers and its
control description follow its own route, and `{length_km}` is the length of its legs. With `--single-file` the
pages of a course's variations follow the order chosen. Two codes that differ only in case, such as `Ab` and
`AB`, get two files, the second with " (2)".

A variation has no rows of its own in the project file. The assignment (layout and mask), the placement of the
description and the number corrections of the course apply to every variation of it. A command that writes such a
row writes the course's row, also when you give it a variation:

- `numbers accept --course "Gabel A" --control 32 --sheet --direction 90 --gap 1` writes the correction for
  course "Gabel", so it applies to every variation that visits control 32. A correction for a control that a
  variation does not visit has no effect on its sheet, and `check` says so as Info.
- `masks window --course "Gabel A" --assign` builds the windows around the controls of variation A and gives the
  mask to course "Gabel", so `Gabel B` prints with the same windows. If B visits a control outside them, `check`
  reports it as a control under the mask; add a window for it to the `[[masks]]` table by hand (chapter 11).
- `descriptions set`, `masks corridor --course` and `assign_mask` also take the course name itself. `numbers
  accept`, `descriptions accept` and `masks window` work on a sheet and take a variation. A variation that the
  project file does not choose gets its sheet for that one command, as with `export --course "Gabel A"`. Given
  the course name itself, they stop with exit code 2 and name its first codes. `descriptions --course Gabel`
  lists the variations chosen for the course.

`init --courses` and `init --update` write an assignment for a course with forks or loops as for any other
course, without `variations`. Add the codes yourself.

What happens when a choice does not fit:

- A code in `variations` that the course does not have is an error. `check` reports it as an error, and `export`
  writes nothing and ends with exit code 1, also when `--course` selects another course, because the project file
  itself is wrong. The message lists valid codes. The same holds for more than 500 chosen variations of one
  course, and for a variation whose name another course of the file already has; rename one of them in Purple
  Pen.
- A code from the team table that the course does not have is a warning. The export goes on, and `check` ends with
  exit code 1, because a team may run a variation that has no map. Usually the team table is older than the course
  file; export it again from Purple Pen. Rows of the team table that give no variation (a name without a code, or
  a course the file does not have) are a warning too, with their number and the first ten names. Course families
  in the team table that the course file does not have give one Info line, which names the first ten.
- `--variant` with a code the course does not have, on a course without forks or loops, with a variation such as
  "Gabel A" in `--course`, or without exactly one `--course` ends with exit code 2.

A course prints at most 500 variations per run, and all courses together at most 2000. More than 2000 is an
error: nothing of it prints, and `export` stops. Purple Pen's own sample files are the test of the letters.
A course whose forks or loops have a shape these samples do not show, such as a loop inside a loop, is left out
with a note that names the shape, and so is a course whose structure the program cannot follow. The other courses
print. Choosing all variations at once is not possible; give the codes. Purple Pen's random assignment of
variations to relay teams is not built in; it comes from the team table or not at all.

The notes about courses with forks or loops, with their `kind` for `--json` and MCP:

| `kind` | Severity | Meaning |
|---|---|---|
| `course_variations` | warning | No variation of the course is chosen, so it does not print. |
| `course_variations_unreadable` | warning | The program cannot read the course's forks or loops; the reason follows. |
| `variation_unknown` | error | The project file chooses a code the course does not have. |
| `variation_too_many` | error | More than 500 variations of one course are chosen; none of them prints. |
| `variation_assignments_unmatched` | warning | The team table assigns a code the course does not have. |
| `variation_family_unknown` | info | The team table names courses that are not courses with forks or loops in the course file; one note names the first ten and counts the rest. |
| `variation_team_rows_unmatched` | warning | Rows of the team table give no variation: a course name without a code, or a course the file does not have. |
| `variation_too_many_in_all` | error | More than 2000 variations are chosen over all courses together; none of them prints. |
| `variation_name_taken` | error | A variation has the name of another course of the file. |
| `variation_control_not_visited` | info | A number correction of the course names a control this variation does not visit. |
| `stale_variation_row` | warning | A row of the project file (`[[assignments]]`, `[[numbers]]`, `[[description_placements]]`) names a variation; it has no effect. Write it for the course. |
| `stale_variations` | warning | The assignment of a course without forks or loops lists `variations`; they have no effect. |

### Map exchanges and map flips: parts of a course

In Purple Pen a course can contain map exchanges (the runner takes a new map) and map flips (the runner turns the map
over). The program divides such a course there and prints one sheet per part. Each sheet shows only its own controls and
legs, its own section of the map and its own control description, so nobody sees a later part early. This needs no
setting. It applies to `.ppen` files; IOF XML has no exchanges, and score courses are not divided.

A part is named after its course and its number, `Wechsel-1` and `Wechsel-2`. A part of a variation is named
`Gabel A-2`. Parts count from 1. `init` writes one `[[assignments]]` row for the whole course.

**What a sheet shows.** The control numbers run on: when part 1 ends at control 5, part 2 begins at control 5, and its
next control is number 6. The control where the map is exchanged is on both sheets. A map exchange can also be a point
of its own, away from any control. The sheet that ends there does not show that point, only the marked route to it, and
the next sheet begins there with the start triangle. The map frame centres on the part. If Purple Pen is set to show the
finish on a part, the sheet shows it and keeps room for it. Special objects that Purple Pen limits to a part print on
that part only. The header of the control description, `{length_km}`, `{climb_m}` and `{controls}` have the values of
the whole course.

**Which files come out.** The two sides of a map flip belong on one sheet of paper, so they share a PDF of two pages.
At a map exchange the runner gets another sheet, and that gets its own PDF:

| Course | Files |
|---|---|
| "Wechsel" with one map exchange | `Wechsel-1.pdf`, `Wechsel-2.pdf` |
| "Wende" with one map flip | `Wende.pdf`: page 1 is part 1 (front), page 2 is part 2 (back) |
| "Dreifach": exchange, then flip | `Dreifach-1.pdf` and `Dreifach-2+3.pdf` with two pages |
| "Doppelwende": two flips in a row | `Doppelwende-1+2.pdf` with two pages and `Doppelwende-3.pdf`; `check` warns, because a sheet of paper has only two sides |
| Variation "Gabel A" with one map exchange | `Gabel A-1.pdf`, `Gabel A-2.pdf` |

`check` and `export` list the files of each divided course as Info. An export with `--course` lists only the courses and
files it writes. If the course file has another course whose name is the name of a part, that course keeps the file name
and the part gets " (2)".

**Printing double-sided.** Print the PDFs with two pages double-sided at actual size (chapter 9), and the others
single-sided. The printer dialog sets on which edge the sheet turns; test it with one sheet. Both sides need the same page size and orientation. With `orientation = "auto"` the program picks one
orientation for both; if you give the two parts layouts that differ, `check` warns.

With `--single-file` the parts are pages one after another. Print that file double-sided only when every sheet of paper
in it is a front and back pair; otherwise export separate PDFs. After an odd number of pages, the front of a pair lands on
the back of another sheet. An even number can go wrong too: when "Wechsel" comes before "Wende", part 2 of "Wechsel" lands
on the back of its part 1.

After an update from version 0.22.1 or older, the folder may still hold the `Wechsel.pdf` of an earlier export. It shows
the whole course, and the program does not remove it. Delete it, so that nobody prints it.

**Rows for one part.** Without further rows, every part uses the rows of its course. To treat one part differently, add
`part`:

```toml
[[assignments]]
course = "Wechsel"
layout = "a4-4000"
mask = "forest-edge"

[[assignments]]
course = "Wechsel"
part = 2
layout = "a3-4000"
no_mask = true

[[numbers]]
course = "Wechsel"
part = 2
control = "33"
direction = 90.0

[[description_placements]]
course = "Wechsel"
part = 2
at = "auto"
```

- `course` is the whole course, never `"Wechsel-2"`. For a course with forks or loops, a row with `part` counts for that
  part of every variation.
- A row with `part` replaces the row of the course for this part. Keys are not combined, so repeat what should stay.
  Only the mask carries over: without `mask` the part keeps the mask of the course, and `no_mask = true` takes it away.
  White-out areas of the course file still apply then.
- For a number correction, the part comes before the course and the course before the layout.
- `variations` and `split` belong in the row of the course. In a row with `part` they are an error, and so are `no_mask`
  without `part` and `no_mask = true` together with `mask`.
- To centre a part differently, give it a layout with `map_frame.centre_map_mm`. The program does not read the print
  areas from Purple Pen.

**One sheet as before.** `split = false` in the row of the course prints the whole course on one sheet:

```toml
[[assignments]]
course = "Wechsel"
layout = "a4-4000"
split = false
```

**Naming a part in a command.** `--course` takes the course or one part:

```sh
freemapper-print export citysprint --course Wechsel       # all parts
freemapper-print export citysprint --course Wechsel-2     # part 2 only
freemapper-print export relay --course "Gabel A-2"        # part 2 of variation A
```

One side of a flip pair, exported alone, goes to a file of its own (`Wende-2.pdf`) and leaves `Wende.pdf` as it is.
`--variant` takes only whole variations and exports all their parts. Beside it, `--course` names the course with forks or
loops; a part or a variation there (`--course Wende-1 --variant B`) ends with exit code 2.

`masks window`, `numbers accept` and `descriptions accept` work on one sheet and need a part. Given the whole course, they
stop with exit code 2 and name its parts. `descriptions set` and `masks corridor` take both. A command that is given a
part writes a row with `part` and leaves the row of the course as it is.

If the course file has a real course "Wechsel-2", that name always means the real course. Part 2 of "Wechsel" still
prints with `--course Wechsel`. Write its rows by hand, or use the editor (chapter 12), which tells the two apart. When a
number on that part needs a better place, the note gives the `[[numbers]]` row to write.

**Limits.** One run prints at most 50 parts of a course and 2000 parts in all. A course beyond that prints whole on one
sheet, with a warning. A map exchange at the very first stop divides nothing.

The notes about parts, with their `kind` for `--json` and MCP:

| `kind` | Severity | Meaning |
|---|---|---|
| `course_parts` | info | The course prints in parts; the note lists the files. |
| `parts_too_many` | warning | The course has more than 50 parts, or the run more than 2000, so it prints whole. |
| `part_flip_page_differs` | warning | Front and back have different page sizes or orientations. |
| `part_flip_third_side` | warning | A map flip follows a sheet that is printed on both sides already, so a new sheet begins. |
| `part_back_taken` | warning | The description finds no spot and should go on a back page, but the back holds another part. `warn` applies. |
| `part_mask_uncovers` | warning | The mask of the part shows the map at a control, the start or the finish that only other parts visit. |
| `stale_part_row` | warning | A row names a part the course does not have, or a course that prints whole; it has no effect. |

### Starting from a course file: `init --courses`

```sh
freemapper-print init citysprint --map rummelsburg.omap --title "Stadtsprint Rummelsburg" --courses courses.ppen
```

`init` reads and fits the course file first. A file that does not fit the map stops `init` before it writes
anything. For a `.ppen` it then creates one layout per print scale in the file, an assignment for every course, a
description box in the top-right corner of the map frame, and `map_frame.crop = true`. A course without a print
scale takes the map scale. For IOF XML it creates one layout at the map scale and no description box, because the
format has none. Each layout id names its print scale, such as `a4-4000`. In both cases the title block starts
with `{event} · {course}`, so that each sheet names its course. `init` says where each value came from and names
the course file as the project file does, relative to the project folder.

For an IOF XML file, `init` also copies the event date and the organiser, if the file names them, into `[event]` as `date` and `organiser`, so that `{date}` and `{organiser}` are filled. A `.ppen` file has neither. Only `init` copies them; later changes in the course file do not reach the project.

Treat the file as a start. `init` picks paper and passe-partout for the layout as a sheet of its own; whether
each course fits the frame shows in `check`. Change paper and passe-partout to your liking, then run `check`. For
an IOF XML file the first `check` may report the assumed y axis; confirm it as described above.

### Updating a project after the course file changed: `init --update`

```sh
freemapper-print init citysprint --update
```

Run this when the course file has a new course, also one at a new print scale. `--update` reads the course file
named under `[sources] courses`, adds what is missing and writes nothing else:

- a layout for each print scale of the file that no course layout of the project has, built as `init --courses`
  builds it (fitted paper and passe-partout, `crop`, a description box unless the file is IOF XML). A course layout
  is a layout with `crop = true`. The layout a plain `init` writes at the map scale and the layouts from paper
  frames are not made for courses, so they do not count. The id is `<paper>-<scale>`, with `-2`, `-3` appended
  when it exists;
- an assignment for each course that has none, to the course layout with its print scale. If two course layouts
  have that scale, the first one in the file wins;
- `[sources] courses`, when the project had no course file and you gave one with `--courses`.

Existing layouts, hand edits, comments, assignments, masks and the map path stay as they are, byte for byte. If
there is nothing new, the command says so and exits 0.

The report lists the layouts and assignments added, the course file entered under `[sources]` if it was, and the
number of courses that were assigned already. A course that is assigned stays as it is, also when its print scale
in the file changed. The report notes that as a stale entry, together with an assignment for a course the file no
longer has. The command removes and changes none of them. To give a course with a changed scale the layout of its
new scale, delete the course's `[[assignments]]` table in the project file and run `--update` again. Delete an
assignment for a course that is gone the same way.

`--dry-run` does every step except the write and reports what would be added. `--map`, `--title` and `--kind` are
refused with `--update`, and so is `--dry-run` without it (exit 2). The report goes to stdout, the progress lines
to stderr. The results of plain `init` and `frames` still go to stderr.

The course file is the one in the project. `--courses` is optional: a project without a course file takes the
given one into `[sources]`, and the same file is accepted. A different file is refused with exit 2, because
replacing the course file is your decision. To switch files, edit `courses` under `[sources]` in the project file
and run `--update` again. If the project's course file is gone and you give another one, the command says so and
asks you to edit `[sources] courses`. Exit codes: 0 when it worked or nothing is new, 1 when the project or the
course file cannot be loaded or the write fails, 2 for a wrong command line or a different course file.

Before the first write the program tries every edit in memory. A project that writes `layouts`, `assignments` or
`sources` as an inline array or table instead of tables of their own cannot take them; the command then stops
before it writes anything and names what to change by hand. A failure after the first write is rare (a full disk,
or someone else changing the file at the same moment). The message then says what was written. The file still
loads, and once the cause is gone a second run adds what is missing. The program never overwrites a table that
exists: if the file changed in between, it stops.

### Checking courses

`check` goes through every course. For each it prints one line with the layout, the paper, the print scale, the
map scale and the factors, followed by the notes. Then it checks each layout as a sheet without course, as
`export --layout` writes it. Notes about the course file itself, from reading and fitting it, come once before the
first course. The last line reads "Checked 3 courses and 2 layout sheets, no notes." or "With notes: 1 of 3
courses, 0 of 2 layout sheets." The exit code is 0 when nothing needs your attention (Info lines do not count) and
1 otherwise. A script can run `check` before `export`.

The notes and what to do are in chapter 10.

## 9. Printing at the right scale at home and in a copy shop

An orienteering map must have the scale printed on it. The PDF from freemapper-print has it exactly: 1 mm on
the paper is the ground distance the print scale sets. Whether the printout keeps it is decided in the print
dialog.

### Creating the PDF

For an event, `export` writes the PDFs (chapter 5). For a quick print of the bare map without a project file
there is `render`:

```sh
freemapper-print render rummelsburg.omap --out rummelsburg-4000-a4.pdf --paper a4
```

Without `--scale` the program prints at the scale of the map. `--scale 3000` prints at 1:3000. Choose A4 or A3
(`--paper`) and, if needed, the orientation (`--orientation`). With `auto` the program takes the orientation
that cuts off less of the map. `render` leaves 5 mm free on every side and prints neither title nor scale check
bar. It does print the footer: the copyright lines from the map notes and the credit line, in the program
language, on a white box in the bottom-left corner of the printable area. The 5 mm margin is too narrow for
them below the map. If the box covers part of the map, `render` says so; a project with a wider passe-partout
puts the footer below the map. First the program writes a line with the paper, the print scale and the factors,
then come notes and a reminder to print at actual size.

![An A3 landscape page with the whole map of Rummelsburg in the middle and the credit line in small type at the bottom left](img/render-map.webp)

*Output of `render` for the Rummelsburg map: A3 landscape at 1:4000, the whole map on one page. Map: Remo Madella, MOO Challenge Berlin 2025.*

A course sheet comes from `export` too (chapter 8). It has the same scale rules as a layout sheet. A course sheet
shows the map in the map frame, with the course overprint in purple over it, the description box and the sheet
elements. If the course has a mask for window or corridor orienteering (chapter 11), the paper stays white in the
masked area; the program still prints the overprint, the description box, the title, the scale check bar and the
footer in full. Printing works the same. In a PDF from
`--single-file`, each page has the paper of its own layout, and the print dialog must print every page at actual
size.

### Printing at actual size

Open the PDF and choose 100 % or "Actual size" in the print dialog. Switch off "Fit to page" and "Shrink to
printable area". Any other setting changes the scale, and the map is no longer right. In a copy shop, say the
same: no scaling, 100 %, paper as in the PDF.

### A4 or A3

If the map is larger than the map frame (for `render`, the page less 5 mm on each side), the program cuts it
off and tells you, for example:

```
Warning: the map does not fit on the page. It is 4.0 mm too tall for the printable area. Try A3 paper, or ...
```

The number says by how many millimetres the map extends beyond it, both sides together. It is measured on what
would actually print, with line widths, point symbols and texts. The map is not shrunk, because that would falsify
the scale. You can take larger paper (A3), a print scale with a larger number, or in a layout choose the part of
the map with `centre_map_mm` and mark the cut as intended with `map_frame.crop = true` (chapter 6). If you chose
the orientation yourself, the message also names the other one. The PDF is written even with an overflow, so you
can see what is missing.

### How large the symbols are

The specification for the map kind sets the symbol sizes for a base scale: 1:4000 for sprint maps (ISSprOM),
1:15000 for forest maps (ISOM). A larger print enlarges everything by the same ratio, the terrain and every
symbol. A sprint map at 1:3000, which the standard recommends for the youngest age groups, has its symbols at
133 %: a small footpath is 0.36 mm wide instead of 0.27 mm. A forest map grows to 150 % at 1:10000, 200 % at
1:7500 and 300 % at 1:5000. The map needs correspondingly more paper.

![Two map sections side by side, 1:4000 on the left and 1:3000 on the right; symbols and lines are larger on the right](img/scale-comparison.webp)

*The same spot on the map at 1:4000 (left) and 1:3000 (right), each 80 mm × 60 mm from an A4 sheet at actual size. Map: Remo Madella, MOO Challenge Berlin 2025.*

The standards foresee no print smaller than the base scale. The program prints it anyway, for example a sprint
map at 1:5000. The symbols then keep their 1:4000 size and only the terrain shrinks. The program warns:

```
Warning: 1:5000 is not a standard scale for sprint maps. The map is reduced and the symbols keep their 1:4000
size. Use this print for training only.
```

A scale with no row in the standard's table, such as 1:2000 or 1:12500, is not standard either and carries the
same warning with different wording: the symbols grow there by the same rule the standard follows (base scale
divided by scale, at most four times, never below their size at the base scale). freemapper already draws its
maps at any scale of this range with the enlarged symbols. When printing, the program takes the enlargement at
the print scale divided by the one at the map scale as the factor, so it never enlarges the symbols twice: a
sprint map drawn at 1:2000 prints at 1:2000 with symbol factor 1 and at 1:4000 with 0.5. A scale outside the
range of the map kind is refused, and the message names the range.

For this the program needs the map kind (sprint, schoolyard, forest). `render` tells it from `freemapper.toml`
or from the map file, or you give it with `--kind`. In a project it is `map.kind`.

### Checking the scale with a ruler

A layout shows a scale check bar when it has a `scale_check_bar` element (chapter 7). `init` adds one, and
`check` reports a layout without it. Put the ruler on the bar: with "200 m = 50 mm" it
must be exactly 50 mm long. `render` prints no bar. Then measure between two points whose distance you know,
such as two building corners or the ends of a straight stretch of street. For 100 m your ruler should show:

| Print scale | 100 m on the map |
|---|---|
| 1:4000 | 25 mm |
| 1:3000 | 33.3 mm |

If the value is off, the printer has scaled. Check the print dialog. The examples
[examples/gleisdreieck-scales](../../examples/gleisdreieck-scales/README.en.md) and
[examples/rummelsburg-competition-layouts](../../examples/rummelsburg-competition-layouts/README.en.md) each show
one map at 1:4000 on A4 and at 1:3000 on A3.

### Notes about printing the map

These notes come from `render`, `check` and `export`:

- "not drawn because the symbol is unknown or hidden": objects whose symbol the map file hides or does not
  know. They are missing in the PDF.
- "simplified or cut short": an object needs more drawing work than the program allows per object. It
  appears simplified or cut off.
- "not drawn because the page reached its drawing limit": the whole page needs more drawing work than the
  program allows per page. Only broken or deliberately overloaded files get there.
- "not drawn because the program does not know their object type": the file holds objects of a kind OOM does
  not write. They are missing in the PDF.
- "drawn without an area pattern whose spacing is below 0.05 mm or not a number": the map file asks for an
  area pattern denser than 0.05 mm or with invalid numbers. The program leaves the pattern out and prints
  the rest of the area.
- "Note: ... The map kind comes from the map file instead.": the `freemapper.toml` next to the map is broken.
  The program then takes the map kind from the map file. A map kind the program does not know is no error:
  the map file decides then too, without a note.
- "the font Arimo replaces ...": the PDF contains only the Arimo font. The program replaces the other fonts of
  the map and of the texts from Purple Pen with it.
- "the embedded font has no glyph for these characters, so they are missing in the PDF": a character of the map
  is not in Arimo and is not printed.
- "the footer with the copyright and credit lines sits on a white box … and covers part of the map" (`render`
  only): the footer lies on the map in the bottom-left corner. Use a project to put it below the map.
- `render` prints freemapper's information block (title, scale, scale bar, credits) only with
  `--show-sheet-objects`. At another print scale it scales with the map, so a scale printed in it can be wrong.
  North lines belong to the map and are in the PDF unless a training view (`--view`) leaves them out.

## 10. Messages and what to do

This chapter explains the notes about the sheets of a layout and of a course. The notes about printing the map
itself are in chapter 9. None of them stops the export, except the lines starting with "Error:" about the variations a
project file chooses (see "Notes about courses"). Each line that starts with "Note:" or "Error:" makes `check` end
with exit code 1; a line that starts with "Info:" does not.

| Note (shortened) | Meaning and fix |
|---|---|
| "the map does not fit on the page. It is … too tall/too wide …" | The map is larger than the map frame and is cut. A3, another scale, a narrower passe-partout, or `centre_map_mm` for the part you want. If the cut is intended, set `map_frame.crop = true`. |
| "Info: the map is … for the map frame and is cut there on purpose" | For information only: the layout has `map_frame.crop = true`. |
| "the passe-partout is too narrow for the footer …" | The footer sits on a white box inside the map. Raise `margin_mm`, shorten `print.copyright`, or place the lines elsewhere with `copyright_line`/`credit_line`. |
| "the footer … at the bottom left covers part of the element …" | The footer and its white box overlap an element in the bottom-left corner, below or inside the map frame. Move the element, or move the footer lines with a `copyright_line` or `credit_line` element. The note names what the footer holds: copyright lines, the credit line or both. |
| "the credit line element … would not lie wholly on the page" | The `credit_line` element would reach past the page edge, so the credit line stays in the footer. Check its anchor, offset and `size_pt`. |
| "the footer … reaches past the page edge" | The footer extends beyond the sheet. Check the passe-partout and the copyright lines. |
| "the element … reaches past the page edge" | Check the element's anchor and offset; make a logo narrower if needed. |
| "the element … hangs on the page and covers part of the map frame" | An element hung on the page (`to = "page"`) lies over the map. Move it onto the passe-partout, or hang it on the map frame if it is meant to sit on the map. |
| "the paper is larger than A3" | Only for a paper above A3 (A2) or a `page_mm` larger than A3. A print shop takes it; an office printer does not. |
| "layout … lacks a text with {print_scale} …" | No sheet element shows the scale or the contour interval, or `map.contour_interval_m` is missing. Add a title block or text with the placeholder, or set the value. |
| "layout … has no scale check bar" | The layout shows no `scale_check_bar` element. Add one (shared or in the layout), so a ruler on the printout shows whether the printer scaled it. |
| "Info: the map has no north lines, so … lines were added" | For information only, see chapter 6. `north_lines = "never"` turns it off. |
| "… neither north lines nor a usable line symbol 601 …" | The map has no symbol for north lines. The program draws plain black 0.14 mm lines over the map, on top of everything. Better: draw north lines in OOM. |
| "layout … shows … of … copyright lines" | More than six copyright lines. Merge them in `print.copyright`. |
| "the copyright line '…' is wider than the map frame and is cut short" | Shorten the line in the map notes or in `print.copyright`, or split it in two. |
| "the logo … is left out: …" | The file is missing, broken, too large, or an SVG with parts that are not allowed, or the sheet already holds 50 megapixels of logos or used up its SVG budget; the reason follows. See "Logo" in chapter 7. |
| "the logo … is drawn simplified: …" | A gradient, transparency, dashes or a clip path in the SVG. The logo prints, but not quite as in the drawing program. |
| "the text … contains {…}, which is no placeholder" | A typo in a placeholder. The list is in chapter 7. |
| "layout … hides the map part …, but the map has no part of that name" | Write names in `hide_parts` exactly as in OOM, upper and lower case included. |

Errors in the project file stop `check` and `export`. The message names file, line and column and the key, for
example ``freemapper-print.toml:24:1: field `layouts[1].elements[0].width_mm`: a logo needs a `width_mm` ``. For a
missing key the line is that of the table it belongs in. These messages are in English for now, except the one
about `hide_parts = ["base"]` (see "The base area of sprint maps" in chapter 6), which comes in German too. The rules for masks and their
messages are in chapter 11.

### Notes about OCAD files

These notes come from reading an `.ocd` map. They concern the file, not a sheet, so `check` prints them once, before
the notes of the layouts, and `export --json` puts them first in `notes`. In `check --json` they are in `map_file`.
`init` does not print them. Each line that starts with "Note:" makes `check` end with exit code 1; a line that starts
with "Info:" does not. The symbol numbers are the ones OCAD shows, such as `704.001`; "graphics" and "images" stand
for objects without a symbol number. A list of more than 20 numbers ends with "and N more".

| Kind | Note (shortened) | Meaning and fix |
|---|---|---|
| `ocd_symbol_unmapped` | "Note: 12 objects of the OCAD file are not printed. The program has no matching symbol for these numbers: …" | The sets have no symbol with this number, or one of another kind (a line symbol for an area). Nothing is guessed. If the objects matter, save the map as `.omap` in OpenOrienteering Mapper. |
| `ocd_mostly_unmapped` | "Note: Only 40 % of the printable objects of the OCAD file got a symbol, so the map probably uses its own symbol numbers. …" | Fewer than half of the objects print. The map likely follows another symbol set, such as ISOM, or a club's own numbers. Save it as `.omap` and print that file. |
| `ocd_object_unsupported` | "Note: 3 objects of the OCAD file are not printed or print in a simpler form. …" | Graphics, images, line texts, rectangles, course-setting objects and objects without coordinates are not printed. Framed and formatted texts print as plain text. The count includes the texts that print, so a map with only framed texts still gets the note. |
| `ocd_objects_cut` | "Note: The OCAD file is cut off after … objects. Objects after that point are missing." | The object index of the file ends in a dead link, usually because the copy is incomplete. Copy the file again or save it anew in OCAD. |
| `ocd_template_ignored` | "Info: The OCAD file has 1 background map. The program does not print it." | Background maps are not part of the print. |
| `ocd_hidden_ignored` | "Info: 2 hidden objects of the OCAD file are left out, as OCAD leaves them out of its own print." | Objects that are hidden, or whose symbol is hidden, are not printed, as in OCAD. |
| `ocd_sheet_objects_ignored` | "Info: … objects of freemapper's own sheet symbols (title, texts, scale bar) in the OCAD file are left out." | The file came from freemapper. freemapper-print puts its own title block and scale check bar on the sheet. |
| `ocd_forest_symbols` | "Note: The map is a forest map read from an OCAD file. The program matches its symbols against the sprint and school map sets (ISSprOM 2019, school map 2019), so symbols that only forest maps have are missing and the rest print with sprint symbols. …" | The map kind is `forest`, and the program has no ISOM set. Save the map as `.omap` in OpenOrienteering Mapper and print that file. The note comes from the program, not from the file, so it also shows for an `.ocd` that holds no unmapped symbol. |

If a newer reader reports a code this table lacks, `check` shows a line that names the code, the number of objects and
the symbol numbers. It starts with "Info:" when the reader marks the code as information and does not count; otherwise it
starts with "Note:" and counts.

The program refuses an OCAD file in these cases, each with one sentence: the file format is older than 12
("OCAD file format version … is not supported"); none of the symbols is in the sets, and the sentence names the
first 20 numbers; the file holds only graphics, images, line texts or course-setting objects; it has no map
objects to print; it has no usable scale parameter; or it is damaged, and the sentence says where.

### Notes about courses

These notes appear when the project has a course file. Notes about the course file itself come once, before the
first course. The closing line "The course file itself has notes. They are listed before the first course." tells
you that some of the notes above belong to the file and not to a course. A line with "Info:" does not count for
the exit code.

| Note (shortened) | Meaning and fix |
|---|---|
| "Info: the course file's y axis points up; the program turned it to match the map." | For information only. Most course-setting programs write it that way. |
| "the course fits the map with its y axis pointing up and pointing down, and nothing in the file decides …" | Only for IOF XML. The course lies where both readings fit, so the program assumed "up". Look at a sheet. If the course is right, confirm it with `course_y_axis = "up"` under `[sources]`, and if it is upside down, set `"down"`. |
| "the project file sets course_y_axis = "down" under [sources], but Purple Pen always writes the y axis pointing up …" | The course prints mirrored. If the file comes from Purple Pen, delete the line. |
| "Info: the course file states no map scale, so it was not compared with the map's scale." | The file has no scale to compare. Nothing to do, but check that you linked the right map. |
| "Info: … a map position and latitude and longitude. They differ by … m at most." | The check against latitude and longitude passed. |
| "Info: latitude and longitude were not checked, because …" | The reason follows: the map is not georeferenced, its coordinate system is not UTM, no control has both a map position and latitude and longitude, or the project file switched the check off. |
| "Info: the project file switches the check against latitude and longitude off …" | `course_georef_check = false` is set. |
| "Info: control … only latitude and longitude. The map's georeferencing placed them." | The course file has no map position for these controls. Check one of them on the sheet. |
| "Info: the course file has no control descriptions." | The file is IOF XML, or a `.ppen` without descriptions. |
| "the course file contains the element …, which this version does not read. It is left out." | The element is missing on the sheets. Look at what it is in your course-setting program. `special:image` is an image that is neither PNG nor JPEG, is damaged or has too many pixels (25 million per image, 50 million in the file). Save it as PNG or smaller and insert it in Purple Pen again. |
| "Info: the course file has white-out areas. Each one hides the map on the courses it belongs to, unless a course's assignment names a mask of its own." | For information only. Purple Pen's white-out hides the map on the courses it belongs to in Purple Pen. Check on the sheets that this is what you want; a mask of its own in the assignment replaces it for that course. |
| "course … has … variations (forks or loops in Purple Pen) and none is chosen, so it does not print. …" | Choose the variations to print: `variations = ["…"]` on the course's assignment, `export --course "…" --variant CODE`, or a team table under `[sources] assignments` (chapter 8, "Forks and loops"). With up to 50 variations the note lists the codes; otherwise `check` shows the first ten in its line for the course. |
| "course … has forks or loops that this program cannot read, so it does not print: …" | The reason follows. Either the structure in the file is broken (open it in Purple Pen and save it again), or the course has a shape whose letters the program has no Purple Pen sample for, such as a loop inside a loop. Purple Pen's IOF XML export writes each variation as a course of its own, without control descriptions. |
| "Error: the project file chooses variation … of course …, and the course has no such variation. …" | Nothing is exported until you fix the code in `variations`. The message lists valid codes; upper and lower case count. |
| "Error: … variations are chosen over all courses together, and at most 2000 print in one run …" | Choose fewer, or split the team table and export in several runs. |
| "Error: … variations of course … are chosen, and at most 500 print in one run …" | Choose fewer, or export them in several runs with `--variant`. |
| "Error: variation … of course … has the same name as another course of the course file …" | Two courses would print under one name. Rename one of them in Purple Pen. |
| "Info: the appearance settings of the course file differ from the standard …" | The sheets look as set in Purple Pen. For the standard sizes, set `course_appearance = "standard"` under `[sources]`. |
| "Note: the course file sets the circle size to … times the standard …", and alike for lines, numbers, outline, centre dot and purple | The value is outside the limits and does not apply. Change it in Purple Pen. |
| "Note: the appearance settings of the course file could not be read …" | A value in the `course-appearance` element of the course file is unusable, and the note names it. Open the file in Purple Pen, set the appearance again and save. |
| "the team table assigns …, and course … has no such variation. …" | The team table is probably older than the course file. Export it again from Purple Pen. The other variations print. |
| "Info: the team table names … as courses with forks or loops, and the course file has no such course …" | The rows of those courses are ignored. Check that the team table belongs to this course file. |
| "the team table has … rows without a variation of a course with forks or loops: …" | Those rows name a course without a code, or a course the course file does not have. Export the team table again from Purple Pen. |
| "the project file has a … row for …, a variation of course …. …" | Rows belong to the course, not to a variation. Move the keys to the row of the course and delete the row of the variation. |
| "the [[assignments]] row of course … has variations = […], but the course has no forks or loops …" | Delete the `variations` key of that course. |
| "Info: variation … does not visit control …, so the number correction of its course for that control has no effect on it." | For information only. The correction applies to the variations that visit the control. |
| "Info: course … has map exchanges or map flips and prints in … parts. Files: …" | For information only. For one sheet with the whole course, set `split = false` in its `[[assignments]]` row (chapter 8, "Map exchanges and map flips"). |
| "parts … and … of course … are front and back of one sheet of paper, but their layouts have different page sizes or orientations. …" | Give both parts layouts with the same page size and orientation. The PDF is written all the same. |
| "a map flip comes before part … of course …, but the sheet of paper before it is already printed on both sides. …" | Runners get a new sheet there. Make it a map exchange in Purple Pen if that is what you want. |
| "course … has … parts (map exchanges and map flips both count). …" | The course prints whole, on one sheet. Check the exchanges in Purple Pen. If all courses together have too many parts, divide them over several course files. |
| "the project file has a … row for part … of course …, but …" | The course has fewer parts, or it prints whole. Correct `part`, or delete the row. |
| "course … offers alternative controls at one stop … the course is left out" | This version cannot print them. Split the course in the course-setting program. |
| "Info: courses … are the variants of fork …. Each prints as a sheet of its own." | For information only. |
| "Info: the course file gave more notes than are listed here." | The file is unusual or damaged. The notes shown are the first ones. |
| "Info: course … has no assignment and prints on the first layout, …" | Add an `[[assignments]]` entry if another layout is meant. |
| "the project file assigns course … to a layout, but the course file has no such course. The assignment stays …" | The course was renamed or deleted in the course file. Fix the name in the project file, or delete the entry. |
| "the project file corrects the number of control … for …, but the course file has no such control there. The correction stays …" | The control was renumbered or removed, or it is not in that course. Fix the code, or delete the entry. |
| "the course file has moved the number of control … since the project file corrected it. Check whether the correction still fits." | Someone moved the number in the course-setting program after you made the correction. Look at the sheet. If the correction still fits, the note stays until you delete the entry and write it again with `numbers accept --direction … --gap …`. If it does not fit, delete the entry. |
| "Info: no course uses the mask … Name it in an assignment …" | A `[[masks]]` entry applies to no course. No assignment names it with `mask`, and no white-out area of the course file has its id. Add `mask = "…"` to the course's assignment, or delete the entry. The note comes once per run. |
| "the project file gives course … the mask …, but the course file has no such white-out area. …" | The assignment names a white-out area from Purple Pen that the course file no longer has. The course prints without a mask. Fix the number, name a mask of your own, or delete the `mask` line. |
| "Info: course … prints with the white-out area whiteout-… of the course file, which lies around …" and "Info: on the sheet of course …, the [[masks]] table with the id whiteout-… takes the place of the white-out area …" | The project file names a white-out area by its number, and the number is Purple Pen's own number for the area. Look in OOM whether the area around that point is the one you mean. |
| "the course file has no course to export, so no PDF was written." | The file has no course, or every course was left out. See the notes above. |

Notes about one course sheet:

| Note (shortened) | Meaning and fix |
|---|---|
| "on the sheet of course …, control … lies outside the map frame or across its edge." | The frame does not show the whole course. Take larger paper or a print scale with a larger number, or set `map_frame.centre_map_mm` to move the frame. |
| "Info: the map is … for the map frame. A course sheet shows the part around the course …" | For information only. A course sheet cuts the map on purpose. |
| "Info: course … comes from IOF XML, which has no control descriptions, so its sheet has no description box." | For information only. Use the `.ppen` for descriptions. |
| "Info: the layout of course … has no control_descriptions element …" | For information only. Add the element to the layout if you want the box. |
| "the description box of course … would reach past the page edge, so the sheet leaves it out …" | Move the box with its anchor or make it smaller with `cell_mm`. With `at = "auto"` and `fallback = "warn"` the note also means that the box did not fit the page anywhere at its start size. |
| "the description box of course … has cells of … mm, under the standard 5 mm. …" | The automatic placement found room only for cells under 5 mm, or `cell_mm` asks for them. Look at the print. If it is too small to read, raise `[print] min_cell_mm` to 5 so that the fallback applies instead, or make room on the sheet. |
| "the description box of course … has cells of … mm, under the minimum of … mm set in the project. …" | The start size of the box is below `[print] min_cell_mm`, for example the element's `cell_mm`. Raise `cell_mm`, or lower `min_cell_mm`. |
| "Info: no spot on the sheet of course … fits the description box, so the sheet leaves it out." | For information only: the row says `fallback = "omit"`. |
| "Info: no spot on the sheet of course … fits the description box, so it prints on a back page." | For information only: the row says `fallback = "back"`, and the PDF of the course has a second page. |
| "on the sheet of course …, the description box covers the element …. Move the description or the element." | A fixed position puts the box over a logo, text, title block, scale check bar or the footer, or `warn` had to put it there. On a back page the element is the credit line: the page is too low for the box even at the smallest size. Move one of them, or set `at = "auto"`. |
| "no spot on the sheet of course … was free, so the description box covers the number of control … ." | `warn` had to put the box over control numbers. Move the description with a fixed `at`, or set `fallback = "back"` to print it on a back page (not possible on a sheet whose back holds another part). |
| "no spot on the sheet of part … fits the description box, and its fallback is back. The other side of the paper already holds another part …" | After a map flip there is no free back page, so the box was printed as with `warn`. Make room, choose smaller cells, or set a fixed `at` for the part. |
| "on the sheet of part … the mask leaves the map visible at … that only other parts of the course visit: …" | Runners could see where the other parts go. Usually the part prints with the mask of the whole course. Make one for the part with `masks window --course "Wende-1" --assign`. If the part has a mask of its own already, make the windows smaller. If another course has the same name, the mask of the part applies there too. If you accept it, you can leave the note. |
| "no control of course … has descriptions in the course file, so its sheet has no description box. Enter them in Purple Pen." | Enter the descriptions in Purple Pen. |
| "the element … covers control …. Move the element with its anchor so that runners can see the course." | A title block, logo, text, footer line or the box sits on a control, the start or the finish. Move it. |
| "the descriptions of course … use symbol …, which the course file's description standard does not have. Its cell … stays empty." | The symbol id does not exist in the standard of the file (2004, 2018 or 2024). Pick another symbol in Purple Pen. |
| "the course file has texts of its own for symbol … in the control description of course …, but none in the language of the sheet. …" | For information only. Enter a text in the language of the sheet in Purple Pen if it should replace the built-in one. |
| "… the texts from the course file contain $(…). Purple Pen has no such placeholder …" | Mostly a typo. The list is in chapter 8. Change the text in Purple Pen. |
| "Info: … the placeholder $(…) stays empty …" | The course file lacks the title, climb or secondary title, or a score course has no length. Enter the value in Purple Pen. |
| "Info: … the placeholder $(RelayTeam) prints as dashes …" | No sheet names a team or leg. Use `$(Variation)` if the sheet should name the variation. |
| "the texts of the control descriptions in the course file could not be read …" | The reason is in brackets, mostly a text of more than 10,000 characters. Shorten it in Purple Pen. Until then the descriptions show symbols only. |
| "the course overprint of course … asks for more hatch lines, dashes or crosses than one sheet draws, so some are left out." | A special object is very large or the file is damaged. Make the area smaller, or split it. |
| "course … has … masks, and a sheet applies at most 1000. The others are left out …" | Usually the course file has very many white-out areas. Merge them into a few larger ones in Purple Pen, or give the course a mask of its own in its assignment. |
| "on the sheet of course …, controls … lie where the mask hides the map …" | The centre of these controls (the start, the finish or a map exchange too) lies in a masked area inside the map frame. Runners would see no map around the circle. On a window course a window is usually missing; add it to the mask. Also check that the assignment names the right mask. |
| "on the sheet of course …, a marked route lies wholly or in part where the mask hides the map …" | The note counts by kind what of the overprint lies in a masked area: marked routes (taped legs between controls too), crossing points, forbidden routes, out-of-bounds boundaries, out-of-bounds areas, dangerous areas and texts from the course file. Everything is printed, but with no map under it. Widen the window or add one. If it is meant, say an out-of-bounds area at the edge, you can leave the note. Plain legs and control numbers do not count, because on a window course they cross masked areas anyway. |
| "the mask … hides the whole map frame of course …, so the sheet shows no map at all." | No window of the mask lies in the map frame. Most often the points are written with y the wrong way. Masks take map mm with y pointing up, as the status bar of the mapping program shows them, not as the `.omap` file stores them. |
| "on the sheet of course …, the element … covers part of the windows of the mask …" | A sheet element, most often the description box, or the footer lies over a window inside the map frame. On a window course the windows are the only map the runner has, so the element takes part of it away. Move the element by its anchor, or place the window elsewhere, with another radius or around another control. |
| "Info: the mask … hides nothing in the map frame of course …" | For information only. The mask lies wholly beside the frame, or the frame lies wholly in one window. If that is not what you meant, check the points as for the note above. |
| "Info: in the map frame of course …, the … white-out areas … of the course file hide nothing." | The same for white-out areas from Purple Pen, in one line per course with their count and ids (the first ten, the rest counted). A white-out area for all courses often lies beside the frame of most of them. |
| "on the sheet of course … the check against the mask reached its limit …" | `check` tests at most 200 000 points and 50 million steps per sheet. A course with very long marked routes or thousands of white-out areas gets past that, and what comes after is not checked. Look at the sheet. |
| "Info: the text … uses …, but the course file has no value for course …, so it prints empty." | The file has no length or climb for the course. Enter them in the course-setting program, or leave the placeholder out of the text. |
| "Info: the text … uses …, which is only filled on course sheets. On this sheet it stays empty." | A shared text with `{course}` or the like prints on a sheet without course. Hide the text on that layout with `hide_shared`. |
| "on the sheet of course … the number of control … covers …. It is printed there all the same. …" | The number lies on the overprint, a sheet element, the edge of the frame or a point or line symbol of the map. The note proposes a free direction and gap. Take it with `numbers accept` (see chapter 8). When the name of the sheet means another course in commands, the note gives the `[[numbers]]` row to write instead. When several courses have exactly the same name, a correction for the sheet applies to all of them, also one for a part, and the note says so. |
| "… The sheet reached its search limit, so there is no proposal. …" | The number has a conflict, but the search for places had stopped. Set a position with `numbers accept --direction … --gap …`. |
| "on the sheet of course … the search for number positions reached its limit. …" | The course has hundreds of controls close together. The numbers the search did not get to stay where their level puts them. Look at the sheet and correct numbers by hand. |
| "… the number of control … is … mm from its circle. The rule profile allows … to … mm." | The gap from the file or a correction lies outside the range of the rule profile. The number is printed that way. Change it under `[[numbers]]`. |

### Errors with the course file

An error stops `check` and `export`. The line starts with "could not use the course file" or "could not read the
course file", followed by the reason. The reasons from reading the file are in English:

- "invalid course file: …": the XML is damaged, or lacks something the format requires, such as a control id. Open
  it in the course-setting program and save it again.
- "course file too large or too complex: …": the file passes one of the limits that protect the program from
  hostile files. Split the event into several files.
- "… uses unit …; only mm is supported": the IOF XML gives positions in another unit. Export it with millimetres.
- "unknown file type; use `.ppen` (Purple Pen) or `.xml` (IOF XML 3.0)": the extension of `[sources] courses` is
  neither.

The reasons from the fit are the errors of the section on coordinates in chapter 8:

- "the course file is drawn for 1:…, the map is 1:…; export the courses for the map's scale"
- "the course file is drawn for 1:…, and the map states no scale; set the map's scale in the map file"
- "only … of … controls lie on the map; the course file belongs to another map, uses another origin or another y axis"
- "control … lies … m from where its lat/lng put it (20 m allowed); the course file does not match the map's georeferencing"
- "controls … have only lat/lng and cannot be placed: …"

Errors of `export`, `numbers accept`, `masks window` and `descriptions` about names:

- "the course file has no course …; its courses are …": the name in `--course` is not in the file.
- "course … has … variations and none is chosen; the first codes are …": `--course` names a course with forks or
  loops, and no variation is chosen. Give `--variant`, or choose codes in the project file.
- "--variant needs exactly one --course": give one `--course` with `--variant`.
- "course … has no forks or loops, so it has no variations for --variant": `--variant` only goes with a course
  that has forks or loops.
- "course … has no variation …; valid codes include …": the code in `--variant` or in `--course "<course> <code>"`
  does not exist. Upper and lower case count.
- "course … has forks or loops that this program cannot read, so none of its variations can print": see the note
  of the same name.
- "--variant asks for … variations of course …, and at most 500 print in one run": split the export.
- "a variation code is empty": an empty `--variant ""` or an empty code for `set_variations`.
- "course … has forks or loops, so name one of its variations, such as …": `numbers accept`, `masks window` and
  `descriptions accept` draw a sheet, and a course with forks or loops has one per variation. Give a variation,
  such as `--course "Gabel A"`. When the message adds that a name means another course in commands, rename one of the two
  in Purple Pen; until then the variation cannot print.
- "course … prints in parts, so name one of them: …": `numbers accept`, `masks window` and `descriptions accept` work on
  one sheet. Give a part, such as `--course "Wende-1"`. When the message adds that a name means another course in
  commands, write the row of that part into the project file by hand (chapter 8).
- "--variant takes whole variations, and … names a part of one. …": give the code without the number, or export the one
  part with `--course "Gabel A-2"`.
- "--variant needs a course with forks or loops, and … is only a part or a variation. …": to export that part or
  variation, leave out `--variant`. To choose variations by code, name the course itself in `--course`.
- "… Nothing was exported.": the project file chooses a variation that cannot print (see the notes about courses).
  The exit code is 1.
- "--course and --single-file need a course file, and the project names none under [sources] courses": add the
  `courses` key.
- "the course … has no control …; its controls are …": the code for `numbers accept` is not in the course.
- "there is no proposal for control … on the sheet of course …: its number has no conflict. Give --direction and
  --gap …": nothing to correct. Give both values if you want to move the number anyway.
- "the project file has a correction for control … for … already. Edit the file to change it …": edit the entry.
- "the proposal for control … comes from the sheet of course … and is not free for every course on layout …":
  `--layout-wide` would move a conflict to the courses it names. Use `--sheet`, or give `--direction` and
  `--gap`. Other variations of the course and other courses of the same name share a correction made with `--sheet`.
- "--direction needs a finite number, and --gap must be above 0 and at most … mm".
- "the project … does not load with the new correction, so it was left as it was": the program restored the file.
  Report this, as it should not happen.

Errors of `descriptions`:

- "descriptions needs a course file, and the project names none under [sources] courses": add the `courses` key.
- "--at takes auto or CORNER[:X,Y][:page|:frame], and "…" is neither. …": check the spelling, for example
  `top_right:5,5`.
- "--cell-mm must be a number from 4 to 10 mm".
- "--columns must be a whole number from 1 to 4".
- "nothing to accept: the project has no placement row for course …" (exit code 2, as the two below): run
  `descriptions set --at auto` first.
- "nothing to accept: the position of course … is fixed already": the row has a fixed `at`. Change it with
  `descriptions set`.
- "nothing to accept: the automatic found no free spot for the description of course …": the fallback is in use.
  `descriptions` shows the notes.

## 11. Masks for window and corridor orienteering

In window orienteering the sheet shows the map only in small windows around the controls, with white paper
between them. Runners cross the gaps by compass and a feel for distance and read the map again only in the next
window.

In corridor orienteering the sheet shows the map only in a narrow band, and every control lies in it. Whoever
leaves the corridor has no map left, so the direction has to be held exactly.

The project file has masks (`[[masks]]`) for both. A mask hides the map in an area. It belongs to a course's
assignment and applies only to that course's sheet. Never masked are the course overprint (start, controls, legs,
numbers, finish and the special objects), the description box, the title block, the scale check bar, other sheet
elements, the frame line and the footer. The program always prints the legs between the windows too, because runners
need the direction, and leaving the line out gains the training nothing.

Two examples go through everything with each command:
[examples/gleisdreieck-training-window](../../examples/gleisdreieck-training-window/README.en.md) for window
orienteering and [examples/gleisdreieck-training-corridor](../../examples/gleisdreieck-training-corridor/README.en.md)
for corridor orienteering.

### The mask in the project file

```toml
[[assignments]]
course = "Fenster"
layout = "a4-4000"
mask = "halbe-karte"

[[masks]]
id = "halbe-karte"
polygons = [
    [
        [[0.0, -110.0], [150.0, -110.0], [150.0, 110.0], [0.0, 110.0]],
        [[40.0, -75.0], [60.0, -75.0], [60.0, -55.0], [40.0, -55.0]],
        [[70.0, 0.0], [90.0, 0.0], [90.0, 25.0], [70.0, 25.0]],
    ],
]
```

On the sheet of a course „Fenster“ this mask hides the eastern half of the map and
leaves two square windows open in it.

- `id` names the mask: 1 to 64 characters, no control characters, used once in the file.
- `polygons` is a list of polygons. Each polygon is a list of rings, each ring a list of points `[x, y]`. The first
  ring is the outline, every further ring a hole, that is a window. You need not repeat the first point at the end.
  Whether a ring runs clockwise or counter-clockwise does not matter.
- What lies in the outline and in none of its holes is masked. Outside every outline and in every hole the sheet
  shows the map. Holes may overlap; they then merge into one window. That holds for masks you write yourself;
  `masks window` keeps its windows apart, see below.
- The points are millimetres on the map at map scale with the y axis up, exactly as OOM shows them in its status
  bar when the coordinate display is set to map coordinates. That is the same rule as for `centre_map_mm`
  (chapter 6). The `.omap` file stores y pointing down. Points copied from there give a mirrored mask, and `check`
  then usually reports that the mask hides the whole map frame, or nothing.
- In `[[assignments]]`, `mask` names the mask the course prints with. A course has at most one mask, and several
  courses may share one. A course without `mask` gets the white-out areas of its course file, see below.
- For a course that prints in parts, a row with `part` gives one part a mask of its own. A part whose row has no `mask`
  keeps the mask of the course; `no_mask = true` in its row takes it away (chapter 8, "Map exchanges and map flips").

`check` reports a mask that no course uses, once, as information.

### Windows around the controls: `masks window`

The program writes the usual window mask itself: a round window around each control of a course.

```sh
freemapper-print masks window stadtsprint --course A --radius 15 --assign
```

| Option | Meaning |
|---|---|
| `--course <NAME>` | the course, as in the course file. Its controls get the windows, and its layout gives the print scale. For a course that prints in parts, one part, such as `Wende-1`. Required. |
| `--controls <LIST\|RANGE>` | which controls get a window: codes separated by commas (`31,32,35`) or the control numbers on the sheet as a range (`3-6`). The range does not count the start and the finish. Default: every control. The start and the finish get their window either way. |
| `--radius <MM>` | radius of every window, 1 to 100 mm. Default: 15. |
| `--radius-for <CODE=MM>` | a radius of its own for one control, such as `35=20`. The start usually has the code `STA1`, the finish `FIN1`. Can be given more than once, only for controls that get a window. |
| `--gap <MM>` | smallest gap between the edges of two windows, 1 to 100 mm. Default: 3. |
| `--no-start` | the start gets no window |
| `--no-finish` | the finish gets no window |
| `--id <ID>` | id of the new mask. Default: `window-<course>`, with a number added (`-2`, `-3` …) when that is taken. |
| `--assign` | the course or part prints with the new mask: its assignment gets `mask`, or a new assignment is added. |

The radius counts in millimetres on paper, at the print scale of the layout the course prints on. A window
therefore looks the same size at every scale and shows less ground at a larger scale: 15 mm are 60 m at 1:4000 and
45 m at 1:3000. The program turns the radius into map mm itself, and the mask keeps the map mm. If you later
change the print scale of the layout, or give the mask to a course on a layout with another scale, the windows
no longer have the radius you asked for. Then delete the mask and run the command again. The comment above the
table names the scale the mask was made for.

The start and the finish get a window too, so that runners can orient themselves at the start. `--no-start` and
`--no-finish` leave them out; the command then says so, and `check` names them as lying under the mask. A window
is a polygon with at least 48 corners that strays at most 0.05 mm from the circle. The outline is a rectangle 100 mm
outside the map, so no part of the map shows past it.

The windows do not overlap. At least the `--gap` stays free between the edges of two windows, in millimetres on
paper like the radius. By default that is 3 mm, 12 m of ground at 1:4000. Where two controls are too close for it,
both windows get smaller until exactly the gap is left. Each gives way in proportion to the radius it was asked
for, a radius from `--radius-for` too, and the start and the finish count like any other window. When a window has
several neighbours that are too close, the tightest pair comes first, and the others share the room that is left.
The command prints one line for each window it made smaller, and the comment above the table repeats them.

No window gets smaller than 5 mm radius, or the control circle would no longer fit inside. Larger circles set in the
course file can still reach beyond such a window. If the gap would need a smaller radius, the command writes nothing, names the two controls and their distance on paper, and ends with exit code 2.
Then leave one of them out with `--controls`, `--no-start` or `--no-finish`, or give a smaller `--gap`; the message
names the largest one that fits. A mask you write by hand is not checked for the gap, and its windows may overlap.

The output from gleisdreieck-training-window:

```
Abdeckung „window-A“ in ./freemapper-print.toml eingetragen: 10 Fenster mit 15 mm Radius auf dem Papier bei 1:4000 um den Start, die Posten 31, 32, 33, 34, 35, 36, 37 und 38 und das Ziel der Bahn „A“, mindestens 3 mm auseinander.
Posten 34 hat ein Fenster mit 20 mm Radius.
Die Bahn „A“ wird jetzt damit gedruckt, auf Layout a4-a.
Mit check sehen Sie das Ergebnis.
```

In English the first line reads "Added the mask "window-A" to ./freemapper-print.toml: 10 windows of 15 mm radius
on paper at 1:4000 around the start, controls 31, 32, 33, 34, 35, 36, 37 and 38 and the finish of course "A", at
least 3 mm apart." Here every window keeps its radius, because the controls lie far enough apart. With `--radius 30`
instead of the default, a line for each window made smaller would join them, shortened:

```
Control 31 has a window of 25.25 mm radius instead of 30 mm, to keep the gap.
Control 34 has a window of 19.73 mm radius instead of 30 mm, to keep the gap.
The finish has a window of 19.73 mm radius instead of 30 mm, to keep the gap.
```

![An A4 portrait sheet where the map shows only in ten separate round windows around start, controls and finish, with white paper and the purple legs between them](img/mask-window.webp)

*Course "A" with a mask for window orienteering (`masks window --course A --assign`, defaults otherwise): ten windows of 15 mm radius on paper around start, controls and finish. None touches another, and white paper lies between them. Map: Remo Madella, MOO Challenge Berlin 2025.*

### A corridor along a line: `masks corridor`

There is no automatic corridor. No rule book says where a corridor runs; the course setter decides that. You give
the line, and the program turns it into the band.

```sh
freemapper-print masks corridor stadtsprint --points "-92,2.3;-60,4.4;-28,-2.5;-15.5,58.5" --width 12 --assign --course A
```

| Option | Meaning |
|---|---|
| `--points <X,Y;X,Y;…>` | the line as points in map mm with the y axis up, as the status bar of the mapping program shows them, decimals with a point. At least 2 different points, at most 1000. Required. |
| `--width <MM>` | width of the corridor, 1 to 100 mm. Default: 10. |
| `--course <NAME>` | the course or part whose layout gives the print scale for the width |
| `--assign` | the course or part of `--course` prints with the corridor. Needs `--course`. |
| `--id <ID>` | id of the new mask. Default: `corridor-<n>`, the first number not taken. |

Find the points in OOM: point at a spot on the street and read the two numbers in the status bar, as for
`centre_map_mm`. Put a point at each crossing and at each bend, and make sure every control of the course lies in
the corridor.

The width counts in millimetres on paper too: with `--course` at the print scale of that course's layout,
otherwise at the print scale all layouts share. If the layouts print at different scales, the command asks for
`--course`. As with the radius, the mask keeps the width in map mm. After changing the print scale, delete the
mask and run the command again. The corridor runs half the width to each side of the line, and its ends are cut square. A turn of up to
120° keeps a pointed outer corner; a sharper one is cut off. The program refuses a corridor that turns back on
itself, has a piece too short for the turn at its end, or crosses itself. Then simplify the line at the place the
message names, or take a smaller width. The program does not repair the line itself.

The comment above the new table repeats the points as `--points "…"`, so you can run the command again later. The
command does not write a branch or a second corridor for the same course. For that, run it without `--assign` with
an `--id` for each piece, then copy the second ring (the hole) of one piece into the polygon of the other. Holes
may overlap. Delete the table you no longer need.

![A landscape sheet with a narrow strip of map that runs along the legs through all five controls and crosses itself, white paper elsewhere and the description box at the top right](img/mask-corridor.webp)

*Course "B" with a corridor mask (`masks corridor --width 12`) on a sheet of 190 mm × 160 mm (`page_mm`). Legs 1 to 2 and 4 to 5 of the course cross, so the corridor was made in two pieces and merged, as described above. Map: Remo Madella, MOO Challenge Berlin 2025.*

### What both commands write

Both append the new `[[masks]]` table to the end of the project file as text, with a comment on how it was made.
With `--assign` the course's assignment gets a line `mask = "…"` right below its `[[assignments]]` header, or a new
assignment follows the table. Everything else stays as it is, comments and line endings included. The program then
loads the file again and puts the old content back if that fails.

The commands never change a mask that exists. They refuse an id the file has already, and a course that prints
with another mask, with exit code 2. For a new radius or a new line, delete the table and the line `mask = "…"`
and run the command again. Then `check` shows the result.

### White-out from Purple Pen

Purple Pen has white-out areas. The program prints them as masks with the ids `whiteout-<n>`, where n is the number
Purple Pen gave the area (not always 1, 2 …), on the courses they belong to in Purple Pen. A course without `mask` in its assignment gets each of its
white-out areas, each on its own, also where they overlap. `check` lists the white-out areas once, as information.

- When a course's assignment names a mask of its own, only that one applies, and the white-out areas drop out for
  that course.
- `mask = "whiteout-101"` prints the course with the white-out area numbered 101 only.
- A `[[masks]]` table with the id `whiteout-101` takes the place of the white-out area numbered 101.
- If the course file no longer has the white-out area named, `check` says so, and the course prints without a
  mask. The assignment stays in the project file.

The number in `whiteout-<n>` is Purple Pen's own number for the area. It survives deleting another white-out area
or changing their order. Only a course file without such numbers (one that did not come from Purple Pen 4) falls
back to the place in the file, and then `whiteout-2` can mean another area after a deletion. Check the
assignments and the `[[masks]]` tables after such a change. `check` helps with one information line for each
course whose assignment names a white-out area by its number, or on whose sheet a `[[masks]]` table takes the place
of one. The line gives the middle of the area in map mm with y up, so you can find it in OOM.

A sheet applies at most 1000 masks. If a course has more white-out areas, the rest are left out, and `check` warns.

### What `check` reports about masks

`check` tests each sheet against the masks it applies. The messages and their fixes are in chapter 10; here is
when they come:

- A control, the start, the finish or a map exchange has its centre in a masked area (note). On a window course a
  window is usually missing; on a corridor course the control lies beside the corridor. Add the window, move the
  line, or check that the assignment names the right mask.
- Marked routes, crossing points, forbidden routes, out-of-bounds areas and their boundaries, dangerous areas or
  texts of the course file lie wholly or in part under the mask (note, per kind with its count). The runner would
  see them with no map under them. Widen a window or add one; if it is meant, leave the note. Plain legs and control
  numbers do not count.
- The mask hides the whole map frame (note). Most often y is written the wrong way round.
- A sheet element or the footer covers part of a window inside the map frame (note).
- The mask hides nothing in the map frame (information). White-out areas from Purple Pen that hide nothing come in
  one line per course.
- The check reached its limit, at most 200 000 points and 50 million steps per sheet (note). Look at the sheet.
- The mask of a part leaves the map visible at a control, the start or the finish that only other parts of the course
  visit (note). Runners could see where the other parts go. A window mask made for the part alone usually avoids it. If one
  of its windows still shows such a place, make the windows smaller (`--radius`, `--radius-for`).
- No course uses a mask (information, once per run).

### Limits

What the program cannot do yet:

- It lays no corridor on its own and no windows around legs. Shapes other than circles and corridors you write by
  hand.
- The commands do not change or replace a mask. The editor (chapter 12) draws masks but does not replace one either; to change one, edit the file or use a new id.
- A layout sheet without a course (`export --layout`) has no mask.
- North lines the program adds without a 601 symbol in the symbol set lie on the sheet layer and stay visible
  across the masked paper (chapter 6, "North lines"). The map's own north lines are hidden with the map.
- The program does not check a white-out area from Purple Pen whose ring crosses itself. A loop that runs against
  the rest shows the map where Purple Pen hides it.

For masks you write by hand, the program checks on loading:

| Rule | Reason |
|---|---|
| A ring has at least 3 different points that do not lie on one line. | Otherwise it encloses no area. |
| A ring does not cross or touch itself. | For a ring that crosses itself it is not clear what lies inside. |
| A hole lies wholly inside the outline of its polygon and does not touch it. | A hole outside the outline uncovers nothing, and what was meant stays unclear. |
| The outlines of one mask do not overlap, touch or lie inside one another. | The map would show again where they overlap. For two areas that touch, draw one outline around both. |
| Every number is finite and lies between −2 000 000 and 2 000 000 mm. | That is the reach of an OOM map. |
| At most 64 masks per file, 256 polygons per mask, 4096 points per ring, 100 000 points in the whole file, 100 million steps for all checks together. | The limits protect against broken or hostile files. A window from `masks window` has about 50 points, the ten windows of gleisdreieck-training-window about 500 together. |
| The project file has at most 16 MB. | The masks of a file within the other limits take about 4 MB at most. A larger file would need gigabytes of memory to read before those limits could refuse it. |

A broken rule stops `check` and `export`. The message is in English and names file, line, column and the field,
for example:

```
./freemapper-print.toml:74:9: field `masks[0].polygons[0][2]`: the hole must lie wholly inside the outline of its polygon (the first ring) and not touch it
```

`polygons[0][2]` is the third ring of the first polygon, that is the second hole.

### Errors of the commands

These messages end `masks window` and `masks corridor` with exit code 2, and the project file stays unchanged:

- "the project file has a mask … already": choose another id with `--id`.
- "course … prints with the mask … already": change the assignment by hand; the program does not replace a mask.
- "the assignment of part … of course … has no_mask = true …": remove `no_mask` from this row and run the command again.
- "the assignment of course … is not written as a table [[assignments]] of its own …": add `mask = "…"` by hand.
  "the assignments are not written as tables [[assignments]] …" comes for a course without an assignment when the
  file writes its assignments as `assignments = [...]`: add the assignment with `mask = "…"` by hand.
- "… mm is outside 1 to 100 mm …": radius, width and gap are print mm.
- "… are … mm apart on paper, too close for two windows …": leave one of the two controls out, or give a smaller
  `--gap`, at most the value the message names.
- "--controls takes control codes separated by commas …" and "course … has the control numbers 1 to …": check the
  selection.
- "control … gets no window, so --radius-for cannot set its radius": add the control to `--controls`, or leave
  `--radius-for` out for it.
- "--points takes points as x,y;x,y;… in map mm …": separate the points with semicolons and x and y with a comma,
  decimals with a point.
- "the corridor turns too sharply at … for its width …" and "the corridor crosses itself near …": simplify the
  line there or reduce the width.
- "the layouts print at different scales …": give `--course`.

A command ends with exit code 1 when the project, the map or the course file cannot be loaded, the file cannot be
written, or the changed file does not load. In the last case the program puts the old content back.

## 12. The editor in the browser

`freemapper-print edit` opens a project in a page in your browser. You see the sheet as it will be printed,
click an element and move it, change a layout in a form, draw a window or corridor mask and move a control
number. The editor is for people. It writes the same project file as the commands and the MCP server and goes
through the same functions, so a result from the editor is the same as one from `masks window` or `set_layout`.
An AI agent keeps using the command line or MCP (chapters 3 and 5).

### Start

```sh
freemapper-print edit <project> [--port N] [--no-browser]
```

`<project>` is `freemapper-print.toml` or the folder that holds it. The program prints one line, "The editor is
running at …", with an address that starts with `http://127.0.0.1:` and a port, followed by a long random part.
It opens that address in your default browser. If no browser opens, or you want another one, start with
`--no-browser` and copy the address from the terminal into the browser. The random part is new on every start, so
an address from an earlier session no longer works. `--port` fixes the port; without it the system picks a free
one.

The project needs a map and, if you want course sheets, a course file; the editor shows what `check` and
`export` would draw. Without a course file it shows the layouts, and the course list is hidden with a note.

The page speaks the language you gave with `--lang` or `FREEMAPPER_LANG`. Without either it follows the language
of the browser, and English if that is neither German nor English. `LANG` and `LC_*` do not decide here.

To stop the editor, click Done in the File menu or press Ctrl+C in the terminal. The program then prints "The
editor has ended. The project file is …". After Done the page also says that you can close the window. After
Ctrl+C it cannot be told, so within a few seconds, while the tab is visible, it says "The connection to the editor is
gone." and offers a Reload button.

### Start without arguments

On Windows you can start the program without a command: double-click `freemapper-print.exe`, or type
`freemapper-print` in a console and press Enter. A console window opens and prints one line with the address of
the start page. The page opens in your browser. The console must stay open while you work. Ctrl+C or Done ends
the program.

The start page has three parts:

- **Recent projects.** The last ten projects you created or opened here, newest first, with the folder name and
  the path. One click opens the project in the editor. A project whose file is gone is not listed.
- **Open a project.** Choose the folder that holds `freemapper-print.toml`.
- **Create a project.** Choose the map (`.omap` or `.ocd`), if you like a course file (`.ppen` or IOF XML 3.0, `.xml`),
  and the project folder. The page proposes `Documents\freemapper\<map name>-<date>`, in the folder where
  freemapper keeps its maps. You can change it. The date is the UTC date, so shortly after midnight local time
  the folder can carry the previous day. If the folder exists already, a number follows (`-2`, `-3`). If it holds
  a project, the page does not overwrite it and offers to open it. When the program cannot tell the kind of the
  map, the page asks for it. "Create project" does what `init` does for the same inputs and then shows the editor.

The page has no system file dialog. You choose maps, course files and folders in a list of the page itself, which
starts at your documents folder, your home folder and the drives. Hidden entries are not listed.

One start serves one project. Done ends the program, on the start page and in the editor alike; to work on
another project, start the program again and click it in the list. The list is the file `recent.json` in the
folder `freemapper-print` of your configuration folder (on Windows below `%APPDATA%`). It holds only the paths of
the project files.

On macOS and Linux a start without arguments still prints the help, so that scripts and agents never start a
server by accident. If the program stops with an error after a double click (for example an unknown language in
`FREEMAPPER_LANG`), it prints the message and waits for Enter, so the window stays readable. The Windows build
compiles the start and tests the rule that detects a double click; nobody has tried the double click by hand on a
real machine.

### The page

- **Project** (tree, left): Sources (map and course file), Layouts, Masks, Shared elements, Assignments, and
  "Elements of layout X" for the layout on screen. Click an entry to select it.
- **Sheet preview** (middle): the sheet drawn exactly as `export` draws it, with the course overprint, masks and
  control numbers. Above it you choose the course and the layout. A course shows on its assigned layout.
  A course that prints in parts is in the list once per part, for example "Wende-1" and "Wende-2".
- **Properties** (right): the form of what you selected, and the answer to a click on the sheet: "Element …",
  "Number of control …", "Map object no. … in the sheet" or "Mask …". Under the sheet the notes of the sheet
  appear, each with its severity as a word (Info, Warning, Error), and below them the list "Control numbers in
  conflict" when there is one.
- **Menu** (top): File (Check all sheets, Done), Edit (Undo, Redo), Masks (Window mask, Corridor mask), View
  (Zoom in, Zoom out, Fit the page), Export (This sheet as PDF, All sheets as PDFs, All courses as one PDF).
- **Status bar** (bottom): the last message, the project, the print scale and the page size.

![The editor in the browser: the project tree on the left, the sheet preview in the middle, the form of the title block on the right and the notes below the preview](img/editor-element.webp)

*The editor with the title block selected: project tree on the left, sheet preview in the middle, form on the right, notes below the preview (German interface). Map: Remo Madella, MOO Challenge Berlin 2025.*

### Every change is written at once

There is no Save button. Each change you make, a move, a form with Apply, a mask, a number, is written into the
project file at the moment you make it, with the same comments the commands write. The file is always the
current state. What you see on the sheet is drawn again from the file after each change.

Undo and Redo (Edit menu, Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y; on a Mac Cmd instead of Ctrl) restore the whole file as it
was before the change. The editor keeps the last 100 steps. A new change after an undo drops the steps you could
have redone. In a text field Ctrl+Z belongs to the field, not to the editor.

If another program changes the project file while the editor is open (you edit it in a text editor, or an agent
writes a mask), the page notices within two seconds and shows a bar, "The project file changed outside the
editor.", with a button, Reload. Reload reads the file again and redraws the sheet. Until then a change from the
page is refused with "The project file changed after this page last read it. Load it again before you change
anything." Undo and Redo then stop as well ("The project file was changed outside the editor, so undo and redo
stop here. Load it again."); the editor never writes an old state over your outside change.

The map, the course file or a logo can change too while the editor is open, for example when you save in Purple Pen.
Moving an element or a number, and adding a mask, depend on the sheet you see. If a file changed after that sheet was
drawn, the editor writes nothing and says "The map, the course file or another file of the project changed after this
sheet was drawn. Nothing was written. The sheet is drawn again now, so make the change once more."

### What you can do

**Select and move elements.** Click an element on the sheet, or an entry in the tree. Drag an element with the
mouse; it snaps to 0.5 mm. Or use the arrow keys: 0.5 mm per press, 5 mm with Shift. The editor changes the
`offset_mm` of the element's anchor (chapter 7), so a drag stays one small change in the file. A shared element
belongs to every layout. If you move one, the page asks once per element and session, "Move a shared element?";
"Move it" moves it in all layouts, because that is where it is stored.

**Change a layout or an element.** Select a layout in the tree for the form with paper or free page size,
orientation, print scale, passe-partout width, frame line width, north lines and training view (entries joined with `+`, for example `no-paths+no-north-lines`). Select an element for its form:
anchor (Page or Map frame), corner or edge, the two distances, and the keys of its kind (lines and text size,
image file and printed width, cell size, white box). The placeholder buttons insert the placeholders of chapter 7.
Apply writes the change. A logo file is a path relative to the project file and must lie inside the project
folder.

**Control description of a course.** On a course sheet, click the description box or its entry in the tree. Drag
it or move it with the arrow keys, with the same steps as every element. The move writes a fixed position for this
course into `[[description_placements]]` (nearest page corner and distances) and leaves the layout's element and
the other courses alone; undo takes it back in one step. The box keeps its size while you move it. The form shows
the position (Automatic, Fixed, or where the layout's element puts it), the printed size, "If no spot is free"
(`fallback`), the starting cell size (`cell_mm`) and the smallest size the automatic may use (`[print]
min_cell_mm`, which only the project file sets). "Back to automatic" sets `at = "auto"` again. For a course without a
row the form offers only "Place automatically", which writes a row with `auto`; dragging the box writes a fixed
row. After that the other fields appear. The form
cannot remove `cell_mm`: an empty field keeps the value, so delete the key in the project file if you want it gone.

You can move the description of a course only on the sheet of the course's own layout. On another layout the form
says which one to choose, because a position measured on a page of another size would land elsewhere in the
export. The buttons and fields of the form still work there: they change the course's row, which counts on every
layout. On a layout sheet without a course, the box is the layout's element and moves as before.

**Parts of a course.** A course with map exchanges or map flips (chapter 8) is in the course list once per part.
A label in brackets tells sheets with the same name apart: "Wechsel-2 (part 2 of Wechsel)" next to a course "Wechsel-2",
or "(no. 2 of this name)" when the course file has two courses of one name. In the tree, "Assignments" lists the parts
under their course, for example "Wende, part 2 to a4, from the course's row". Those words mean that the part has no row
of its own.

What you change on the sheet of a part counts for that part, and the form says so: "This changes part 2 of course Wende
only." The first change writes a row for the part, and the row of the course stays as it is. For the control description
the form then reads "The part takes this placement from the course's row. Your first change here writes a row for the
part. The row of the course stays as it is." A part uses the mask of its course until you give it another one or click
"Print the part without a mask", which writes `no_mask = true`. `split = false` is set only in the project file.

**Window mask.** Masks menu, Window mask. Click the number of a control on the sheet to add or remove its
control, or type codes (`31,32`) or places (`2-5`) into the field. Empty means every control. Then radius,
own radii (`35=20`), the gap between windows, "No window at the start", "No window at the finish", an id, and
"Print the course with this mask". "Add the window mask" writes it, like `masks window`. Radii and gap are in
millimetres on paper. A window mask
needs a course file.

![The editor after adding a window mask: the preview shows the map only in round windows, the mask window-A is in the tree and its properties are on the right](img/editor-window-mask.webp)

*The editor after "Add the window mask" ("Fenstermaske anlegen" in the German interface): the preview shows the windows, and the mask "window-A" is in the tree. Map: Remo Madella, MOO Challenge Berlin 2025.*

**Corridor mask.** Masks menu, Corridor mask. Click the points of the line on the sheet and double-click the
last one; the form says how many points are drawn. Instead you can type the route into "Points typed as x,y;x,y in
map mm, y up", the same form as `masks corridor --points`; typed points are used instead of drawn ones. Set the
width in millimetres on paper, choose the course and whether to assign the mask, then "Add the corridor mask".
Escape throws away the line drawn so far; a second Escape ends the mode. Drawing a line is a mouse job, but every
mask can be made with the fields alone.

**Assign a mask.** Select a mask in the tree. "Assign to the course" gives it to a course, "Print the course
without a mask" takes it away. On the sheet of a part the buttons read "Assign to the part" and "Print the part without
a mask".

**Control numbers.** Notes about a number that sits badly show under the sheet in "Control numbers in conflict".
"Accept the proposal" writes the proposal of `check`. "Enter a position" opens a form with the direction (degrees,
0 is east, counter-clockwise) and the gap to the circle in millimetres on paper; "Set the position" writes it.
You can also drag a number on the course sheet. Either way the page asks "Where does the position apply?":
"All sheets of layout a4" or "Only this sheet", the same as `--layout-wide` and `--sheet`. On the sheet of a
printed variation the second choice reads "Every printed variation of Gabel", because all variations share the rows
of their course. On part 2 of a variation it reads "Part 2 of every printed variation of Gabel". When
another course of the same name prints a sheet that the correction applies to as well, it reads "Every course named
Gabel" or "Part 2 of every course named Gabel". If the other `Gabel` prints whole, a correction for part 2 does not
reach it, so the choice on part 2 of a variation stays "Part 2 of every printed variation of Gabel". Every control
number can be selected with M, not only the ones in conflict.

**Check.** File menu, Check all sheets. It draws every sheet and lists the notes of `check`, with the line
"All sheets are fine." or "Some sheets need a look.".

**Export.** Export menu: "This sheet as PDF", "All sheets as PDFs" or "All courses as one PDF". A dialog asks
for the folder. The browser cannot choose a folder, so you type its full path, for example `/Users/ann/pdfs` or
`C:\Users\Ann\pdfs`. The folder must exist. The page remembers the last one you typed in this browser. "Export"
starts; the status bar counts the sheets done. "Stop" ends the export after the sheet in hand; the PDFs written
before stay whole, and no half-written file is left. The result lists the files with their size, the notes and the
reminder to print at actual size (chapter 9). Only one export runs at a time.

### Keyboard and mouse

| Keys | Effect |
|---|---|
| Ctrl+Z (Cmd+Z), Ctrl+Shift+Z, Ctrl+Y | Undo, redo. |
| Tab, Shift+Tab | Move through tree, course and layout choice, sheet, notes, properties and menu, in this order. Menus open with Enter. |
| N, Shift+N | Select the next, previous element of the sheet. |
| M, Shift+M | Select the next, previous control number of the sheet and open its form. |
| Arrow keys | With an element selected: move it 0.5 mm (Shift: 5 mm). Otherwise: pan the sheet. |
| + (also =), - | Zoom in, out. |
| 0 | Fit the page. |
| Escape | Ends a drawing: first the line, then the mode. With no mode open it clears the selection, so the arrow keys pan again. |

N, M, the arrow keys, + - and 0 work while the sheet has the focus; Tab reaches it. Only drawing on the map is
mouse-only: clicking points of a corridor and clicking control numbers for a window mask. The fields give the same
result by typing.

### Closing

Done and closing the window ask only while a drawing mode holds unsent work: a corridor line that is not
finished, or controls you chose for a window mask and did not apply. The question is "Throw away your work?" with
"Throw it away" and "Keep working". Otherwise nothing is lost, because
everything is already in the file. Ctrl+C in the terminal ends the editor at any time; an export in progress stops
after the sheet in hand.

### Safety

The editor listens on 127.0.0.1 only, so only programs on your computer reach it. The address contains a random
token that changes on every start, and the page only accepts changes that carry it and come from its own address.
The editor itself sends nothing. The program contacts GitHub only for the update check and for `update` itself (chapter 2), the check at most once a day.

### Problems

| What you see | What to do |
|---|---|
| No browser opens. | Copy the address the program printed into a browser, or start with `--no-browser` and do that every time. |
| The address from yesterday gives an error. | The token is new on every start. Use the address of the running session. |
| "The connection to the editor is gone." / "The editor has ended. You can close this window." | The editor is not running any more. Start `edit` again. |
| "The project file changed outside the editor." | Click Reload. Your own changes are in the file already. |
| "There is nothing to undo." | No step is left to undo, for example right after you opened the project. |
| "The change was not made." | The change was refused; the message names the reason, for example an id that exists already. Change the entry and try again. |
| "The map, the course file or another file of the project changed after this sheet was drawn. …" | Nothing was written. Wait until the sheet is drawn again and repeat the change. |
| "The project has no sheet … any more." | The course file or the project file no longer has this course, variation or part. Choose another sheet. |
| "The sheet could not be drawn." | The map or course file cannot be read or does not fit. `check` on the command line names the cause. |
| "A window mask needs a course file." | The project has no course file; use a corridor or add one with `init --courses`. |
| "the folder … for the PDFs does not exist; create it first" | Create the folder, then export again. |
| "A logo file must lie inside the project folder." | Put the image next to the project file or in a subfolder and give a relative path. |
