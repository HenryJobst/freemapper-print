# Changes

[Deutsche Version](CHANGELOG.de.md) · [User manual](docs/manual/en.md)

All notable changes to freemapper-print are listed here, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Changed

- The READMEs link to the freemapper accounts on Instagram and Facebook.
- The README has a badge for supporting the project through GitHub Sponsors or Ko-fi.
- English comes first: `README.md`, `CHANGELOG.md` and the other documents are English, German is in `X.de.md`.
- freemapper-core v0.59.0 (before: v0.56.0). OCAD maps in NZTM2000 (EPSG:2193, the grid of New Zealand) and in UTM 35N and 36N are read with their coordinate system.

### Fixed

- The page of the editor limits the number of open connections and the time a request may take to send its headers.
- On Windows, `update` and `update --rollback` try again when another program, such as a virus scanner, still holds the file.

## [0.23.0] - 2026-12-28

### Changed

- Existing projects change: a Purple Pen course with map exchanges or map flips now prints in parts, one page per part. Until now the whole course was on one sheet; `split = false` in the `[[assignments]]` row of the course goes back to that. With a map exchange or more than one map flip, several files take the place of `X.pdf`, such as `X-1.pdf` and `X-2.pdf`. An `X.pdf` from an earlier export then stays in the folder and still shows the whole course, so delete it. A course with a single map flip keeps `X.pdf`, now with front and back, and a new export replaces the old file (#35, ADR 0099).
- `export --variant` and `variants` of `export_project` need the course with forks or loops itself. A variation or a part in `--course` or `courses` is an error, on the command line with exit code 2. Until now `--course "Gabel A" --variant B` printed variation A and dropped the B (#35, ADR 0099).
- `$(CoursePart)` in texts from Purple Pen prints the number of the part. It stays empty on a sheet with the whole course (#35, ADR 0099).
- The editor refuses to move an element or a number, or to add a mask, when the map, the course file or another file of the project changed after the sheet was drawn. It draws the sheet again, and you repeat the change (#35, ADR 0099).
- Course sheets with a page size of their own (`page_mm`) can show a different map section. The program now takes the real page to test whether a special object from Purple Pen, such as a water point, fits on the sheet. Until now it took the paper size, A4 if none was given. `centre_map_mm` fixes the centre of the map (ADR 0099).
- freemapper-core moves to v0.56.0.
- CI splits the mutation tests of a pull request into up to 16 parallel jobs, one per started 50 mutants (amendment to ADR 0072).

### Added

- Each part of a course has its own map section, controls, control numbers and control description. Two parts joined by a map flip are front and back of one PDF of two pages, in the same orientation (#35, ADR 0099).
- `part = n` in `[[assignments]]`, `[[numbers]]` and `[[description_placements]]` gives one part a layout, mask, number correction or description placement of its own. `no_mask = true` prints a part without the mask of its course (#35, ADR 0099).
- Commands and MCP tools take a part by name, for example `export --course "X-2"` or `--course "Gabel A-2"` for a part of a variation. The editor lists the parts and edits their rows (#35, ADR 0099).
- `check` and `export` name the parts and files of a course (`course_parts`). `check` warns about front and back of different sizes, a second map flip in a row, too many parts, a mask that shows controls of other parts, a back page that is taken, and rows for parts that do not exist (#35, ADR 0099).
- `check --json`, `export --json` and the MCP tools have the fields `base_course` and `part` for a part. In `export --json` and `export_project`, front and back also have `page` (#35, ADR 0099).

### Fixed

- When a course `Gabel A` has forks as well as `Gabel`, its special objects no longer show on variation A of `Gabel`. The same holds when the program cannot read the forks of `Gabel A` (ADR 0099).
- A crafted course file with a very large number of special objects and variations could take several gigabytes of memory. The program now refuses it with a message (ADR 0099).
- Editor: a corridor drawn on the sheet of one course and assigned to another landed in the wrong place (#35, ADR 0099).
- Editor: a form left open while you chose another sheet wrote to the previous sheet (#35, ADR 0099).
- When two courses have the same name, `check` no longer reports a `[[numbers]]` row as having no effect when only the second course visits its control (#35).
- When several courses have the same name, the note about a control number says that a correction for the sheet applies to all of them. So do the editor and the error message of `numbers accept --layout-wide` (#35).

## [0.22.1] - 2026-12-26

### Fixed

- Sprint maps at 1:1000 that freemapper wrote as OCAD files now print with symbols at the size of the specification. Until now they were a quarter of it (core ADR 0051).
- Sprint maps that freemapper wrote as OCAD files print the same areas and lines as the `.omap`. Until now the beige base area was missing and, depending on the map, water areas, bank lines and paved areas. This includes files written earlier. freemapper does not write areas that reach beyond the drawing area of OCAD to the file, so they are still missing. OCAD files from other programs are read as before (#46, core ADR 0051).
- freemapper-core moves to v0.55.2.

## [0.22.0] - 2026-12-24

### Added

- The control description prints the text lines that Purple Pen has above and below a control, and a key for symbols with a text of their own (#33, ADR 0097).
- The control description can show texts, in place of the symbols or in a column beside them, in German or English. The setting of the course in Purple Pen applies; the element key `content` sets it for a layout (#33, ADR 0097).
- `columns` spreads the control description over up to four columns, on the element of the layout or for one course with `descriptions set --columns` (#33, ADR 0097).
- `check` reports when the texts of the control descriptions cannot be read (`description_texts_unread`) or when own symbol texts exist only in another language (`description_text_language`).
- The program fills in placeholders in texts from Purple Pen, such as `$(CourseName)` or `$(PrintScale)`, for each course sheet. Before, they stood on the map as written. `$(RelayTeam)` and `$(RelayLeg)` become dashes. `check` names unknown placeholders and missing values (#44, ADR 0098).

### Changed

- Course sheets take the appearance settings of Purple Pen: size of the control circles, line width, height, bold type and outline of the control numbers, centre dot and purple. Sheets whose course file differs from the standard here look different than before; `check` names the differences as Info. `course_appearance = "standard"` under `[sources]` goes back to the standard sizes. Values outside the limits do not apply, and `check` warns (#32, ADR 0096).
- freemapper-core moves to v0.53.0 (core ADR 0064, 0065).

### Fixed

- A leg flagged only at its beginning has the symbol 13.1 in the control description, as in Purple Pen. Before, it had 13.2, the symbol for a leg flagged all the way.

## [0.21.0] - 2026-12-23

### Added

- A map issue point from Purple Pen prints as a bar across the marked route to the start, also in the middle of that route. The control description gives it a row of its own with the length to the start. Before, it appeared as a second start. The note that the map issue point is used as the start is gone (#30, ADR 0093).
- The control description has a row for a leg flagged only at its beginning, with the length of that part. If the last leg is flagged only at its end, the finish row has the symbol 14.2. `check` also reports flagged parts of a leg that lie under a mask (#29, ADR 0093).
- All special objects from Purple Pen print. New are the registration mark, the optional crossing point, the temporary construction, the image (PNG and JPEG), the rectangle and the ellipse. `check` only names images the program cannot read (#31, ADR 0094).
- Lines and texts from Purple Pen have the colour, width, line kind and typeface of the course file. Before, they were always single and purple. `check` names the fonts Arimo replaces (#31, ADR 0094).

### Changed

- freemapper-core moves to v0.51.0 (core ADR 0059, 0062, 0063).

### Fixed

- Texts from Purple Pen have their right size. They were about 28 % too small, because the program took the digit height as the font size.
- `scripts/e2e.sh` also ends by itself when a name filter leaves out every test of a file. Before, a Chrome stayed open and the script hung.

## [0.20.1] - 2026-12-23

### Fixed

- `check` and `export` name the Purple Pen special objects that do not print yet: registration mark, optional crossing point, temporary construction and image. Since v0.20.0 they were missing on the sheets without a note. `check` exits 1 for them again (ADR 0092).
- The editor no longer loses steps. If you moved an element with the arrow keys and went on to the next one while the sheet was still being drawn, the waiting steps of the first element were dropped.
- The editor draws the sheet again when a logo or the team table is saved again. Before, the preview kept the old logo until the project, map or course file changed.
- The description of a score course lists the controls by points, lowest first, then by code, as Purple Pen does. Before, it went by code only (ADR 0091).
- The manual describes how a partly flagged leg prints since v0.20.0.
- The German manual links TOML at `https://toml.io/en/`. The German address `toml.io/de/` no longer exists.

## [0.20.0] - 2026-12-15

### Changed

- Score courses show the points of their controls. In the description they stand in the column the course's `score-column` names (A, B, H or none), and on the map the new layout key `score_points` can write them behind the code (`33-5` or `33(5)`; off by default). `set_layout` and the editor's layout form take it. freemapper-core moves to v0.46.0 (core ADR 0058), ADR 0091.
- A leg that Purple Pen flags only at its beginning or its end (`beginning-part`, `end-part`) now prints dashed like a marked route up to or from the bend, and a solid line for the rest. Before, it printed solid all the way. The map issue point in the middle of a leg is not drawn yet. freemapper-core moves to v0.45.0 for this (core ADR 0057).
- The editor has its own look (ADR 0090), light and dark: flat colour with the orange of the control flag as its accent, a pictogram before each tree row and each note, a silver background behind the sheet, restyled menus and controls. The buttons "Check all sheets" and "This sheet as PDF" now also sit above the sheet. Title block, logo, scale check bar, credit and copyright lines and the control descriptions each have their own pictogram. The sheet is fitted again when notes appear or disappear, so it is no longer cut off at the bottom.
- freemapper-core moves to v0.43.0. The editor's look now comes from the core (`suite-signage.css`, only with the class `signage` on `<body>`, core ADR 0055); the pages of freemapper and courseplan do not change because of it.
- freemapper-core moves to v0.44.0. `Stop` has the field `points` (Purple Pen `course-control/@points`); print does not use it yet.
- freemapper-core moves to v0.42.0. `check` no longer reports the Purple Pen special objects registration mark, optional crossing point, temporary construction, image and descriptions as an unknown element.
- freemapper-core moves to v0.41.1 and serde to 1.0.230, because serde 1.0.229 was yanked.
- freemapper-core moves to v0.40.0, which brings the free scale ranges and reads an `.ocd` below 1:4000 with enlarged symbols.
- Printing at free scales (ADR 0089): maps from freemapper at any scale from 1:500 to 1:8000 (sprint) and from 1:5000 to 1:25000 (forest) print without the symbols growing twice. The symbol factor is the enlargement at the print scale divided by the one at the map scale. A scale outside the range is refused, and the message names the range. This holds for an `.ocd` that freemapper wrote at such a scale too: freemapper-core now reads the sprint symbols of an OCAD file with a scale denominator below 4000 enlarged the way freemapper writes them. Before, such a file printed at 1:3000 with the symbols at 75 % of the standard size, at 1:2000 at 50 %. At 1:1000 nothing changes, because a schoolyard map without a school-set symbol cannot be told from a sprint map there.
- A print scale with no row in the standard's table that enlarges the symbols (for example sprint 1:2000) warns with a text of its own saying the symbols grow by the same rule, instead of claiming the map is reduced. Without `freemapper.toml` the map kind is recognised across the whole range.

### Fixed

- After "Done" the editor replaces its page with one that says "The editor has ended". Before, an editor that looked at work but no longer answered stayed on screen.
- In the editor's menu bar, a second menu that opens closes the first. A click elsewhere, a click on an entry and Escape also close an open menu.
- The control description counts the controls from the course's first control number (`control-number` in the `.ppen`), like the numbers on the map. It used to start at 1 every time.

### Security

- `serde_json` 1.0.157 fixes RUSTSEC-2026-0649; freemapper-core moves to v0.39.0 for it. The program does not use the affected `RawValue`. The version is younger than two weeks; security fixes are exempt from that rule (ADR 0089).

## [0.19.0] - 2026-12-06

### Added

- Reads OCAD files (`.ocd`, OCAD 12 and later) in every command, wherever an `.omap` was taken: `render`, `init`, `check`, `export`, `frames`, the editor, the start page and the MCP tools (ADR 0087, issue #25). The program recognises the file by its first bytes, not by its name. Symbols are matched by number to the built-in sets, ISSprOM 2019 and the school map 2019, and the map prints with the colours and symbols of that set. A symbol the sets do not know is left out and named, never guessed. A file with a format older than OCAD 12, one where no object gets a symbol, and a damaged one are refused with a sentence that says what to do.
- Import notes with stable kinds: `ocd_symbol_unmapped`, `ocd_mostly_unmapped`, `ocd_object_unsupported`, `ocd_objects_cut` and `ocd_forest_symbols` (warnings), `ocd_template_ignored`, `ocd_hidden_ignored` and `ocd_sheet_objects_ignored` (Info), in German and English. `check` prints them once before the notes of the sheets, `export --json` puts them first in `notes`, and `check --json` and `check_project` carry them in the new list `map_file`, which is left out when empty. `version` stays 1. A warning there sets `needs_attention`, so `check` exits 1 for an OCAD map with unmapped symbols even when every sheet is clean. `init` does not print the notes: run `check` before the first `export`.
- Limits, all named in the manual (chapter 5): maps with their own symbol numbers print few objects or are refused, and a forest map drawn to ISOM is matched against the sprint and school sets and prints with sprint symbols, which is why `check` warns (`ocd_forest_symbols`) when the map kind is `forest`; the way out for both is to save the map as `.omap` in OpenOrienteering Mapper; an OCAD file has no paper frames, so `frames` reports none; background maps, graphics, images and OCAD's course-setting objects are not printed; framed and formatted texts print as plain text; rotated area patterns are not read. A file that freemapper wrote prints without its sheet objects and without the walkable-area fill, and centred or right-aligned texts lose their alignment.

### Changed

- The help texts, the start page and the MCP tool descriptions say "map file" and name `.ocd` next to `.omap`. The file picker lists both.
- Takes freemapper-core v0.38.0, which reads OCAD files, after v0.37.0 (course data for freemapper-courseplan). The printed PDFs of all examples stay byte for byte the same.

## [0.18.0] - 2026-12-06

### Added

- Courses with forks and loops from Purple Pen print (ADR 0086, issue #22). Each chosen variation becomes a course of its own named `<course> <code>`, with its own sheet and PDF (`Gabel A.pdf`), the control numbers and control description of its route, and its length. The codes follow Purple Pen's letters; upper and lower case count. You choose the variations in three places: `variations = ["A", "B"]` on the course's `[[assignments]]` row, a team table from Purple Pen's IOF XML relay export under `[sources] assignments` (every variation a team runs), or `export --course Gabel --variant A` for one export, which replaces the other two. `--course "Gabel A"` exports one variation. A variation has no rows of its own: the course's layout, mask, description placement and number corrections apply to all its variations, and `numbers accept`, `descriptions set`/`accept` and `masks window --assign` given a variation write the course's row. These commands also reach a variation the project file does not choose; given the course name itself, `numbers accept`, `masks window` and `descriptions accept` stop with exit code 2 and name its first codes, and `descriptions --course Gabel` lists the chosen variations. At most 500 variations of one course and 2000 over all courses print per run.
- `check` prints a line per course with forks or loops (number of variations, the variations that print, the first codes). `check --json` and the MCP tool `check_project` have the field `variations`, `list_courses` and `project_info` have `variation_courses`, and `export_project` takes `variants`. Each entry has `count_saturated`, true when there are too many variations to count. New note kinds: `course_variations_unreadable`, `variation_unknown`, `variation_too_many`, `variation_too_many_in_all`, `variation_assignments_unmatched`, `variation_team_rows_unmatched`, `variation_family_unknown`, `variation_name_taken`, `variation_control_not_visited`, `stale_variation_row` and `stale_variations`; `version` stays 1.
- The MCP tool `set_variations` (`project`, `course`, `codes`, `layout`) writes `variations` on the assignment of a course with forks or loops, so an assistant without a command line can keep a choice. It checks the codes against the course file as `--variant` does. The server now has eighteen tools.
- `check` warns about a row of the project file that names a variation, such as `course = "Gabel A"` in `[[assignments]]`, `[[numbers]]` or `[[description_placements]]`: a variation has no rows of its own, so the row has no effect, and the note names the course to write it for. `variations` on a course without forks or loops gets a warning too. Rows of the team table that give no variation are a warning, and course families the course file lacks come in one Info line that names the first ten.

### Changed

- A course with forks or loops and no chosen variation is still left out, but the note `course_variations` now says how many variations it has, lists the codes (up to 50) and names the ways to choose. A course whose forks or loops the program cannot read, for example a loop inside a loop, is left out with a note that names the reason.
- `export` writes nothing and exits 1 when the project file chooses a variation that cannot print: an unknown code, more than 500 variations, or a variation named like another course. That holds also when `--course` selects another course. `--variant` with an unknown or empty code, on a course without forks or loops, or without exactly one `--course` exits 2, and so does `--course` naming a course with forks or loops but no chosen variation. An empty code in `variations` stops the project from loading. `export_project` refuses `variants` without `courses`.
- The core pin moves from freemapper-core v0.34.0 to v0.36.0, which reads forks and loops and the team table.

## [0.17.0] - 2026-12-05

### Added

- `check --json` and `export --json` print the result as one JSON document on stdout and nothing else (ADR 0085, issue #21), for programs such as freemapper-courseplan that call freemapper-print. The document is the result of the MCP tools `check_project` and `export_project`, with a top-level field `version` (currently 1) and without the 200-entry limit. `version` rises on an incompatible change; added fields do not raise it. Codes, severities and field names are stable, while the texts follow `--lang`. The exit code stays as without `--json`. An error is still text on stderr with an empty stdout. With `--json`, the update progress and result lines in mode `install` go to stderr.
- `init --update` takes new print scales and courses from the course file into an existing project (ADR 0084, issue #20). For each print scale without a layout the command adds a layout as `init` builds it, and for each course without an assignment an assignment. Everything else stays byte for byte, comments and hand-edited layouts included. The course file comes from `[sources] courses`; a different file given with `--courses` is refused (exit 2), and you change it by hand. Only a layout with `crop = true` counts as the course layout of a scale; the layout of a plain `init` and the layouts from paper frames do not. A course that is assigned stays, also when its scale changed; the note says how to give it another layout. Before the first write the program tries every edit in memory. The report lists what was added and, as notes, assignments that no longer fit the course file; it removes nothing. `--dry-run` computes everything and writes nothing. The report of `--update` goes to stdout, while the results of `init` and `frames` still go to stderr.
- The MCP tool `update_project` (`project`, `courses`, `dry_run`) does the same and gives the same messages. Its lists end at 200 entries, and `more_*` counts the rest. The server now has seventeen tools.
- A start without arguments opens a start page on Windows (ADR 0083, issue #23). A double click on `freemapper-print.exe`, or a bare `freemapper-print` in a console, prints the address and opens the page in the browser. There you create a project from a map and, if you like, a course file (the program does what `init` does and shows the editor), open a project folder, or click one of the last ten projects. Maps, course files and folders are chosen in a list on the page itself; the page needs no file dialog of the system. The proposed folder is `Documents\freemapper\<map name>-<date>` with the UTC date. A folder that holds a project is offered for opening and never overwritten. Done ends the program. macOS and Linux still print the help. The Windows build compiles it and tests the detection rule; nobody has tried the double click by hand.
- Browser test of the start page: `scripts/e2e.sh` starts the program with `FREEMAPPER_PRINT_FORCE_START=1` in a temporary home folder, creates a project from the Lübeck map, ends the program with Done, starts it again and opens the project from the list. Further tests check that a folder with a project is offered for opening and stays untouched, and that Done on the start page ends the program.

## [0.16.0] - 2026-11-30

### Added

- The control description can be placed per course (ADR 0081). A row `[[description_placements]]` in the project file gives a course a fixed position (`at` with an anchor) or `at = "auto"`: the program then looks for a spot where the box covers no part of the course, no control number, no other element and as little map as possible. If the box does not fit, its cells get smaller in steps (7, 6.5, 6, 5.5, 5, 4 mm), never below `[print] min_cell_mm` (default 4; Berlin and Brandenburg, for example, ask for 5). If no spot is free, `fallback` decides: print the box anyway with a warning (`warn`), leave it out (`omit`) or put it on a second page of the course's PDF (`back`). A project without the table prints as before.
- The command `descriptions` lists each course's row and where its box went; `descriptions set` writes a row, and `descriptions accept` turns the spot the program found into a fixed position. Both take `--dry-run`, which makes every check of the write and writes nothing. The MCP tools `list_descriptions` and `set_description_placement` take the same values and give the same answers and messages, and `check_project` reports each box in the field `description`. The editor moves the description of a course on its own sheet and has a form for position, fallback and cell size.
- Six new notes: cells under the standard 5 mm, cells under `min_cell_mm`, description left out, description on a back page, description over another element, and a box that `warn` had to put over control numbers.
- Browser tests of the editor (ADR 0082). `scripts/e2e.sh` starts the editor on a copy of the Lübeck example and drives it with mouse and keyboard in Chrome: select and drag the control description, arrow keys, the stop at the page edge, undo and redo, the description form, a course shown on a layout that is not its own, and Done. Each test checks the project file on disk. The tests use Node 22.12 or newer, `playwright-core` 1.65.1 and the installed Chrome. They are not part of `cargo test` or CI.

### Changed

- In the editor, Shift with an arrow key moves the selected element by 5 mm instead of 1 mm. Without Shift the step stays 0.5 mm.

## [0.15.0] - 2026-11-28

### Changed

- Paper: A6, A5 and A2 join A4 and A3. A layout takes `paper = "A5"`, `render` takes `--paper a5`, and the MCP tool `set_layout` and the editor offer all five. The layouts that paper frames create use their paper, not `page_mm`. Projects with a free page keep working (ADR 0080, core v0.34.0).

## [0.14.0] - 2026-11-27

### Added

- Paper frames: `init` and the new command `frames` (MCP tool `add_frame_layouts`, button in the editor) turn the frames freemapper keeps in `templates/paper-frame.omap` (A6 to A2, landscape or portrait) into layouts, centred on the frame and printed at the map scale; A6, A5 and A2 are free pages. A layout that prints a frame already is left alone (ADR 0079). The summary of `check` and `export` names a free page by its size, not as A4.
- The README shows version, downloads, commits and CI as badges in three groups, like freemapper. A daily workflow counts the downloads of the program archives (not the checksums or update files) and keeps the result on the branch `badges` (as in freemapper, ADR 0177).
- Issues of users stand out: a workflow sets the label `von-nutzer` on every issue that does not come from the owner or a collaborator; two forms (bug, request) ask for the version, the map and what happened (ADR 0078).
- ADR 0077 records the findings on running tests and mutation tests: a survivor is closed by a test that pins the value, `cargo test` runs in two steps, the mutation job stays on the diff, `cargo hack` runs without `--locked`, and the badges are written in a fixed order. Two measurements are added: `cargo nextest` gains nothing on 723 tests (the earlier figure came from a noisy run, the rejection stands), and `opt-level = 3` for dependencies cuts the test run from 4:03 to 0:48 min but lengthens the cold build from 4:16 to 13:05 min, so no profile is added.

### Changed

- Core pin v0.32.0 → v0.33.0 (the contract reserves the words of the paper frames).
- Core pin v0.31.1 → v0.32.0 (the page fonts become public there; nothing changes in the PDFs of freemapper-print).
- The `hack` gate runs with `--locked` and without `--no-dev-deps`, which rewrote `Cargo.lock` and the manifests. It now also builds the dev dependencies (ADR 0077).
- rmcp goes from 3.6.0 to 3.9.0 (with `rmcp-macros` 3.9.0; 3.10.0 and later are younger than two weeks, ADR 0006). The release fixes RUSTSEC-2026-0457 and RUSTSEC-2026-0462, so `deny.toml` loses both ignores (ADR 0068, amendment).

## [0.13.0] - 2026-11-20

### Added

- A forest example, `examples/siebengebirge-views`: one generated forest map printed complete, as contour orienteering (contours only) and as ultimate orienteering (no paths), with a comparison image. The manual shows training views in chapter 6 with it (ADR 0075).
- The editor and the MCP server know training views (ADR 0071, amendment): the layout form of the editor has a field for the view, `set_layout` takes `view`, and `export_project` takes `views` for a single export, as `export --view` does.
- Two badges in the READMEs: the number of tests and the test budget (10 min). `docs/tests.json` holds both; `scripts/check.sh tests` counts the `#[test]` in the sources and fails on a difference (`tests --fix` rewrites it), and the Linux test run in CI fails when it exceeds the budget (ADR 0074).

### Changed

- The preview images of the examples and the figures of the manual are WebP instead of JPEG and PNG, and the READMEs and the manual point to them (ADR 0076).

## [0.12.1] - 2026-11-20

### Fixed

- The training views `no-north-lines` and `brown-only` now really leave the north lines out: freemapper-core v0.31.1 knows the symbols 601.1 to 601.4, which stayed on the map before (the bug sat in the core from v0.30.0). freemapper-core moves from v0.30.1 to v0.31.1 for it.

### Changed

- Version 0.12.0 was tagged but never published, because the north-line bug above came to light during the release. This version carries its content (see the 0.12.0 entry) and the fix.

### Added

- CI mutates the Rust lines a branch changes (`cargo-mutants --in-diff`, job `mutants`) and fails when a test does not catch a mutant; a job `hack` checks the workspace with each feature alone; `scripts/check.sh complexity` fails above the cognitive complexity of 35 (`clippy.toml`); `scripts/check.sh sbom` compares `docs/sbom.cdx.json`, the CycloneDX list of the CLI's dependencies, with a fresh one. `cargo-nextest` was measured and rejected: it is slower here (ADR 0072).
- A property test with `proptest` for the `--points` parser: written points read back unchanged, and any text is read or refused (ADR 0072).

### Changed

- `scripts/check.sh architecture` fails when the library `freemapper-print` depends on the CLI or on a crate only the CLI may use (command line, servers, network client, settings folders); a new crate has to be placed in a layer (ADR 0073).
- The mutation gate counts a mutant that runs into the timeout (exit code 3, for example an endless loop) as caught, as in the other three repositories; surviving mutants and a failed baseline still fail it (amendment to ADR 0072).

## [0.12.0] - 2026-11-20

### Added

- The READMEs carry badges for line coverage, MSRV, ADRs, the number of checks and the licence. `scripts/badges.sh` writes them from the data in the repository, and the check fails when they are out of date (amendment to ADR 0070).
- Training views (ADR 0071): `render --view` and `export --view` (repeatable) leave a class of symbols out of the map before it is drawn: `no-paths`, `brown-only`, `no-north-lines`, or a list `no:<code>,…` and `only:<code>,…`. The information block, the credit lines, the course overprint and the masks stay. `export` writes the PDFs to `out/<view>` unless you give `--out-dir`. A layout can carry the view for good as `view = [...]` in the project file; a view without north lines also stops the generated ones.
- CI checks the repository's own housekeeping: `scripts/check.sh` bundles the gates for the licence line, the spelling of the English documents, internal links, secrets in the history, declared but unused dependencies, action pins, the ADR index, the changelog pair, rustdoc without warnings, line coverage and the MSRV (ADR 0070). `lefthook.yml` runs the fast gates before a commit and `secrets` before a push.
- Every Rust file carries the line `// SPDX-License-Identifier: AGPL-3.0-or-later`.
- The READMEs, the manual and AGENTS.md link to the suite website, https://freemapper.de. A release starts the website build through a new job in `release.yml` (ADR 0069); without the secret `SITE_DISPATCH_TOKEN` the job does nothing.
- `deny.toml` and a CI job that runs `cargo deny check` on the dependencies: licences, known vulnerabilities, sources (ADR 0068). Two advisories about the HTTP and OAuth client of rmcp, which print does not build, are ignored with their reasons in the file.

### Changed

- freemapper-core goes to v0.30.1 (training views, ADR 0071 here). Print output stays the same.
- The coverage job reports the measurement on every run and catches a `docs/coverage.json` that is not committed yet; both were invisible before.
- `deny.toml` ignores `RUSTSEC-2026-0543`: `chrono` is unmaintained but reaches print through rmcp and schemars, and neither can drop it; the advisory names missing maintenance, not a vulnerability (amendment to ADR 0068).
- freemapper-core moves to v0.29.1: its manifest sets `default-features = false` on the workspace entry now, so cargo before 1.99 reads it again. The MSRV therefore stays 1.88 and is checked with 1.88.0 from now on (ADR 0070, amendment).
- The unused dependencies `pdf-writer`, `quick-xml` and `subsetter` are gone. `schemars` stays with a `cargo-machete` exception, because the `JsonSchema` derive expands to paths in it.
- Line coverage is measured: 96.6 %. `docs/coverage.json` holds the last measurement, the floor sits at 95.0 %, and a run below it fails.
- freemapper-core goes from v0.28.0 to v0.29.0: the core reads fonts with skrifa instead of the unmaintained ttf-parser (ADR 0037 there). Print output stays the same. `deny.toml` loses its ignore for RUSTSEC-2026-0192.
- The unused direct dependency on `ttf-parser` is removed.

## [0.11.0] - 2026-11-15

### Added

- `init --courses` takes the event date and the organiser from an IOF XML course file (`Event/StartTime/Date`, `Event/Organiser/Name`, as freemapper-courseplan 0.17.0 writes them) into `[event]`, so `{date}` and `{organiser}` need no second entry (ADR 0066). A date that is not a plain `YYYY-MM-DD` is left out.

### Changed

- Licence: AGPL-3.0-or-later instead of GPL-3.0-or-later (ADR 0067), like freemapper, freemapper-core and the other app. Whoever runs a modified version as a network service must offer its source. Releases up to now stay GPL-3.0-or-later.
- freemapper-core goes from v0.25.0 to v0.28.0 (ADR 0034 there for the course date, and its licence is AGPL-3.0-or-later, ADR 0035 there). Print output stays the same.

## [0.10.0] - 2026-11-13

### Changed

- `init` takes the contour interval from the `freemapper.toml` next to the map when it names one (`[contours] interval_m`, which freemapper writes when the interval differs from the standard of the map kind; core contract v0.25.0, decision 0065). Without it, the proposal for the kind stays. The comment in the project file and the hint after `init` say where the value comes from.
- The core pin moves to freemapper-core v0.25.0.

## [0.9.0] - 2026-11-13

### Added

- The manual now has figures, at the same places in both languages: sheets with title block, logo and passe-partout, a course sheet with its description box, masks for window and corridor orienteering, and the editor in the browser. They are made from the maps of Remo Madella (MOO Challenge Berlin 2025), who confirmed that they may serve as example maps in the public project. The courses on the course sheets come from freemapper-courseplan 0.14.1, and the window figure shows the default windows with their gap. Source and method are in `docs/manual/img/README.md` (decision 0062).
- The README in both languages shows these figures as its examples, each picture linked to its manual chapter, and a sheet at the top that links to the examples. The "Status" section starts with the current version and its date, and the section on the suite names the pinned freemapper-core version.
- A test (`tests/examples.rs`) loads every example project and checks that its map, course file and logos exist and that each `ATTRIBUTION.txt` names the map author.

### Changed

- The core pin moves to freemapper-core v0.24.0. A PDF leaves out what the map frame cannot show (core decision 0031), so the PDF of a cropped sheet is smaller: 15 to 42 percent on the Gleisdreieck examples, whose map is much larger than the frame, and by 1 percent or less where the map nearly fits. The output stays pixel for pixel the same at 150 dpi, only the bytes differ. Since v0.24.0 a PDF also writes its paths compactly: coordinates rounded to 3 decimals, small shapes relative to their first point (core decision 0032; Bézier fitting was measured and dropped, it saved 8 percent more at five times the pixel differences). The example sheets shrink by about 80 percent, from 25.8 to 5.4 MB, and the tests' reference PDFs and the example PDFs were written again, the former because the tests compare them byte for byte.
- The example projects in `examples/` are new, seven of them on the maps "Gleisdreieck" and "Rummelsburger Bucht" by Remo Madella (MOO Challenge Berlin 2025): scales, layouts, competition courses (also as IOF XML), a club training with two courses, window and corridor orienteering, and a recorded MCP session. Each has its own copy of the map, the courses from freemapper-courseplan 0.14.1, the PDFs and a preview. The earlier examples on Lübeck and Berlin maps are test fixtures now, in `tests/fixtures/examples/`. The manual links to the new examples and quotes their output (decision 0064).
- Windows from `masks window` no longer overlap (decision 0063). At least 3 mm on paper stay free between two windows, set with `--gap` (MCP: `gap`, a field of its own in the editor). Where two controls are too close for that, both windows shrink in proportion to their radius, and the command names them. No window gets smaller than 5 mm; if the gap would need that, the command writes nothing and says what to leave out. Masks written by hand in the project file stay as they are.
- A release needs one approval instead of two (decision 0061): only the job that signs uses the `release` environment. Every release is built with the updater and signed; without the signing secret it fails before anything is published.

## [0.8.0] - 2026-11-12

### Added

- `freemapper-print update` installs the newest release over the running program after asking (decision 0060). It checks the minisign signature of the release manifest and the SHA-256 of the program first and installs nothing that does not verify. Switches: `--check` (exit code 10 when a newer version exists), `--yes`, `--version <X.Y.Z>`, `--rollback` and `--mode notify|install|off`. The replaced version stays next to the program as `freemapper-print.previous`.
- A daily check, at most once in 24 hours and with a limit of 3 seconds, runs after `init`, `check`, `export` and `render` and at the start of `mcp` and `edit`. In mode `notify` (the default) it prints one line on stderr when a newer version exists. In mode `install` it installs the version after a command that ended with exit code 0, never in `mcp` or `edit`. `update --mode off` or `FREEMAPPER_PRINT_UPDATE=off` stops the check.
- The check requests only the update manifest and its signature from the GitHub releases, with a User-Agent that names the program, its version and the repository, and sends no data about the person or the project. The setting lives in `settings.toml` in the configuration folder and the record of the last check in `update-check.json` in the cache folder; `FREEMAPPER_PRINT_CONFIG_DIR` and `FREEMAPPER_PRINT_CACHE_DIR` name other folders.
- The MCP server has two more tools, `check_update` and `install_update` (the latter installs only with `confirm: true`), and puts a note on its first result when a newer version exists. A program built from source, or by a release built without the signing key, says so and names the releases page.

### Changed

- The MCP server has thirteen tools instead of eleven. The release workflow signs an update manifest with the key freemapper uses, and publishes the programs as single gzip files next to the archives; without the signing secret a release is built as before and its programs say they cannot update themselves.

### Fixed

- The editor shortens a logo path to its file name whichever system wrote it (`/home/…` on Windows as well as `C:\…`), so the page never shows the folders of another system.

## [0.7.0] - 2026-11-12

### Added

- `freemapper-print edit`: the browser editor (decision 0059). It shows the sheet drawn exactly as in the PDF, lets you move elements with the mouse or the arrow keys and drag control numbers or place them in a form, changes layouts and elements in forms and adds window and corridor masks, also with a typed route and no mouse. The editor checks all sheets and writes the PDFs into a folder whose path you type; Stop ends the export after the sheet in hand.
- Every change is written to the project file at once, so there is no Save button. Undo and redo (Ctrl+Z) restore the whole file. If another program changes the file, the page shows a bar with Reload, and undo never writes over the outside change.
- The editor listens on 127.0.0.1 only, and its address carries a random token. The page speaks German or English (`--lang`, `FREEMAPPER_LANG`, else the browser). The manual has a new chapter 12 for it.

### Changed

- The core pin moves to freemapper-core v0.21.1 (`freemapper-web` and the suite's shared page assets).

## [0.6.2] - 2026-11-11

### Added

- A layout can set `page_mm = [width, height]` (portrait, 10 to 5080 mm a side) instead of `paper`, for a map larger than A3 at map scale (decision 0058). `set_layout` takes `page_mm` too; `null` goes back to the paper. A page larger than A3 gets the note that an office printer will not take it. The command line `render` stays on A4 and A3.

### Changed

- Core pin moves to freemapper-core v0.20.0 (free page size and the source position of each object in the page builder). Print uses the free page size (see Added); the source positions it does not use yet.
- The map kind and the reader of `freemapper.toml` come from freemapper-contract (freemapper-core v0.19.0, decision 0057), one type for the suite. Behaviour is unchanged.
- `AGENTS.md` puts the command line first and MCP second: an agent that can run commands does the job with a few blocking calls instead of one turn per tool call. MCP stays the way for assistants without a shell. The command-line section names what only MCP offers (`project_info`, `list_courses`, `set_layout`, `set_element`, `assign_mask`) and how to do it in the project file instead.

## [0.6.1] - 2026-11-11

### Changed

- The print rules (the profile `iof-print`, the map kinds, the symbol size table by print scale, the course symbol sizes) come from freemapper-core v0.16.0 now (decision 0056), so freemapper-courseplan uses the same values as the sheet. Output is unchanged.
- The course overprint (start, controls, finish, legs, special objects, control numbers) comes from freemapper-core v0.15.0 now (decision 0055), so the browser editor of freemapper-courseplan draws the same symbols as the sheet. Output is unchanged.

### Added

- `AGENTS.md` tells an AI agent how to install freemapper-print from the release archives and how to use it through MCP or the command line, with the real message texts for the common failures. It is written in English and ships in every release archive next to the READMEs. The manual (chapter 3) and the README say how to have an agent set the program up from it.

### Fixed

- A crafted map can no longer multiply the work of a page build through Bézier curves: the renderer flattens at most one million points per path (freemapper-core v0.14.1). Ordinary maps are unchanged.

## [0.6.0] - 2026-11-11

### Added

- `freemapper-print mcp` starts an MCP server on standard input and output, through which an AI agent such as Claude Code works with the program (ADR 0004, ADR 0054). It has eleven tools: `project_info`, `check_project` and `list_courses` read a project; `init_project`, `masks_window`, `masks_corridor`, `numbers_accept`, `set_layout`, `set_element` and `assign_mask` write into the project file and keep its comments, apart from a few cases the manual lists; `export_project` writes the PDFs. Paths must be absolute. An error comes back with the message the command line prints, and the project file stays as it was. When an export fails at one sheet, the message names the PDFs it wrote before. An input a tool does not know is an error that names it. Calls that write run one after the other, also when the agent sends several at once. The results are JSON. A list of files, sheets, courses, mask variants or assignments has at most 200 entries, plus at most 200 notes; the rest is counted. Where a command-line message names an option, the server names the tool and its input. Chapter 3 of the manual describes the setup with a `.mcp.json` and every tool.
- `set_layout`, `set_element` and `assign_mask` change layouts, sheet elements and assignments in the project file without editing it by hand. They change only the lines that must change and check the changed file before they write it.
- When the agent cancels `export_project` or closes the connection, the export stops after the sheet it is drawing. The PDFs before it stay whole, and no partial file is left.
- Example [`rummelsburg-mcp-session`](examples/rummelsburg-mcp-session/README.md): a recorded session in which an agent turns the Viktoriapark training into window orienteering, checks it and writes the PDF.

### Fixed

- If `freemapper.toml` names a map kind the program does not know (from a newer freemapper, say), the file no longer counts as broken (ADR 0052). The map kind then comes from the map file or from `--kind`, and `init` still takes the title from the file. Before, the title was lost and the note for a broken file appeared.

### Changed

- The work of the commands now sits in a module `ops`, apart from the terminal output, so that the command line and the MCP server share the same steps. The command-line output stays byte-identical, checked with 136 runs in both languages. The library's export loops can stop between two sheets through a callback (`export::Proceed`); existing callers do not change.
- The shared building blocks come from freemapper-core v0.14.0 (candidates without float noise, `MapGrid`, the suite contract). Output is unchanged.
- The page builder (map, print scale and paper in, finished page out) comes from freemapper-core (ADR 0053). The scale rules stay here; the builder is given the symbol and geometry factors. The example PDFs stay byte-identical.
- The renderer (page model, symbol drawing, PDF writer, Arimo font) comes from freemapper-core as `freemapper-render` (ADR 0051). The example PDFs stay byte-identical.
- Tests: every test run now reads four maps from freemapper (schoolyard 1:1000, sprint 1:4000, a map from freemapper 0.9.0 and one with an unknown map kind) and compares map kind, title, sheet objects, base area and extent with the expected values from `freemapper-contract` (decision 0050). If freemapper changes a tag or a key of `freemapper.toml`, these tests fail before a sheet is printed wrong.

## [0.5.1] - 2026-11-10

### Fixed

- Example `berlin-viktoriapark-training`: a new course of 1.8 km with 11 controls on building corners, corners of open land and paths instead of nine controls at building corners.
- The scale bar from freemapper v0.9.0 (tag `freemapper:source=scale-bar`) counts as part of the information block and is no longer printed as map content.
- `init` takes the title from the `freemapper.toml` next to the map before it falls back to the file name.

### Changed

- The description symbols from Purple Pen come from freemapper-core v0.6.0 (ADR 0049); output is unchanged.
- The shared crates now come from freemapper-core v0.6.0 (Purple Pen writer, object ids). Output is unchanged.
- White-out areas from Purple Pen are named `whiteout-<n>` with Purple Pen's own number instead of the place in the file, so deleting or reordering one no longer changes what another means. Check project files that name `whiteout-1` and so on with `check` (ADR 0048).

## [0.5.0] - 2026-11-10

### Added

- Masks for window and corridor orienteering in the project file (ADR 0045). A `[[masks]]` table has an id and
  polygons made of an outline and holes, the windows. The points are map mm with the y axis up, as OOM shows them
  and as `centre_map_mm` takes them. `mask = "…"` in `[[assignments]]` gives a course its mask, and several courses
  may share one. On loading, the program checks every mask and reports an error with file, line and field, such
  as a hole outside its outline or a ring that crosses itself.
- Masks print. On the sheet of a course with a mask the map is missing in the masked area; outside the outline and
  in the windows it shows, and overlapping windows make one window. The course overprint, the description box, the
  sheet elements and the footer stay visible, the legs between the windows included. Without a mask of its own, a
  course gets Purple Pen's white-out areas, each on its own, also where they overlap. A sheet applies at most 1000
  masks; when a course has more, the rest are left out and `check` warns. Sheets without a mask stay the same byte
  for byte.
- `masks window` writes a mask with round windows around the controls of a course (ADR 0047). The radius counts
  in millimetres on paper, 15 mm by default; `--radius-for` gives single controls a radius of their own,
  `--controls` picks controls by code or number, and `--assign` prints the course with it. The start and the finish
  get a window too, unless `--no-start` or `--no-finish` leaves it out. The output and the comment in the project
  file name the start and the finish as such, not by the codes `STA1` and `FIN1`. The mask keeps the windows in map
  mm; after a change of print scale, run the command again.
- `masks corridor` turns a line you give with `--points` into a corridor as wide as `--width` (10 mm on paper by
  default). There is no automatic corridor. The command refuses a bend too sharp for the width, or a line that
  crosses itself, and names the place; for a crossing, the point where the edges meet.
- Both commands append the table to the project file as text, with a comment on how it was made; everything
  before it stays unchanged. They never change a mask that exists. If the file writes its assignments as
  `assignments = [...]`, `--assign` stops with exit code 2 and leaves the file as it was.
- `check` looks at course sheets with a mask (ADR 0046). It warns when a control, the start or the finish lies
  where the mask hides the map, and counts by kind what of the course overprint lies there: marked routes,
  crossing points, forbidden routes, out-of-bounds boundaries, out-of-bounds and dangerous areas, texts. The
  overprint prints all the same. It also warns when a mask hides the whole map frame, and says for information
  when a mask hides nothing in the frame or no course uses it; white-out areas from Purple Pen that hide nothing
  share one line per course. It warns when a sheet element or the footer covers part of a window. When the project
  file names a white-out area by its number (`whiteout-<n>`), `check` says where that area lies, because the number
  follows the order in the course file and can mean another area after a change in Purple Pen. When the check
  reaches its limit, `check` says that it checked only part of the sheet.
- Two examples: `luebeck-training-window` (window orienteering with eight controls) and
  `luebeck-training-corridor` (corridor orienteering along three streets of Lübeck's old town). The manual has a
  chapter 11 on masks.

### Changed

- The note on white-out areas in the course file now starts with "Info:" and no longer counts toward the exit
  code of `check`, because white-outs print.
- The program reads a project file of at most 16 MB and refuses a larger one before reading it. A file within the
  limits for masks needs about 4 MB at most.
- The last line of `check` counts in the right number: "With notes: 1 of 1 course, 0 of 1 layout sheet."

## [0.4.0] - 2026-11-10

### Changed

- Program texts, rule profiles and file writes now come from freemapper-core (`freemapper-text`,
  `freemapper-rules`, `freemapper-fs`; ADR 0042). The printed sheets and all other output stay the same, and the
  example PDFs are byte for byte identical.
- The map reader, the course file readers, the fit of courses to the map and the placement of control numbers
  now come from freemapper-core too (`freemapper-omap`, `freemapper-course`, all crates at v0.3.0; ADR 0043).
  This is an internal change. Users see no difference, and the example PDFs are byte for byte identical.
- When the project file is a symbolic link, `numbers accept` replaces it with a regular file as it writes. It used
  to write through the link into the target file. The file the link pointed to keeps its content, and the project
  file keeps its permissions (ADR 0041).
- `export` and also `init` refuse an `out` folder, or an `--out-dir` inside the project, that is a link leading
  out of the project folder. Nothing is written there, and the message says: "...: a link leads out of the
  project folder, so nothing is written there; replace the link with a real folder, or give the folder it leads
  to with --out-dir". An `--out-dir` to a folder outside the project, also on another drive, still works.
- The partial file while a PDF is written is now named `<name>.pdf.<process id>.<counter>.part` instead of
  `<name>.pdf.part`. Two runs into one folder no longer share a partial file. `export` removes partial files older
  than an hour from the project's `out` folder.
- A missing `--out-dir` is still reported as before (the folder must exist).
- The maps in the tests and in all four examples now come from freemapper 0.8.0 (commit `a2b41b4`). They lie on the
  base area of the sprint map, and parks are yellow. The examples' PDFs and previews are rebuilt and show both.
  freemapper no longer draws paths of compacted gravel as paths of the map, so six controls moved: control 36 of
  the Lübeck course A to a building corner (the course is now 2.5 km instead of 2.6 km), and five controls of the
  Viktoriapark training to building corners and a corner of the open land. freemapper's candidates, among them
  control sites and unreachable passages, lie in a template of their own and never reach the sheet. A new test
  checks this.

### Added

- The base area of newer freemapper sprint maps: one area in the colour "walkable area" in the map part `base`,
  under the whole map. freemapper-print always prints it, cut at the map frame. It does not count for the centre
  of the map frame, the overflow, the added north lines or the placement of control numbers, because it reaches
  beyond the map. The program refuses `hide_parts = ["base"]` with a message in German or English (ADR 0044).
  Print such maps in colour: in greyscale the light brown is hard to tell from paper white and paved areas.

## [0.3.0] - 2026-11-09

### Added

- Print rules as a rule profile in freemapper-courseplan's format (ADR 0031). The embedded profile `iof-print`
  holds the symbol size table per scale, the north-line spacing and the proposed contour interval. For the course
  overprint it adds the course symbol sizes from ISSprOM 2019-2 and ISOM 2017-2, the purple 35/85/0/0 and the cell
  size of control descriptions. Every value names its source. The project file can name another profile
  (`rule_profile`) and overlays (`rule_overlays`) under `[print]`; an unknown name is an error with line and
  column. Printed sheets do not change.
- Courses from Purple Pen and IOF XML 3.0 (ADR 0033). The program reads `.ppen` files (controls, courses, bends and
  gaps of legs, circle gaps per scale, descriptions, out-of-bounds areas, forbidden routes, marked routes, number
  positions, print scales) and IOF XML 3.0 `CourseData` (controls, courses, positions, number positions, length and
  climb). IOF XML has no descriptions, special objects, bends or print scales, so its sheets show controls, legs
  and numbers only. The reader is chosen by the file extension. What the program cannot print yet is left out and
  reported: courses with variations (forks and loops) or alternative controls, and unknown elements. Purple Pen's
  white-out is read and reported but not printed; it waits for the masks (M4).
- A course must fit the map (ADR 0032). A Purple Pen file is read with its y axis up, as Purple Pen writes it; one
  that does not fit that way is an error and never prints mirrored. For IOF XML the program tries both readings of
  the y axis and takes the one that puts all controls on the map. With latitude and longitude in the file and a
  georeferenced UTM map, those decide. If both fit and nothing decides, it assumes "up" and warns until
  `course_y_axis` confirms it. A `course_y_axis = "down"` on a Purple Pen file gets a warning. A map scale in the
  course file must equal the map's. A control more than 20 m from where its latitude and longitude put it stops the
  fit. Each failure is an error that says what to check; nothing is printed from a course that does not fit.
- The course overprint (ADR 0034). The program draws start, controls, legs, finish, out-of-bounds areas, forbidden
  routes, marked routes, crossing points, map exchanges, texts and numbers in the course purple, in two layers. The
  lower purple lies below black, brown and blue 100 %, the upper over the whole map. Both are painted in `Multiply`
  blend mode. Sizes come from the rule profile and take the standard's size at the print scale, the course factor:
  a forest map printed at 1:10000 gets 7.5 mm circles, at 1:15000 5.0 mm, whatever scale the map file is drawn at.
  A forbidden route is a row of crosses, as ISOM 2017-2 draws symbol 711.
- The project file can link courses. `[sources] courses` names the course file (`.ppen` or IOF XML, relative to the
  project file); it is read again at every check and export. `course_y_axis` ("up" or "down") sets the file's y
  axis (a Purple Pen project needs none), and `course_georef_check = false` switches off the check against latitude
  and longitude. `[[assignments]]` gives a course a layout; a course without one takes the first layout.
  `[[numbers]]` corrects the position of a control number per layout or per course. If the course file no longer
  has a course or control that the project file names, the entry stays and `check` reports it; the other courses
  still load.
- One sheet per course. When the project has a course file, `export` writes one PDF per course, on the layout its
  assignment names, with the course overprint in purple. The file is named after the course; characters a file name
  cannot hold become `-`, and names that differ only in case get ` (2)`. Without `centre_map_mm` the map frame
  centres on the course. `--course <NAME>` (repeatable) exports only those courses. `--single-file` writes all
  courses into one PDF, "<event> - all courses.pdf" on English sheets, one page per course on its own paper. A map
  larger than the frame is expected on a course sheet and only noted as Info. `--layout` still exports a layout
  without courses. Texts can use `{course}`, `{length_km}`, `{climb_m}` and `{controls}`. `check` checks every
  course and reports controls outside the map frame, then checks the layout sheets that `export --layout` writes.
  Projects without a course file export as before (ADR 0035).
- The control description box on course sheets. A layout element of kind `control_descriptions` draws the IOF
  description table of the course from a `.ppen` file: the event title, the course with length and climb, the
  start, one row per control with its number, code and symbols, rows for marked routes and map exchanges with their
  length, and the finish. A course's secondary title from Purple Pen gets its own row, a map flip its 15.6 row, and
  score courses list their controls by code as Purple Pen does. Symbols and line widths follow Purple Pen. A cell
  is 6 mm by default; `cell_mm` sets 4 to 10 mm, and the box keeps that size at every print scale. It hangs on its
  anchor like any element and sits on a white background. Courses from IOF XML have no descriptions, so their
  sheets show no box and `check` says so as Info. `check` warns when the box would reach past the page edge (the
  sheet then leaves it out), when no control of the course has descriptions, and when the course file uses a symbol
  the description standard does not have (its cell stays empty). On every course sheet `check` also warns when a
  sheet element covers a control, the start or the finish (ADR 0037).
- Control numbers on course sheets. A number sits where the course file puts it: for Purple Pen at the position per
  course, converted with the course's print scale and item scaling, for IOF XML at `MapTextPosition`. A correction
  in `[[numbers]]` for the layout or the course comes first; its `gap_mm` is above 0 and at most 10 mm. Where the
  file has no position, freemapper-print places the number itself: behind the control, in line with the incoming
  leg, and off circles, legs, other numbers, sheet elements and the map's point and line symbols. `check` checks
  every number. When one lies on the course overprint, on a sheet element, over the edge of the map frame, or on a
  point or line symbol of the map, the warning names what it covers, map symbols by their code, and proposes a
  direction and gap. Without a free place it says so and proposes the least covered one. The number still prints in
  its place; nothing moves on its own. The rule profile's `number_gap` rule sets a gap of 0.5 to 5 mm, rounded to
  0.01 mm as in freemapper-courseplan, and `check` warns about gaps outside it. The search for places has a budget
  per sheet; a sheet that reaches it says so, and its remaining numbers stay unsearched. When the course file has
  changed a position that a correction with `base_seen` overrides, `check` reports it. Scoring and search live in a
  module of their own, which freemapper-courseplan will take over (ADR 0038).
- `init --courses <FILE>` builds a project from a course file. It reads and fits the file first, so a file that
  does not fit the map stops `init` before it writes anything. A `.ppen` gets one layout per print scale in the
  file, an assignment for every course, a control description box in the top-right corner of the map frame and
  `map_frame.crop = true`; a course without a print scale takes the map scale. IOF XML gets one layout at the map
  scale and no description box. Every layout id names its print scale, such as `a4-4000`. The title block starts
  with `{event} · {course}`, so every course sheet names its course, including one from IOF XML without a
  description box. `init` says where each value came from.
- `numbers accept <PROJECT> --course <NAME> --control <CODE> (--layout-wide | --sheet)` writes a number correction
  into the project file. Without `--direction` and `--gap` it takes the proposal that `check` shows. It appends a
  `[[numbers]]` table and leaves everything before it unchanged, comments included, then loads the file again; if
  that fails, it restores the old content. A link to the project file stays a link, the file keeps its permissions
  and line endings. A correction for the same control and scope is refused. `--layout-wide` takes the proposal only
  when it is free on every course of that layout that prints the number (ADR 0025, ADR 0038).
- Example `examples/luebeck-competition-courses`: the Lübeck sprint with three courses from a hand-written Purple
  Pen file, A and B on A4 at 1:4000 and C on A3 at 1:3000, with control descriptions, an out-of-bounds area, a
  forbidden crossing, a marked route to the finish and one number moved with `numbers accept`. The folder `iof/`
  prints the same courses from IOF XML 3.0, without descriptions. The start stands on the street west of the old
  town.
- Example `examples/berlin-viktoriapark-training`: a club training of 1.7 km on freemapper's Viktoriapark map
  (version 0.6.0), one course from Purple Pen on A4 at 1:4000 with control descriptions.
- Manual chapter 8 "Courses" and the course notes and errors in chapter 10, in German and English. The READMEs list
  what M3 adds.

### Fixed

- Generated north lines without a north-line symbol in the map (the plain 0.14 mm black lines) took the symbol
  factor, so on a map drawn at an enlarged scale they printed too thin. They now take the standard's size at the
  print scale, as the course symbols do (ADR 0018).

## [0.2.0] - 2026-11-09

### Added

- One project file per event, `freemapper-print.toml`, with three commands. `init` creates it for a map: one
  layout at the map's scale on A4 or A3 (the first on which the map fits without notes), a title block, a scale
  check bar and a proposed contour interval to confirm (2 m for sprint, 5 m for forest maps); it says where the
  map kind came from. `check` draws every layout without writing anything,
  lists the notes and exits with code 1 if there are any. Lines that only inform (added north lines, an intended
  crop) start with "Info:" and do not count. `export` writes one PDF per layout, named after the
  layout id, into the folder `out` or into `--out-dir`; `--layout` picks single layouts. A typo in the project
  file is an error with line and column and is never ignored silently, and so is a value out of range (for
  example a text over 200 pt or a passe-partout of half the paper).
- Layouts: any number per event, each with paper (A4, A3), orientation, print scale, passe-partout, frame line
  and, if wanted, a map point in the centre of the map frame, given as OOM's status bar shows it. With
  `map_frame.crop = true` a layout cuts the map on purpose: the overflow is then a note only and `check` passes.
  A layout can hide map parts and shared sheet elements and have elements of its own.
- Sheet elements, each anchored to one of nine positions of the page or the map frame: title block and texts
  with placeholders (`{event}`, `{date}`, `{organiser}`, `{print_scale}`, `{map_scale}`, `{contour_interval}`,
  `{layout}`), logos and a scale check bar. A sheet that lacks either the scale or the contour interval gets a
  note, because the IOF requires both, and so does a layout without a scale check bar.
- A footer on every sheet: the copyright lines of the map (or from `print.copyright`), one per line, and below
  them the credit line "Created with freemapper-print" with the project address. The credit line cannot be
  switched off: a `credit_line` element moves it only when it is at least 5 pt and lies wholly on the page, and
  the line is drawn over everything else, on a white box. The whole footer lies on a white box too, so a dark
  element under it cannot hide it. The footer goes below the map frame when all of it fits there, otherwise
  inside the map, and `check` reports that and any element it covers, naming what the footer holds. At most six
  copyright lines appear, and a line that is too long is cut and named in a note.
- Logos as PNG, JPEG or SVG, `width_mm` wide. PNG and JPEG keep their transparency. An SVG prints in CMYK and
  stays sharp at any size; gradients print in their first colour, transparency prints opaque, and the program
  reports each simplification. To guard against files that compute for minutes or demand gigabytes of memory,
  the program takes only plain SVGs: shapes, gradients, `use` and simple clip paths. A logo with text, masks,
  filters, patterns, embedded images or style sheets, with ambiguous attributes or an elaborate DTD is left out,
  and the note suggests exporting it as a plain SVG. So is a missing, broken or oversized file (over 10 MB,
  25 megapixels or 20 000 path segments). The rest of the sheet still prints. Each logo file is decoded once per
  `check` or `export` and embedded once per PDF; a sheet holds at most 50 megapixels of logos and 1 000 000
  units of SVG work.
- Scale check bar: a bar of round length (5 m to 1000 m, at most 50 mm when printed), labelled like
  "200 m = 50 mm". A ruler on the printout shows whether the printer scaled the page.
- North lines for maps without any: if the map has no symbol 601 objects and the layout has
  `north_lines = "auto"`, the program adds vertical lines at the ground spacing of the map kind (sprint 120 m,
  forest 300 m, schoolyard 37.5 m, still unchecked), drawn with the map's own 601 symbol so they lie under walls
  and fences like drawn ones. Gaps at small features remain the mapper's job in OOM. A map without a north-line
  symbol gets plain black 0.14 mm lines and a note.
- Messages and help in German and English. The language comes from `--lang de|en`, else from `FREEMAPPER_LANG`
  and the system's language settings. Notes about logos come in the program language too. Errors about the
  project file, details from the system or an image decoder inside a note (such as the name of an SVG element)
  and clap's help headings stay English for now. `event.lang` sets the language on the sheet (date, decimal
  separator, credit line).
- Safe writing: before each PDF the program checks that the size of the PDF plus a 50 MB reserve is free. The
  PDF is written as a `.part` file and gets its name only once it is complete. A full disk leaves no
  half-written PDF, and the message names the space needed and the space free. Any other error, and a crash
  while writing, leaves no `.part` file behind either.
- Example `examples/luebeck-competition-layouts`: a city sprint with an A4 sheet at 1:4000 for the older
  classes and an A3 sheet at 1:3000 for the youngest, with title block, two made-up logos, scale check bar and
  footer, built with `init`, `check` and `export` alone.

### Changed

- `render` puts the footer on its PDF as well: the copyright lines from the map notes and the credit line
  "Created with freemapper-print", in the program language, on a white box in the bottom-left corner. An
  OSM-based map thus carries the attribution its licence asks for. The map itself does not move; the PDFs of
  `luebeck-scales` are regenerated.
- The Lübeck map in the tests and in the example `luebeck-scales` now comes from freemapper 0.5.0. It has the
  IOF colours of Rev. 4 (for example brown 25/75/100/0 instead of 0/56/100/18) and buildings in black 50 %
  instead of 60 %. Its north lines now lie in the map part "default part"; "peripheral information" holds only
  the information block. The PDFs of `luebeck-scales` are regenerated; sizes and overflow (4.0 mm on A4) are
  unchanged.

### Fixed

- An error no longer repeats the system's message, as in "No such file or directory (os error 2): No such file
  or directory (os error 2)".
- The PDF writer refuses a page with a number that is infinite or not a number instead of writing an invalid
  PDF.

## [0.1.0] - 2026-11-08

### Added

- Project skeleton modelled on freemapper: Rust workspace with a library and the `freemapper-print` program
  (only `--version` and `--help` so far), CI for Linux, macOS and Windows, release workflow.
- Design, glossary and architecture decisions.
- `freemapper-print render <map> --out <pdf>` prints an OOM map as an exact-scale PDF. You choose the paper
  (A4, A3), the orientation and the print scale, `--kind` sets the map kind, and `--show-sheet-objects` also
  prints freemapper's information block. North lines belong to the map and are always in the PDF. The program
  says how many millimetres of the map do not fit on the page. It also reports objects it did not draw,
  simplified or cut short, substituted fonts and missing glyphs, and it reminds you to print at actual size.
  Text from the map reaches the terminal with control and format characters escaped, and so do error
  messages.
- The OOM map (`.omap`) is read, with all its parts. Background images (templates) are ignored.
- Area patterns, pointed line ends, dash symbols, text framing and rotated text are drawn as in OOM. Map text
  uses the embedded Arimo font, including umlauts and other Unicode characters.
- Symbol sizes follow the IOF standards. A larger print scale enlarges everything by the same ratio: a sprint
  map at 1:3000 to 133 %, a forest map to 150 % at 1:10000, 200 % at 1:7500 and 300 % at 1:5000. A scale
  smaller than the base scale (sprint 1:5000, forest 1:20000) keeps the symbols at their standard size, and the
  program warns that the print is not standard and meant for training only.
- Example `examples/luebeck-scales`: the same sprint map at 1:4000 on A4 and at 1:3000 on A3, with
  instructions for measuring.
- A test compares the output with the PDF export of OOM.
- The release archives include the licence of the Arimo font as `FONT-LICENSE.txt`.
- Text in a text box wraps at the box width and aligns to the box edges, as in OOM. The paragraph spacing of
  the text symbol applies after each paragraph.
- The overflow measures what would actually print, with line widths, point symbols and texts. The page is
  centred on it too.
- Broken or overloaded map files no longer stall the program: XML nested too deep is an error, and a page has
  a drawing limit. The program reports objects it leaves out or draws only in part because of that, objects of
  unknown type, dropped area patterns and a broken `freemapper.toml`. The limit counts every point a page
  keeps and every outline the PDF writes. The worst crafted file measured, 500 000 short strokes in 134 KB,
  needed about 200 MB of memory.
- A box size or rotation that is not a finite number, and a negative box size, are read errors. Old box texts
  whose coordinates are stored as `<coord>` elements keep their box.
