# OCAD import: reading `.ocd` maps (OCAD 12 and later), design

Date: 2026-12-05
Status: Draft for approval
Issue: #25

## Intent

A course setter has a map in OCAD and wants to print it with freemapper-print. Today the map must be opened in
OpenOrienteering Mapper and saved as `.omap` first. freemapper-print reads `.ocd` files itself, so `render`,
`init`, `check`, `export`, the editor and the MCP tools take an `.ocd` where they take an `.omap` now.

## Goals

1. Read OCAD files from the file format of OCAD 2018 ("version 12") on: colours, symbols, objects (points,
   lines, areas with holes, texts), scale and georeferencing, and the paper frame objects print needs. Older
   files (OCAD 6 to 11) are refused with one sentence that names the version and says to save the map in
   OCAD 12 or as `.omap`.
2. The reader produces the existing `MapDocument` of `freemapper-omap`. Everything downstream (kind, scale
   checks, rendering, courses, layouts) stays as it is.
3. Stage 1: symbols are mapped by number to the embedded symbol sets (ISSprOM 2019, school map 2019). A symbol
   without a counterpart is left out; `check` and the import say how many objects and which symbol numbers.
4. Stage 2 (own plan, later): symbols the sets do not know are translated from their OCAD definition, simple
   ones first (point, single-colour line, filled area), then patterns and decorations. Forest maps (ISOM) need
   this stage, because core embeds no ISOM set.
5. Texts are German and English like the rest; the import notes are `check` notes with a stable code.

## Non-goals

- Writing `.ocd` (freemapper does that), editing the map, OCAD versions before 12.
- Raster background maps and templates of the OCAD file beyond a note that they are not printed, until the
  `.omap` path prints templates (see the open question for the builder).
- Converting to a `.omap` on disk as a user-visible feature. A `freemapper-print convert` command is not added now.

## Anti-goals

- A map that prints with the wrong symbols and no word about it. A symbol that cannot be mapped is named, never
  guessed.
- A reader that panics or allocates without bound on a hostile or damaged file (limits on counts, offsets and
  string lengths; every offset checked against the file size).
- Code copied from OpenOrienteering Mapper without its licence line and origin. Mapper is GPL 3 or later and
  freemapper-print is AGPL 3 or later; the format description in `freemapper/docs/ocad/ocd12-reference.md` and
  the code in `freemapper/crates/freemapper/src/ocd/` (its own work) are the primary sources.
- The Strausberg map, or any map we may not publish, in the repository, in a test, in an example or in a
  commit message.

## Decisions

- **Where:** the reader is a module `ocd` in `freemapper-omap` of freemapper-core (the crate that owns the map
  model), behind `MapDocument::from_ocd(bytes)`; print calls it where it calls `read_omap`. The change to
  core goes through its owner (freemapper-print is the owner of omap, see CLAUDE.md), released as a core tag,
  then taken here.
- **Detection:** by the first bytes (`0x0CAD`), not by the extension; `.ocd` and `.omap` both work whatever the
  name says. A file that is neither gets the existing message.
- **Symbol mapping stage 1:** OCAD symbol numbers (`number.subnumber`, for example `301.0`) are looked up in the
  symbol set by code. A table in the crate (data, not code) lists renamed or merged numbers between the OCAD
  ISSprOM and the Mapper set. Which set applies is decided by the numbers in the file, with the map kind given
  by the person winning over the guess, as for `.omap`.
- **Geometry and units:** 0.01 mm paper units to the model's 0.001 mm, y flipped, angles in 0.1°, flags for
  curves, holes and corners as in the reference. The conversions are the inverse of the writer in freemapper and
  its tests (round trip: a map written by freemapper reads back to the same objects).
- **Georeferencing:** scale, grivation, declination, the reference point and the CRS (EPSG code from the
  georeferencing string); a file without them gives a `MapGeoref` with only the scale, and the existing notes
  apply.
- **Notes:** `ocd_symbol_unmapped` (warning, with the symbol numbers and the object count), `ocd_template_ignored`
  (info), `ocd_object_unsupported` (warning, objects of a kind the reader does not read, such as graphic
  objects or images).
- **Tests and fixtures:** (a) the maps of freemapper's own `.ocd` writer, committed as fixtures with source and
  licence (they are our own), including the round trip; (b) hand-made damaged files (truncated, offsets beyond
  the end, cyclic index chains, huge counts) that must come back as an error; (c) a local-only test on a real
  OCAD file named by `FREEMAPPER_PRINT_OCAD_LOCAL` that says so and passes when unset, as the Mapper test of
  freemapper does. The Strausberg map is used only there.
- **Cross-check:** `mapper-inspect` of freemapper (the Mapper importer) stays an optional independent check:
  the same file through Mapper and through the new reader gives the same colours, object counts per symbol
  and scale.

## Approaches considered

1. **Map by number to the embedded sets (stage 1) and translate other symbols later (stage 2) — chosen.** Fast
   to a usable result for maps drawn to the standard, and the look stays that of freemapper-print.
   Costs: custom symbols are left out until stage 2.
2. **Translate every symbol from its OCAD definition at once.** The map looks as in OCAD. Costs a large first
   step (line decorations, hatching, glyphs) and every mistake shows on paper.
3. **Call Mapper to convert.** No: C++ and Qt, no new runtime dependency allowed, and no use without Mapper
   installed.

## Behaviour to test

- A freemapper-written `.ocd` reads back with the same colours, objects (kind, coordinates, holes) and scale as
  the `.omap` it came from; the printed PDF of both is equal.
- Version check: an OCAD 11 header is refused with the version in the message; a file that is no OCAD file gets
  the existing message.
- A symbol number not in the set leaves the object out and gives `ocd_symbol_unmapped` with the number and the
  count; the other objects stay.
- Damaged files never panic and never read outside the buffer; limits are tested.
- `check`, `render`, `init --map x.ocd` and `export` work on the fixtures; `init` stores the `.ocd` path as the
  map; the project file does not change shape.
- The local test runs the real file when `FREEMAPPER_PRINT_OCAD_LOCAL` is set and reports counts, never content.

## What is left to the builder

The module layout of the reader, the exact lookup table format, the limits, the wording of the notes, and how
the CLI and MCP texts name "map file" now that it may be an `.ocd`.

## Risks

- The OCAD symbol numbers of a map drawn with an older ISOM or a club's own set do not match ISSprOM; the result
  then has many notes and few objects. Stage 2 and the note counts make that visible; it is not hidden.
- Only one real OCAD 2018 file is at hand and it may not be published. Differences between OCAD 2018 and later
  versions of the same file format (the header says 2018 for that file) are unverified until another file shows
  up. The reader checks the version and refuses what it does not know.
- Changes in core need the owner and a core release before this repository can use the reader.

## Open for the builder check

Whether print prints templates of an `.omap` today (the model has `templates`), which decides whether OCAD
background maps get a note only or are read.

## Calls made after the builder check

- **Colours (stage 1):** the colour table of the map is the one of the embedded symbol set that the numbers
  select, so the symbols print in the set's colours. The colours of the file are read for the cross-check with
  Mapper and for stage 2, where a translated symbol brings its own colour.
- **Symbol numbers:** an OCAD number is the set's code times 1000, with the exceptions that freemapper's writer
  already lists and checked against OCAD's official ISSprOM 2019-2 set
  (`freemapper/crates/freemapper/src/ocd/symbols.rs`, `NUMBERS`, and `docs/ocad/ocd12-reference.md` §3.2 and
  §9). The reader uses the inverse of that table, so the round trip is exact by construction and the table has
  a verified source. A club's own numbering will not map; that is the case the notes and stage 2 are for.
- **Mostly unmapped:** the import proceeds with the notes. It adds the warning `ocd_mostly_unmapped` when fewer
  than half of the objects were mapped. It refuses only when no object at all was mapped (nothing to print),
  with a sentence that names the symbol numbers it saw and says that stage 2 or `.omap` is the way.
- **Paper frames:** an `.ocd` has no parts and no tags, so the reader does not recognise sheet objects or paper
  frame objects of freemapper. `frames` and `init` then treat the map as one without frames (layouts from the
  print scale and paper as for any map without a frame). The manual says so.
- **Round trip:** the test compares objects (kind, coordinates, holes), colour set and scale, and the PDFs of the
  `.omap` and the `.ocd` of one map; both read the same symbol set, so equal PDFs are expected. Objects the
  writer dropped (degenerate parts) are counted and excluded.
- **Core change in two steps:** the plan has a core phase (reader in `freemapper-omap`, tests, CI, core tag) and
  a print phase (tag bump, calls, notes, texts, manual, ADR). A local `[patch]` to `../freemapper-core` may be
  used during development and never reaches `main`.
- **Course-setting objects of OCAD:** objects of OCAD's own course setting are not read (note
  `ocd_object_unsupported`); courses come from `.ppen` or IOF XML as before. Texts with framing, rotation
  effects or special styles are read as plain text with their anchor and rotation, with the same note.
