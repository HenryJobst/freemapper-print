# 0087. OCAD import

Date: 2026-12-06
Status: Accepted

## Context
Course setters draw many maps in OCAD. Until now such a map had to be opened in OpenOrienteering Mapper and saved as
`.omap` before freemapper-print could print it (issue #25). The design is
`docs/superpowers/specs/2026-12-05-ocad-import-design.md`.

## Decision

### Core
- The reader is the module `ocd` in `freemapper-omap` of freemapper-core, from tag v0.38.0 on. It reads OCAD files of
  file format 12 and later into the existing `MapDocument`, so every caller of `read_map_file` takes an `.ocd` where
  it took an `.omap`. Core
  [ADR 0051](https://github.com/HenryJobst/freemapper-core/blob/main/docs/adr/0051-the-ocad-reader.md) records
  the reader: detection by the first bytes, symbol numbers, the choice between ISSprOM 2019 and the school map 2019,
  georeferencing and units, the limits against hostile files, and every ruling made while building it. This ADR does
  not repeat them; the rulings of the core phase live there.
- print bumps all ten core dependencies to v0.38.0. `lib.rs` still re-exports the reader as `omap`; print calls it
  where it called `read_omap`.

### What print does with it
- Stage 1: an object maps to a symbol of the embedded sets by its OCAD number. Colours, symbols and the scale come
  from the set, never from the file. A symbol the sets do not know is left out and named.
- Detection is by content, not by extension. `render`, `init`, `check`, `export`, `frames`, the editor, the start page
  and the MCP tools take an `.ocd` where they take an `.omap`. The browse list of the start page and the editor shows
  both extensions.
- An `.ocd` has no parts and no tags, so it has no paper frames. `read_paper_frames` returns none for a file with the
  OCAD magic, also when `templates/paper-frame.omap` lies next to it, and `frames` says so without an error.
- Core's `import_notes` become notes of the map file. They are not per sheet. `check` and `export` carry them in a new
  top-level list `map_file` (in `export --json`, first in `notes`); `render` prints them. `init` does not print them.
- The seven codes, with core's severities:

| Kind | Severity | When |
|---|---|---|
| `ocd_symbol_unmapped` | warning | objects whose symbol number the sets do not know, or know as another kind of symbol |
| `ocd_mostly_unmapped` | warning | fewer than half of the printable objects got a symbol |
| `ocd_object_unsupported` | warning | graphics, images, line texts, rectangles, course-setting objects, objects without coordinates; framed and formatted texts print as plain text and are counted too |
| `ocd_objects_cut` | warning | the object index ends in a dead link, the file is cut off |
| `ocd_template_ignored` | info | background maps are not printed |
| `ocd_hidden_ignored` | info | hidden objects and objects of hidden symbols |
| `ocd_sheet_objects_ignored` | info | freemapper's own sheet symbols 991 to 994 (title, texts, scale bar) |

- A warning-level import note sets `needs_attention`, so `check` exits 1 for an `.ocd` map that has one, even when every
  sheet is clean. Info notes do not count. `export` exits 0 as before. `map_file` appears in the JSON only when it has
  entries, so the documents of `.omap` projects are unchanged, and `version` stays 1.
- The German and English wording of the seven codes, and of the refusals of the reader (old version, nothing maps,
  only unsupported objects, empty, no scale, damaged), lives in `import_text.rs` and the ftl catalogs. An unknown code
  gets a generic line that names it.
- What stage 1 does not cover, and the docs say so: forest maps (ISOM) need stage 2 because core embeds no ISOM set.
  Core matches their numbers against ISSprOM 2019 and the school map 2019 without a note, so a forest `.ocd` prints
  with sprint symbols and the forest-only symbols are missing. Print therefore warns (`ocd_forest_symbols`, below);
  freemapper's own title, texts and scale bar are left out; rotated area patterns, double-line gaps
  and virtual borders are not read (core ADR 0051). Stage 2 translates symbols from their OCAD definition and has its
  own spec and plan.

## Rulings made while building
The core rulings are in core ADR 0051. The following were made in print.

- Ruling (2026-12-26, issue 46): a sprint `.ocd` that freemapper wrote prints the same areas and lines as its `.omap`,
  the base area included, and a symbol whose number the writer had to move is found by name — the fix is in core
  (ADR 0051 there), print only drops the walkable area from the text of `ocd_sheet_objects_ignored` — this replaces
  "no walkable-area fill" in the first ruling below, and the structure test now compares the part `base` too.
- Ruling: the render of an `.ocd` and of its `.omap` is compared with a tolerance, not byte for byte: same `/MediaBox`
  list, same scale and symbol-set name, equal per-symbol object counts without the parts "base" and "peripheral
  information", and the path operators `m l c h f* S` of the content streams within 2 operators (`shapes`) or 30 %
  (`sprint`, `school`) — core ADR 0051 rules out byte equality (origin rounding, colour tables, no walkable-area
  fill) — geometry drift under 0.08 mm goes unseen here, core's tolerance tests cover it.
- Ruling: operator digest instead of a raster comparison — no new heavy dependency, and it fails when the renderer
  drops objects (`miniz_oxide` is a dev-dependency of the CLI crate, already in the tree) — a renderer bug that keeps
  the operator counts (wrong colour, wrong position) goes unseen.
- Ruling: the `shapes` expectation removes the two texts 704001 and 704002 that the reader cannot map back (core ADR
  0051) — known, documented loss — if core maps them back later the test fails and must be updated.
- Ruling: import notes live in a top-level `map_file` list (and first in `notes` of `export`), not in every sheet — one
  note per file instead of one per sheet — a consumer that reads only sheet notes misses them.
- Ruling: `map_file` is left out of the JSON when empty, so `.omap` documents stay byte-identical; `version` stays 1
  — additive field — a consumer cannot tell "no import" from "field unsupported".
- Ruling: `ocd_mostly_unmapped` percent is (count − count of `ocd_symbol_unmapped`) / count — core ADR 0051 defines
  `count` as mapped plus unmapped objects — wrong if core changes that meaning.
- Ruling: `ImportSeverity` and unknown codes: Info maps to info, everything else to warning, and an unknown code gets a
  generic line naming it, its count and its symbol numbers, headed "Info:" for an Info code and "Note:" otherwise —
  `ImportNote` is `#[non_exhaustive]` — a future code is never hidden, and its text agrees with its severity and its
  exit-code effect. [Replaces the first version, in which an unknown Info code said "Note:".]
- Ruling: symbol numbers print as OCAD shows them (`704.001`), -2 as "graphics", -3 as "images", other non-positive
  numbers raw; lists are cut at 20 with "and N more" — readable and bounded — a hostile file cannot flood a note.
- Ruling: the core refusal texts are matched by their fixed parts and translated in print; the detail of "damaged"
  stays English; a test runs the real core reader on six crafted files and requires a German and an English text for
  each — core has no error codes, only a free string — a reworded core text falls back to English and the pinning
  test fails.
- Ruling: `read_paper_frames` returns no frames for a file with the OCAD magic, also beside
  `templates/paper-frame.omap` — spec: an `.ocd` has no frames, no error — no cost if wrong.
- Ruling: `init` does not print the import notes, `check` does — brief and coordinator decision — a person who only
  runs `init` learns of dropped symbols at the first `check`.
- Ruling: the browse API kind stays `omap` and only its extension list grows; the page label says ".omap or .ocd" —
  the existing page test pins the kind name — no cost if wrong.
- Ruling: no `agent-` twins for the import notes and refusals — they name no flags or commands, so the CLI text serves
  agents too — if an agent needs a tool name in the text, add twins later.
- Ruling: `ExportProgress::MapFileNotes` is sent only when there are import notes, and a stop answered there ends the
  export before any sheet is drawn — keeps the cancel contract — no cost if wrong.
- Ruling: `local_real_file_check` prints counts only and accepts a render that fails only for overflow — a real map
  may not fit the default paper — an unrelated render failure on a real map is masked only if its text contains
  "overflow" or "past the frame".
- Ruling: the course branch of the "no notes besides the info about the map file" line of `check` has no test, because
  no course file fixture fits the synthetic `.ocd` maps — the layout branch is tested in English and German — a
  regression in the course branch would show only by hand.
- Ruling: `ocd_object_unsupported` stays a warning — core ADR 0051 defines it as a warning and its count mixes dropped
  objects with framed and formatted texts that print as plain text, so print cannot tell the two apart — a map whose
  only note is framed texts exits `check` with 1 although everything printed. The text says "not printed or print in
  a simpler form".
- Ruling: a core pin of v0.38.0 with `[patch]` never reaching `main` — CLAUDE.md — no cost if wrong.
- Ruling: the e2e start tests select the map button by its label "Map (.omap or .ocd)" — the label changed in Task 6
  and the two start tests timed out on the old text — a later label change needs the tests changed again.
- Ruling: the spec status is "Implemented", as for the variations spec — convention in `docs/superpowers/specs` — no cost if wrong.
- Ruling: the manual quotes the notes and refusals from the catalogs, cut with "…" where a text goes on; no test
  checks the quotes, they are kept by hand against the catalog — the catalog is the source — a reworded catalog line
  makes the quote loose until the manual is edited. [Replaces the first version, which quoted rewordings.]
- Ruling: a forest map read from an `.ocd` gets the warning `ocd_forest_symbols` (print's own code, not core's), shown
  in `check`, `export`, `render` and the editor, and it is a warning for the exit code of `check`. The trigger is the
  map kind `forest` together with the OCAD magic of the map file — print knows both, core's document does not carry
  the origin of the data, and the kind is the one fact that says a forest map (the scale cannot: 1:5000 is both) —
  an ISOM map used with `--kind sprint` prints with sprint symbols and no warning, but then the person has said it is a
  sprint map and `check` reports the scale against the sprint standard. The same holds for an ISOM map at 1:5000
  without a `freemapper.toml`: core names every `.ocd` set ISSprOM, so `infer_kind` reads 3000 to 5000 as sprint and
  says nothing. From 1:7500 on the kind cannot be told, the person passes `--kind forest`, and the warning shows.
- Ruling: `render` prints the import notes before it looks for the map kind, so a kind error does not hide them,
  and the forest note after it, because only then is the kind known — `render` of an `.ocd` of 1:7500 shows the
  other notes and then the kind error — the forest note itself is missing from a run that fails on the kind.
- Ruling: the editor shows the import notes in "Check all" (list "Map file", before the course file) and puts them
  first in the notes of every preview — the person who starts from the start page never runs `check` — the preview
  lists them for every sheet, which repeats them.
- Ruling: "ISOM symbol translation" is worded as planned for a later version in the notes, the manual and the
  changelog, not as "not built yet" — the spec keeps stage 2 open and makes no date — a reader may take "planned" for
  a promise.
- Ruling: tests cover the editor API (`api/check`, `api/preview`), the page script and the MCP tools (`check_project`,
  `export_project`) with an `.ocd` project — the first review found no test outside the CLI — the browser itself
  is not driven over an `.ocd`.
- Ruling: the fixtures `sprint` and `school` stay although the test project is named after a real school and its
  georeferencing points to a real place: the objects are synthetic, they are public already in freemapper and
  freemapper-core under the same licence, and they hold no private map and no downloaded map data; their README says
  that the OSM and GeoBasis credit lines inside the `.ocd` are the writer's default text over synthetic data — moving
  them to a neutral place needs a core release and a new generator run; if the user wants that, the cost is one core
  tag and a bump here.
- Ruling: `check --help` and `export --help` name the map file in their exit-code lines (`check-after-exit-codes`), in
  German and English — a warning-only `.ocd` exits 1 — no cost if wrong.
- Ruling: plural-aware selectors cover the verb and the pronoun in every note ("1 object ... is left out", "N objects
  ... are left out, as OCAD leaves them out"), and the generic line counts "1 object" — one unit test per language
  fails on "1 objects" — no cost if wrong.
- Ruling: German terms follow the repo: "ausgeblendet" (not "versteckt" or "verborgen"), "Maßstabsleiste" (not
  "Maßstabsbalken"), "freemapper-print" (not "Print") — the catalog and glossary already use them — no cost if wrong.
- Ruling: older notes and help texts say "the mapping program" ("Kartenprogramm") instead of "OOM" where the map may
  come from OCAD (north lines, masks, corridor points) — the map may be an OCAD file now — the points are still
  read off the program's status bar, which differs between the two programs.
- Ruling: the manual says that the numbers in the file choose the symbol set, not the map kind — core ADR 0051: the
  school map 2019 when 410.002 occurs or more objects map in it than in ISSprOM 2019 — a `--kind schoolyard` on an
  ISSprOM-numbered file keeps ISSprOM.
- Ruling: "later" is dropped from the statement about OCAD course-setting objects in the READMEs — courses come from
  Purple Pen or IOF XML, and the spec rules the objects out — no cost if wrong.
- Ruling: `AGENTS.md` names `.ocd` in its intro, in both workflows, in the rows of `check_project` and
  `export_project`, and has troubleshooting entries for the OCAD refusals — an agent that reads only one table
  misses nothing.

## Consequences
- A project made from an `.ocd` needs a `check` before the first `export`: `init` prints no import notes, and
  `check` is where unmapped symbols, ignored background maps and a cut-off file show up. Most real club maps have
  some unmapped symbol, so `check` will usually exit 1 for them; a script that stops on exit 1 reads the notes
  first and decides.
- A map that carries its own symbol numbers, such as a club set, prints few objects and many notes, or is refused with
  the numbers named. Stage 2 and `.omap` are the ways out; the manual says so.
- A forest map drawn to ISOM is not refused and not mostly unmapped: most of its numbers are ISSprOM numbers too
  (contours, water, vegetation, paths, buildings), so it prints with sprint symbols. That is the reason for the
  warning `ocd_forest_symbols`.
- Printing at actual size, the scale checks and everything downstream of the model are unchanged.
- The `.ocd` and the `.omap` of one map do not render byte-equal; tests that compare them use a tolerance.
- Only one real OCAD 2018 file was available while building and it is not in the repository. The fixtures are
  freemapper's own synthetic writer output (`tests/fixtures/ocd/README.md`); a real file is checked locally with
  `FREEMAPPER_PRINT_OCAD_LOCAL`, which prints counts and never content.
