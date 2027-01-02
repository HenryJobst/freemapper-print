# freemapper-print

[Website](https://freemapper.de/) · [Deutsche Version](README.de.md) · [User manual](docs/manual/en.md) · [Glossary](docs/glossary.md) · [Changes](CHANGELOG.md)


<!-- badges:start -->
[![Version](https://img.shields.io/github/v/release/HenryJobst/freemapper-print?label=version)](https://github.com/HenryJobst/freemapper-print/releases/latest) [![Downloads](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/HenryJobst/freemapper-print/badges/downloads.en.json)](https://github.com/HenryJobst/freemapper-print/releases/latest) [![Commits](https://img.shields.io/github/commit-activity/t/HenryJobst/freemapper-print?label=Commits)](https://github.com/HenryJobst/freemapper-print/commits/main) [![CI](https://img.shields.io/github/actions/workflow/status/HenryJobst/freemapper-print/ci.yml?branch=main&label=CI)](https://github.com/HenryJobst/freemapper-print/actions/workflows/ci.yml)

[![Tests](https://img.shields.io/badge/Tests-1347-blue)](docs/tests.json) [![Rust LoC](https://img.shields.io/badge/Rust_LoC-70k%2B-blue)](crates) [![Test budget](https://img.shields.io/badge/Test_budget-10_min-blue)](docs/tests.json) [![Line coverage](https://img.shields.io/badge/Coverage-96.6%25-brightgreen)](docs/coverage.json) [![Hygiene](https://img.shields.io/badge/Hygiene-19-brightgreen)](scripts/check.sh)

[![MSRV](https://img.shields.io/badge/MSRV-1.88-blue)](Cargo.toml) [![ADRs](https://img.shields.io/badge/ADRs-99-blue)](docs/adr/README.md) [![License](https://img.shields.io/badge/License-AGPL--3.0--or--later-blue)](LICENSE)
<!-- badges:end -->

<!-- claude-cost:start -->
[![AI effort (Claude API): $1,366](https://img.shields.io/badge/AI%20effort%20%28Claude%20API%29-%241%2C366-8A2BE2)](docs/ai-cost/history.csv)
<!-- claude-cost:end -->
[What the number means](docs/ai-cost/README.md#english)

[![Support via GitHub Sponsors or Ko-fi](https://img.shields.io/badge/Support-GitHub%20Sponsors%20%C2%B7%20Ko--fi-EA4AAA?logo=githubsponsors&logoColor=white)](https://github.com/HenryJobst/freemapper#support-the-project) [![freemapper on Instagram](https://img.shields.io/badge/Instagram-%40freemapper-E4405F?logo=instagram&logoColor=white)](https://www.instagram.com/freemapper/) [![freemapper on Facebook](https://img.shields.io/badge/Facebook-freemapper-0866FF?logo=facebook&logoColor=white)](https://www.facebook.com/profile.php?id=61598306338862)

<p align="center"><a href="examples/README.md"><img src="docs/manual/img/sheet-elements.webp" alt="An A4 sheet at 1:4000 on the Gleisdreieck map with a title block at the top left, a compass logo at the bottom left, a scale check bar at the bottom right and the credit line below the frame" width="760"></a><br><sub>A sheet on the map "Gleisdreieck" by Remo Madella (MOO Challenge Berlin 2025): A4 landscape at 1:4000 with title block, logo, scale check bar and credit line. Click to open the <a href="examples/README.md">examples</a>.</sub></p>

freemapper-print turns a finished orienteering map and the courses from a course-setting program into
ready-to-print sheets, one sheet per course, or one per part when the map changes on the way. It is the counterpart to
[freemapper](https://github.com/HenryJobst/freemapper): freemapper produces the starter map, the mapper draws in
OpenOrienteering Mapper (OOM), and freemapper-print puts the finished map on paper. For drawing in the terrain, the app
[freemapper-transfer](https://github.com/HenryJobst/freemapper-transfer) takes the map to an Android tablet and back.
This is only for OOM; the OCAD file from freemapper is edited on mobile devices with the OCAD App.

What it does already:

- print a finished OOM map (`.omap`) or OCAD map (`.ocd`) at the exact scale as a vector PDF, on A6 to A2 or a page size of your choice, also at a different scale
  with the symbol sizes the standard prescribes (for example 1:3000 for the youngest classes with symbols at
  133 %);
- one project file per event with any number of layouts: created with `init`, checked with `check`, written as
  PDFs with `export`;
- on every sheet a passe-partout, a frame line and a footer with source notes and credit; as elements you place
  yourself, a title block and texts with placeholders, club and sponsor logos (PNG, JPEG, SVG) and a scale check
  bar to measure against;
- always print the map's north lines, and add them when the map has none;
- print the base area of freemapper's sprint maps, always and without a switch (best printed in colour);
- link courses from Purple Pen (`.ppen`) and from any program that writes IOF XML 3.0 (Condes, OCAD course
  setting) in the project file, and read them again on every run;
- one sheet per course, with the course overprint in purple, split into lower and upper purple, and the control
  description from Purple Pen files (IOF XML has no descriptions), with symbols, texts or both, own text lines and a
  key, in several columns if you like;
- print circle size, line width, control numbers, centre dot and purple as set in Purple Pen, or after the standard
  with `course_appearance = "standard"`;
- fill in the placeholders of texts from Purple Pen, such as `$(CourseName)`, for each sheet;
- courses with forks and loops from Purple Pen (relays, mass starts): each chosen variation prints as a sheet and a
  PDF of its own, `<course> <code>`, with the control numbers and control description of its own route. The
  variations to print come from the course's assignment in the project file (over MCP the tool `set_variations`
  writes it), from Purple Pen's relay team table, or from `export --variant`;
- courses with map exchanges and map flips from Purple Pen print in parts: each part has its own map section, control
  numbers and control description. After a map exchange the next part is a PDF of its own; a map flip gives one PDF
  with front and back. `split = false` in the project file keeps the course on one sheet;
- control numbers where the course file puts them, or placed by the program so that they leave legs, circles and
  the map's point and line symbols free; `check` suggests a better place, `numbers accept` writes it into the
  project;
- place the control description per course: at a fixed spot, or at a free spot the program finds, where the box
  covers no part of the course, no other element and as little map as possible. If it does not fit, the cells get
  smaller, down to `[print] min_cell_mm`; if no spot is free at all, the program prints it anyway with a warning,
  leaves it out or puts it on a back page (`descriptions`);
- `init --courses` creates a project from a course file, and `init --update` later adds the file's new courses and print scales to the project without changing anything that exists; `export` writes one PDF per course (several for a course with map exchanges), with `--course`
  only chosen courses, with `--single-file` one PDF with all courses;
- `init` and `frames` turn the paper frames freemapper keeps for a map (A6 to A2) into layouts, one per frame, centred on
  the frame and printed at the map scale;
- the course symbols at the size the standard sets for the print scale, such as control circles of 7.5 mm on a
  forest map at 1:10000;
- check that the course fits the map: the program reads Purple Pen with the y axis up and detects it in IOF XML,
  checks the map scale, compares the controls with latitude and longitude, and stops on a doubtful fit;
- masks for window and corridor orienteering: a mask hides the map on a course's sheet except for windows or a
  corridor. Course overprint, control description, title and footer stay everywhere, including the legs between
  windows;
- `masks window` puts round windows around a course's controls, with a radius in millimetres on paper and, if
  wanted, its own radius per control. The windows never overlap: at least 3 mm of paper stays between two, and
  where controls lie close together the windows get smaller. `masks corridor` turns a line you give into a corridor of adjustable width.
  There is no automatic corridor, because no rule set says where it runs;
- masks can also be written by hand into the project file; the program prints Purple Pen's white-out as a mask
  of the courses it applies to;
- `check` warns about controls, mandatory legs, out-of-bounds areas and other course overprint that lie under a
  mask;
- an MCP server (`freemapper-print mcp`) with eighteen tools, through which an AI agent such as Claude Code reads
  and checks a project, enters masks, number positions, description placements, layouts and sheet elements, and writes the PDFs;
- messages and help in German and English; a full disk leaves no half-written PDF, and the program never writes
  through a link at the target.
- an editor in the browser (`freemapper-print edit`, from version 0.7.0 on): a sheet preview drawn exactly as in the PDF, dragging elements and control
  numbers, forms for layouts and elements, window and corridor masks, check and PDF export; every change is
  written to the project file at once, with undo and redo;
- `freemapper-print update` installs the newest signed release over the program, `--rollback` goes back, and a daily
  check reports a newer version (from version 0.8.0 on; see Installation).
- `check --json` and `export --json` print the result as one JSON document with a `version` field, for programs that call freemapper-print; the manual lists the fields.
- read OCAD maps (`.ocd`, OCAD 12 and later) in every command, next to `.omap`: symbols are matched by number to the built-in sets (ISSprOM 2019, school map 2019), and `check` names every object it leaves out. A forest map drawn to ISOM is read against the sprint and school sets and prints with sprint symbols, so `check` warns about it. Own symbol sets are left out with a note. OCAD's course-setting objects are not read; courses come from Purple Pen or IOF XML (see the manual, chapter 5).

Planned:

- translating the symbols of an OCAD file that the built-in sets do not know, later.

The program needs no OCAD and runs on macOS, Linux and Windows.

## Part of the freemapper suite

freemapper-print is one of several programs around the same maps. The code that they share lives in
[freemapper-core](https://github.com/HenryJobst/freemapper-core), a library of small Rust crates that each program
takes in a fixed version instead of copying it. freemapper-print pins one tag for all of them, now v0.56.0. It uses
`freemapper-text` (program texts), `freemapper-rules` (rule profiles), `freemapper-fs` (safe file writing),
`freemapper-omap` (map model and reader) and `freemapper-course` (courses, course files and where control numbers
go) from it. The renderer (`freemapper-render`) lives there too since core v0.9.0, the page builder since v0.13.0,
the course overprint since v0.15.0, and the print rules and scale tables (`freemapper-printrules`, how much symbols
grow at another print scale) since v0.16.0. The editor server (`freemapper-web`) and the self-update
(`freemapper-update`) come from core as well.

## Examples

The pictures come from the [manual](docs/manual/en.md) and show two sprint maps by Remo Madella, Gleisdreieck and
Rummelsburg (MOO Challenge Berlin 2025), used here with his permission. The courses on Gleisdreieck were made with
freemapper-courseplan 0.14.1; the date and the club on the sheets are made up. A click on a picture opens the
chapter that explains it.

<a href="docs/manual/en.md#windows-around-the-controls-masks-window"><img src="docs/manual/img/mask-window.webp" width="440"
alt="Window orienteering on the Gleisdreieck map, A4 portrait at 1:4000: the map only in ten separate round windows around start, controls and finish, white paper with the purple legs between them"></a>

**Window orienteering** (Gleisdreieck, Remo Madella): `masks window --course A --assign` with its defaults puts ten
windows of 15 mm radius on paper around start, controls and finish. At least 3 mm of white paper stays between two
windows, and windows get smaller where two controls lie close together; here no pair does. More in the chapter
[Windows around the controls](docs/manual/en.md#windows-around-the-controls-masks-window).

<a href="docs/manual/en.md#a-corridor-along-a-line-masks-corridor"><img src="docs/manual/img/mask-corridor.webp" width="640"
alt="Corridor orienteering on the Gleisdreieck map: a narrow strip of map along the legs through all five controls, white paper elsewhere, the control descriptions at the top right"></a>

**Corridor orienteering** (Gleisdreieck, Remo Madella): course B with five controls (1.4 km) in a corridor 12 mm
wide along its legs. Two legs cross, so the corridor is made in two pieces. More in the chapter
[A corridor along a line](docs/manual/en.md#a-corridor-along-a-line-masks-corridor).

<a href="docs/manual/en.md#how-large-the-symbols-are"><img src="docs/manual/img/scale-comparison.webp" width="640"
alt="The same spot on the Gleisdreieck map at 1:4000 on the left and at 1:3000 on the right; symbols and lines are larger on the right"></a>

**Two scales** (Gleisdreieck, Remo Madella): the same spot at 1:4000 and at 1:3000, each 80 mm × 60 mm at actual
size. At 1:3000 every symbol grows to 133 % as ISSprOM requires. More in the chapter
[How large the symbols are](docs/manual/en.md#how-large-the-symbols-are).

<a href="docs/manual/en.md#creating-the-pdf"><img src="docs/manual/img/render-map.webp" width="640"
alt="The whole Rummelsburg map on an A3 landscape page at 1:4000, with the credit line in small type at the bottom left"></a>

**The map alone** (Rummelsburg, Remo Madella): `render` writes the whole map as a PDF on an A3 page at 1:4000, without
a project file. More in the chapter [Creating the PDF](docs/manual/en.md#creating-the-pdf).

<a href="docs/manual/en.md#12-the-editor-in-the-browser"><img src="docs/manual/img/editor-window-mask.webp" width="640"
alt="The editor in the browser: the project tree on the left, the sheet preview with the Gleisdreieck map in round windows in the middle, the properties of the mask window-A on the right"></a>

**The editor** (Gleisdreieck, Remo Madella; German interface): the sheet preview is exactly what the PDF will show.
Here the window mask has just appeared in the tree. Every change is in the project file at once. More in the chapter
[The editor in the browser](docs/manual/en.md#12-the-editor-in-the-browser).

The complete example projects with project file, inputs, PDFs and a preview image are in
[`examples/`](examples/README.md): [`gleisdreieck-scales`](examples/gleisdreieck-scales/README.md),
[`rummelsburg-competition-layouts`](examples/rummelsburg-competition-layouts/README.md),
[`rummelsburg-competition-courses`](examples/rummelsburg-competition-courses/README.md),
[`gleisdreieck-training`](examples/gleisdreieck-training/README.md),
[`gleisdreieck-training-window`](examples/gleisdreieck-training-window/README.md),
[`gleisdreieck-training-corridor`](examples/gleisdreieck-training-corridor/README.md),
[`rummelsburg-mcp-session`](examples/rummelsburg-mcp-session/README.md) and, on a generated forest map,
[`siebengebirge-views`](examples/siebengebirge-views/README.md) (contour and ultimate orienteering).

## Status

The current version is [v0.23.0](https://github.com/HenryJobst/freemapper-print/releases/tag/v0.23.0) of 28 December 2026 (see the [changes](CHANGELOG.md) for what is new). It prints a finished OOM map at the exact scale
(`freemapper-print render`) and turns a project file into finished sheets with layouts, title block, logos and
scale check bar (`init`, `check`, `export`). Courses, the course overprint, control descriptions and control
numbers (M3) are part of it. Milestone M4, masks for window and corridor orienteering, is part of it.
Milestone M5, the MCP server for AI agents, is part of this version. The browser editor (M6, `freemapper-print edit`) is part of this version.
The first version targets club training in towns and parks: sprint maps on A4, printed at home or in a
copy shop. More in the [design](docs/superpowers/specs/2026-11-08-freemapper-print-design.md), the
[glossary](docs/glossary.md) and the [architecture decisions](docs/adr/README.md).

## Installation

freemapper-print is a single program without an installer:

1. Download the archive for your system from the
   [release page](https://github.com/HenryJobst/freemapper-print/releases/latest):
   - Windows: `freemapper-print-…-windows-x86_64.zip`
   - macOS with Apple chip (M1 and newer): `freemapper-print-…-macos-arm64.tar.gz`
   - macOS with Intel processor: `freemapper-print-…-macos-x86_64.tar.gz`
   - Linux: `freemapper-print-…-linux-x86_64.tar.gz` (ARM computers: `linux-arm64`)
2. Unpack the archive. The folder contains `freemapper-print` or `freemapper-print.exe`.
3. On the first start the system warns because the program is not signed. On Windows choose "More info", then
   "Run anyway". On macOS click "Open Anyway" in "System Settings › Privacy & Security", or run
   `xattr -d com.apple.quarantine freemapper-print` in Terminal in the unpacked folder. On Linux, run
   `chmod +x freemapper-print` if needed.
4. Check in a terminal in the unpacked folder: `./freemapper-print --version` (Windows:
   `.\freemapper-print.exe --version`).

An AI agent that can run commands (Claude Code, Codex) can also do the download, the check and the registration for you: tell it "Read AGENTS.md from github.com/HenryJobst/freemapper-print and set up freemapper-print." Besides the program, the archive holds the READMEs, the licence, the manual and `AGENTS.md`.

### Updates

From version 0.8.0 on, a release build updates itself: `freemapper-print update` installs the newest release in place after asking, checks its minisign signature first and keeps the old version as `freemapper-print.previous`; `freemapper-print update --rollback` goes back. The daily check, after `init`, `check`, `export` and `render` and at the start of `mcp` and `edit`, tells you in one line when a newer version exists. The check asks GitHub for the update manifest and its signature at most once a day, with a User-Agent that names the program, its version and the repository, and sends no data about you or your project. `freemapper-print update --mode off` or `FREEMAPPER_PRINT_UPDATE=off` stops it. A program built from source says how to update it instead. Chapter 2 of the [manual](docs/manual/en.md#2-installation) lists the switches and folders.

## Building from source (for developers)

```sh
git clone https://github.com/HenryJobst/freemapper-print
cd freemapper-print
cargo build --release
```

`rust-toolchain.toml` fixes the Rust version; `rustup` installs it on the first build. Before each commit,
[lefthook](https://github.com/evilmartians/lefthook) checks formatting and clippy (`lefthook install`).

freemapper-print depends on [freemapper-core](https://github.com/HenryJobst/freemapper-core) in a fixed version (a
git tag). For a normal build that is all there is to it, Cargo fetches the crates itself. If you work on
freemapper-core at the same time, check it out next to freemapper-print (`../freemapper-core`) and add the local
folder to `Cargo.toml` for now:

```toml
[patch."https://github.com/HenryJobst/freemapper-core"]
freemapper-text = { path = "../freemapper-core/crates/freemapper-text" }
freemapper-rules = { path = "../freemapper-core/crates/freemapper-rules" }
freemapper-fs = { path = "../freemapper-core/crates/freemapper-fs" }
```

This entry is for development only. `main` never carries a `[patch]`. The freemapper-core README has the details.

## Usage

### An event

```sh
freemapper-print init citysprint --map rummelsburg.omap --title "Stadtsprint Rummelsburg"
freemapper-print check citysprint
freemapper-print export citysprint
```

The map may be an OCAD file (`--map rummelsburg.ocd`). `init` does not report what the import leaves out, so run `check` before the first `export` and read its notes.

`init` creates the project file `freemapper-print.toml` in the folder `citysprint`: one layout at the map's
scale on A4 or A3, a title block, a scale check bar and a proposed contour interval for you to check against the
map. In the file you add more layouts, logos and texts. `check` draws every layout without writing anything and
lists the notes: map too large for the map frame, passe-partout too narrow for the footer, logo unreadable, and so
on. `export` writes one PDF per layout into the folder `out` next to the project file, named after the layout id.
The [manual](docs/manual/en.md#5-setting-up-an-event) describes the project file key by key.

### Courses

```sh
freemapper-print init citysprint --map rummelsburg.omap --title "Stadtsprint Rummelsburg" --courses courses.ppen
freemapper-print check citysprint
freemapper-print numbers accept citysprint --course A --control 49 --sheet
freemapper-print descriptions set citysprint --course A --at auto --fallback back
freemapper-print export citysprint
```

`--courses` takes a `.ppen` file or IOF XML 3.0 (`.xml`). `init` reads it and fits it to the map first, so a
file that does not belong to the map stops `init` before it writes anything. It then creates the layouts, an
assignment for every course and, for a `.ppen`, a control description box. The project file stores the path to
the course file, and every `check` and `export` reads it again, so a change in Purple Pen needs no new `init`. If the file later gets a new course, also one at a new print
scale, `freemapper-print init citysprint --update` takes it into the project: a layout for each new scale, an
assignment for each new course, nothing else changes (`--dry-run` shows it first).

`check` goes through every course and lists the notes: the course does not fit the map, a control lies outside the
frame, a sheet element covers a control, a control number lies on a leg or a map symbol, and so on. For a number in
conflict the note proposes a place. `numbers accept` takes that proposal for one course (`--sheet`) or for every
course on its layout (`--layout-wide`) and appends it to the project file as a `[[numbers]]` table, with
everything before it left unchanged. `--direction` and `--gap` set your own place.

`descriptions set` gives one course a placement of its own for the control description, here a free spot the
program searches, and a back page when none is free. `descriptions` shows where the box of each course went, and
`descriptions accept` keeps the spot it found.

`export` writes one PDF per course or part into the folder `out`, named after it. `--course <NAME>` (repeatable)
exports only those courses, `--single-file` writes all courses into one PDF with a page per course or part, and `--layout`
exports a layout without courses. For a course with forks or loops, `--course Gabel --variant A --variant B`
exports those two variations; `check` lists the codes. A course with map exchanges gives one PDF per part, such as
`Wechsel-1.pdf` and `Wechsel-2.pdf`, and `--course Wechsel-2` exports one of them. The [manual](docs/manual/en.md#8-courses) goes through the
project file keys, the fit errors and the notes.

### Window and corridor orienteering

```sh
freemapper-print masks window stadtsprint --course A --radius 15 --assign
freemapper-print masks corridor stadtsprint --points "-92,2.3;-60,4.4;-28,-2.5;-15.5,58.5" --width 12 --assign --course B
freemapper-print check stadtsprint
```

`masks window` puts a round window around each control of course A, the start and the finish included, and
`--assign` prints the course with it. The radius counts in millimetres on paper; `--controls` picks controls, and
`--radius-for 35=20` gives one control a larger window. At least 3 mm of paper stays between two windows (`--gap`);
where two controls are too close for that, both windows get smaller, and the command names them. `masks corridor` lays a corridor 12 mm wide along the
points, in map mm with the y axis up, as the status bar of the mapping program shows them. Both append a `[[masks]]` table to the
project file; everything before it stays unchanged. `check` then reports controls and overprint under the mask.
The [manual](docs/manual/en.md#11-masks-for-window-and-corridor-orienteering) describes masks, their limits and
Purple Pen's white-out.

### The map alone

```sh
freemapper-print render rummelsburg.omap --out rummelsburg-3000-a3.pdf --paper a3 --scale 3000
```

This writes the sprint map as a PDF on an A3 page at 1:3000, without title or scale check bar. The main options:

- `--paper a4|a3` picks the paper (default A4), `--orientation auto|portrait|landscape` the orientation. With
  `auto` the program takes the orientation that cuts off less of the map.
- `--scale <number>` sets the print scale, for example 4000 for 1:4000. Without it the scale of the map applies.
  At a larger scale the symbols grow as the standard sets: a sprint map at 1:3000 to 133 %, a forest map at
  1:10000 to 150 %. A scale smaller than the standard's base (sprint 1:5000) keeps the symbols at their
  standard size, and the program warns that the print is for training only. Any scale from 1:500 to 1:8000
  (sprint) and from 1:5000 to 1:25000 (forest) is allowed; one with no row in the standard's table gets a
  warning too.
- `--kind sprint|schoolyard|forest` sets the map kind if the program can tell it neither from `freemapper.toml`
  nor from the map file.
- `--show-sheet-objects` also prints freemapper's information block: title, scale, scale bar and credits.
  North lines belong to the map and are in the PDF unless a training view leaves them out.
- `--view <view>` (repeatable) leaves symbols out for a training: `no-paths`, `brown-only`, `no-north-lines`,
  `no:<code>,…` or `only:<code>,…`. With `export` the PDFs then go to `out/<view>`.
- `--lang de|en` picks the language of the messages; without it `FREEMAPPER_LANG` and the system's
  language settings decide.

If the map does not fit on the page, the program writes the PDF anyway and says how many millimetres are
missing. It also lists objects it did not draw, or drew in simplified form.

The base area of a freemapper sprint map (map part `base`) belongs to the map and is always in the PDF. It does
not count for the overflow, because it reaches beyond the map. Print such maps in colour; in greyscale its light
brown is hard to tell from paper.

Print the PDF at actual size (100 %) and switch "fit to page" off. Otherwise the scale is wrong. The manual
explains printing in the chapter
[Printing](docs/manual/en.md#9-printing-at-the-right-scale-at-home-and-in-a-copy-shop).

### The editor in the browser

```sh
freemapper-print edit my-event
```

Opens the project in your browser. The program prints an address on 127.0.0.1 with a random token; `--no-browser`
leaves the browser closed, `--port` fixes the port. The sheet on screen is drawn exactly as in the PDF. You move
elements with the mouse or the arrow keys, drag control numbers or place them in a form, change layouts and
elements in forms, add window and corridor masks, check and export. There is no Save button: every change is in
the project file at once. Ctrl+C ends the editor. The manual explains all of it in the chapter
[The editor in the browser](docs/manual/en.md#12-the-editor-in-the-browser).

### Start without arguments (Windows)

On Windows, a double click on `freemapper-print.exe` (or a bare `freemapper-print` in a console) opens a start
page in your browser. You choose a map and, if you like, a course file in a list on the page, the program creates
the project like `init` and shows the editor. The page also lists your recent projects and opens one with a click.
Done ends the program. On macOS and Linux a start without arguments prints the help. The Windows build compiles it
and tests the rule that detects it; nobody has tried the double click by hand. The
manual describes it in
[Start without arguments](docs/manual/en.md#start-without-arguments).

## With an AI agent

`freemapper-print mcp` starts an MCP server on standard input and output. Through it an AI agent such as Claude
Code runs the same steps as the command line: `project_info`, `check_project`, `list_courses` and `list_descriptions` read,
`init_project`, `update_project`, `masks_window`, `masks_corridor`, `numbers_accept`, `set_layout`, `add_frame_layouts`, `set_element`, `set_description_placement` and `assign_mask`
write into the project file, and `export_project` writes the PDFs. For Claude Code a file `.mcp.json` in the
folder you start Claude Code in is enough:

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

`command` is the absolute path of the unpacked program. The calls take absolute paths only, too, because the
server does not know the agent's working folder. The tools that write do not get in each other's way, and the
comments in the project file stay, apart from a few cases the manual lists. The agent can cancel a long export; it stops after the sheet in hand. The
[manual](docs/manual/en.md#3-with-an-ai-agent) describes every tool, and the example
[`rummelsburg-mcp-session`](examples/rummelsburg-mcp-session/README.md) shows a real session: window
orienteering from a training course, checked and written as a PDF.

For AI agents there is an [AGENTS.md](AGENTS.md), which also ships in every release archive: it tells an agent how to install and update the program and how to use it through MCP or the command line.

## Licence and credit

freemapper-print is licensed [AGPL-3.0-or-later](LICENSE), like freemapper. It takes over code from freemapper
and may take over code from OOM, which is GPL-3 (ADR 0067).

The program embeds the Arimo font (Arial-compatible, SIL Open Font License 1.1). Its licence is in the release
archives as `FONT-LICENSE.txt`.
