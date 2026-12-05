# OCAD import (`.ocd`, OCAD 12 and later) implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `render`, `init`, `check`, `export`, the editor, the start page and the MCP tools take an OCAD file (`.ocd`, file format 12 or later) wherever they take an `.omap`, with the symbols mapped by number to the embedded symbol sets (stage 1).

**Architecture:** A reader module `ocd` in `freemapper-omap` (freemapper-core) turns the bytes into the existing `MapDocument`; `read_map_file` detects the magic `0x0CAD` and dispatches, so every caller in print gets it without a change. Import findings travel in a new `MapDocument` field and surface as `check` notes. Core phase first (reader, tests, tag), print phase second (tag bump, notes, texts, docs).

**Tech Stack:** Rust 2024, no new dependency. Byte reading by hand with checked offsets (no `unsafe`, no `mem::transmute`).

**Spec:** `docs/superpowers/specs/2026-12-05-ocad-import-design.md` (read it first; this plan argues from it). Format reference: `../freemapper/docs/ocad/ocd12-reference.md` (§1 layout, §2 strings, §3 symbols and numbers, §4 colours, §5 objects, §6 georeferencing, §9 numbers against the official sets). Writer to invert: `../freemapper/crates/freemapper/src/ocd/{file,convert,symbols}.rs`.

**Timing:** build starts after #20, #21 and #22 (user's order). Nothing here is built before.

## Global Constraints

- Versions below 12 are refused with one sentence naming the version and saying to save the map in OCAD 12 or as `.omap`. A file that is no OCAD file keeps the existing message.
- Detection is by the first bytes (`0x0CAD`, little endian), never by the extension.
- Units: OCD 0.01 mm paper, y up, angles 0.1°; the model's units are those of the existing writer's inverse. Colours of stage 1 come from the embedded symbol set the numbers select, not from the file.
- OCAD number to set code: the inverse of freemapper's `NUMBERS` table (11 exceptions: 501.1→501100, 501.5→501001, 501.10→501020, 505.1→505000, 505.2→505001, 513.1→513100, 513.2→513200, 521.1→521003, 410.1→411002 (school set 410002), 301.1→301001, 301.6→301002) else `code × 1000`. The table is data in the crate, with the origin named in a comment.
- Notes (stable codes): `ocd_symbol_unmapped` (warning; numbers and object count), `ocd_template_ignored` (info), `ocd_object_unsupported` (warning), `ocd_mostly_unmapped` (warning when fewer than half of the objects mapped). Refuse only when no object at all was mapped, with the symbol numbers seen.
- Hostile input: every offset and length checked against the buffer; caps on counts of symbols, objects, coordinates per object, index-chain length (cycle detection), string length; no panic, no allocation sized by an unchecked field.
- No code copied from OpenOrienteering Mapper (GPL 3). The Strausberg map never enters the repository, a test, an example or a commit message; it is used only through `FREEMAPPER_PRINT_OCAD_LOCAL`.
- No `[patch]` to `../freemapper-core` reaches `main`. Core crates pinned by one tag; the print phase bumps all of them.
- Gates per print task: `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test`; before a push `scripts/check.sh`, `scripts/check.sh doc`, `tests --fix`, README.md and README.en.md current. Core gates are those of the core repo.
- Texts de and en; user-facing text through `unslop` and `humanizer`. Source English. Commits: Conventional Commits with scope and the two trailer lines the session gives.

## Review Focus

- A truncated file, an index offset past the end, a cyclic or endless block chain, a count of 4 billion objects, a coordinate count that overruns the object: `Err`, no panic, no large allocation (one test per case).
- An OCAD 11 or older header: the refusal names the version; a non-OCAD file keeps the old message.
- A file with symbols the sets do not know: the objects drop with `ocd_symbol_unmapped` naming number and count; the rest prints.
- A file where nothing maps (club numbering): refused with the numbers seen; where under half maps: imported with `ocd_mostly_unmapped`.
- A map with holes in areas, curves and corner flags, and a text rotated by an odd angle: read back equal to the `.omap` it came from.
- A path whose extension lies (an `.omap` named `.ocd` and the reverse) still reads by magic.

---

## Core phase (repository `../freemapper-core`, own branch and worktree)

### Task 1: Container reader and limits

**Files:**
- Create: `crates/freemapper-omap/src/ocd/mod.rs`, `crates/freemapper-omap/src/ocd/container.rs`
- Modify: `crates/freemapper-omap/src/lib.rs` (add `pub mod ocd;`), `OmapError` stays; refusals use `OmapError::Unsupported(String)`
- Test: `crates/freemapper-omap/src/ocd/container.rs` (unit tests, hand-built byte buffers)

**Interfaces:**
- Produces: `pub(crate) struct Container<'a>` with `fn parse(bytes: &'a [u8]) -> Result<Container<'a>, OmapError>`, `fn version(&self) -> u16`, `fn symbol_records(&self) -> Result<Vec<&'a [u8]>, OmapError>`, `fn object_records(&self) -> Result<Vec<&'a [u8]>, OmapError>`, `fn strings(&self) -> Result<Vec<(i32, &'a [u8])>, OmapError>` (kind, bytes); `pub fn is_ocd(bytes: &[u8]) -> bool`.

- [ ] **Step 1: Failing tests** `is_ocd_checks_magic_not_name`, `version_below_12_is_refused_with_the_version`, `truncated_header_is_error`, `index_offset_past_end_is_error`, `cyclic_block_chain_is_error`, `huge_count_is_error_without_allocating` (assert the error and that the parse returns fast), `valid_empty_file_parses` (a buffer built with the layout of reference §1.1 to §1.3).
- [ ] **Step 2: Run them, expect FAIL** (`cargo test -p freemapper-omap ocd::container`).
- [ ] **Step 3: Implement** the header (60 bytes, §1.1), the three index chains (§1.2) with a visited-offset set and caps (`MAX_SYMBOLS`, `MAX_OBJECTS`, `MAX_STRINGS`, `MAX_BLOCKS` named constants), and `symbol_records`/`object_records`/`strings` as slices checked against the buffer. The refusal text for version < 12: "OCAD file format version N is not supported; save the map in OCAD 12 or later, or as .omap."
- [ ] **Step 4: Tests pass.** Step 5: commit `feat(omap): OCAD file container reader`.

### Task 2: Colours, georeferencing and scale

**Files:** Create `crates/freemapper-omap/src/ocd/strings.rs`; test in the same file.

**Interfaces:**
- Consumes: `Container::strings`.
- Produces: `pub(crate) fn read_georef(strings: &[(i32, &[u8])]) -> Result<(MapGeoref, f64 /*scale denominator*/), OmapError>`; `pub(crate) fn read_colour_count(...)` only for the cross-check note, colours of stage 1 are not used.

- [ ] **Step 1: Failing tests** with parameter strings built after reference §2.2 and §6: `scale_and_grivation_are_read`, `epsg_code_gives_crs_spec`, `missing_georef_gives_scale_only` (scale from the file's scale parameter, other fields default), `broken_string_is_skipped_not_fatal`.
- [ ] **Step 2: FAIL.** Step 3: implement the parameter-string parser (code letter plus value, per §2.2; cap string length) and the mapping into `MapGeoref` (read `model.rs` for the fields, inverse of the writer's `exportGeoreferencing`-equivalent in `freemapper/.../convert.rs`).
- [ ] **Step 4: PASS.** Step 5: commit `feat(omap): read OCAD georeferencing and scale`.

### Task 3: Symbol numbers to the embedded sets

**Files:** Create `crates/freemapper-omap/src/ocd/numbers.rs`, `crates/freemapper-omap/src/ocd/symbols.rs`.

**Interfaces:**
- Produces: `pub(crate) fn code_for_number(number: i32, school: bool) -> Option<String>` (inverse of the table above, returns the set code such as `"501.1"` or `"301"`); `pub(crate) struct SymbolTable { pub numbers: Vec<i32>, … }` with `fn read(records: &[&[u8]]) -> Result<SymbolTable, OmapError>` (number, type, from §3.1 and §3.2); `pub(crate) fn choose_set(numbers: &[i32]) -> SetChoice` (`SetChoice::{Issprom, School}`: the school set when 410002 occurs or more of its codes match than ISSprOM's).

- [ ] **Step 1: Failing tests:** `every_table_exception_round_trips` (for each of the 11 pairs, number→code→number), `plain_numbers_divide_by_1000` (e.g. 301000→"301", 506000→"506"), `unknown_number_is_none` (999999), `school_set_chosen_by_410002`, `symbol_record_too_short_is_error`.
- [ ] **Step 2: FAIL.** Step 3: implement; the table sits in `numbers.rs` as `const EXCEPTIONS: [(&str, i32); 11]` with the comment naming `freemapper/crates/freemapper/src/ocd/symbols.rs` and the ISSprOM 2019-2 check. Codes the embedded set does not contain return `None` (look them up in `SymbolSet`, see `symbol_set.rs`).
- [ ] **Step 4: PASS.** Step 5: commit `feat(omap): map OCAD symbol numbers to the symbol sets`.

### Task 4: Objects and the `MapDocument`

**Files:** Create `crates/freemapper-omap/src/ocd/objects.rs`; modify `crates/freemapper-omap/src/model.rs` (new field), `ocd/mod.rs` (`pub fn read_ocd(bytes: &[u8]) -> Result<MapDocument, OmapError>`).

**Interfaces:**
- Produces: `MapDocument.import_notes: Vec<ImportNote>` with `pub struct ImportNote { pub code: &'static str, pub severity: ImportSeverity, pub symbols: Vec<i32>, pub count: usize }` and `pub enum ImportSeverity { Info, Warning }`, exported from `lib.rs`; the field is empty for `.omap` (update every struct literal of `MapDocument` in core).
- Behaviour: points, lines, areas with holes (hole flag per §5.5), curve and corner flags (§5.2), single-line texts (§5.6) with anchor and rotation; graphic and image objects, OCAD course-setting objects and framed texts raise `ocd_object_unsupported` (framed text still read as plain text); a template or background map raises `ocd_template_ignored`.

- [ ] **Step 1: Failing tests:** `point_line_area_with_hole_read_equal_to_expected` (hand-built records), `curve_and_corner_flags_kept`, `text_rotation_in_tenth_degrees`, `coordinate_count_overrun_is_error`, `unmapped_symbol_drops_object_and_notes_it`, `under_half_mapped_adds_mostly_unmapped`, `nothing_mapped_is_refused_naming_numbers`, `template_string_gives_info_note`.
- [ ] **Step 2: FAIL.** Step 3: implement `read_ocd` composing Tasks 1 to 3; the part is a single `MapPart` named like the `.omap` default; the symbol set is the embedded one `choose_set` returns; units are the inverse of the writer's (read `convert.rs` for the factors and the y flip).
- [ ] **Step 4: PASS.** Step 5: commit `feat(omap): read OCAD objects into the map model`.

### Task 5: Dispatch, fixtures, round trip, core tag

**Files:** Modify `crates/freemapper-omap/src/read.rs` (`read_map_file`); create `crates/freemapper-omap/tests/ocd_roundtrip.rs`, `crates/freemapper-omap/tests/fixtures/ocd/{sprint,school}.ocd`, the `.omap` each came from, and `tests/fixtures/ocd/README.md` (source: freemapper commit hash and date, licence AGPL-3.0-or-later, our own maps); `CHANGELOG` of core per its convention.

- [ ] **Step 1: Failing tests:** `read_map_file_reads_ocd_by_magic`, `omap_named_ocd_and_ocd_named_omap_both_read`, `ocd_fixture_equals_omap_fixture` (colour-free comparison of objects: kind, coordinates, holes, symbol codes; scale; objects the writer dropped are counted and excluded), `local_real_file` (reads `FREEMAPPER_PRINT_OCAD_LOCAL` when set, prints counts only, never content; returns early with a printed line when unset).
- [ ] **Step 2: FAIL.** Step 3: dispatch `is_ocd` in `read_map_file`; generate the fixtures with the freemapper writer from its own sample maps (record the command in the fixtures README).
- [ ] **Step 4: Core gates green, push, CI green.** Step 5: commit `feat(omap): read_map_file accepts OCAD files`; tag the next core version (check with `git tag` in core; notify per the CLAUDE.md owner rule) only after CI is green.

---

## Print phase (this repository, worktree `.worktrees/feat/ocad-import`)

### Task 6: Tag bump, notes, CLI and MCP texts

**Files:** Modify `Cargo.toml` (all core git dependencies to the new tag), `Cargo.lock`; the place that collects `check` notes (find with `grep -rn "unknown_symbol\|notes" crates/freemapper-print/src/print.rs crates/freemapper-print/src/sheet/mod.rs`); `crates/freemapper-print-cli/src/main.rs` (help text of `--map`, `init`), `crates/freemapper-print-cli/src/mcp/*` (tool descriptions "map file"), `i18n/{de,en}/freemapper-print.ftl`, `crates/freemapper-print-cli/src/start/browse.rs` and `editor/web/start.js` (map filter takes `.omap` and `.ocd`), `crates/freemapper-print/src/frames.rs` (an `.ocd` has no frames; no error).

- [ ] **Step 1: Failing tests** (new `crates/freemapper-print-cli/tests/ocd_cli.rs` using the core fixtures copied here with their README, source and licence): `render_ocd_equals_render_omap_pdf` (bytes of the PDFs equal for the same map), `init_with_ocd_stores_the_ocd_path`, `check_lists_ocd_symbol_unmapped_with_numbers_and_count` (de and en), `export_ocd_project_writes_pdf`, `browse_lists_ocd_files_for_kind_omap`, `frames_on_ocd_adds_no_layout_and_no_error`, `local_real_file_check` (env `FREEMAPPER_PRINT_OCAD_LOCAL`, passes when unset).
- [ ] **Step 2: FAIL.** Step 3: bump the tag; turn `MapDocument.import_notes` into `check` notes with the codes of Global Constraints, severities as listed, texts de and en (names the numbers and the count, `ocd_mostly_unmapped` names the percentage); extend the map filter and the texts "map file"; `AGENTS.md` sentence "It reads `.omap` maps, not OCAD files" changes in Task 7.
- [ ] **Step 4: gates green.** Step 5: commit `feat(ocad): read .ocd maps in every command`.

### Task 7: Documentation, ADR, finish

**Files:** Create `docs/adr/0085-ocad-import.md` (context, decision, every `Ruling:` of the ledger, consequences; update `docs/adr/README.md` index); modify `docs/glossary.md` (OCAD number, import note), `docs/manual/{de,en}.md` (what is read, version 12 and later, stage 1 by number, notes and their meaning, no frames in `.ocd`, forest maps need stage 2, print at 100 % unchanged), `README.md`, `README.en.md` (status, what works), `AGENTS.md` (tell the person: reads `.omap` and OCAD 12 or later `.ocd`; unmapped symbols are named), `CHANGELOG.md`, `CHANGELOG.en.md`, `docs/superpowers/specs/2026-12-05-ocad-import-design.md` (status Accepted), `docs/tests.json` via `tests --fix`.

- [ ] **Step 1:** write the texts, then run `unslop` and `humanizer` over every user-facing part.
- [ ] **Step 2:** `scripts/check.sh`, `scripts/check.sh doc`, `scripts/e2e.sh` (the start page filter changed), `tests --fix`, `scripts/badges.sh` as commits.
- [ ] **Step 3:** final whole-branch review (most capable model), one fix wave, merge `--no-ff` into main, gates again on main, push both remotes, watch CI, remove worktree and branch, `cargo clean`, clean the scratchpad.
- [ ] **Step 4:** commit `docs(adr): OCAD import`; release at own judgement after green CI.

## Stage 2 (not in this plan)

Translating symbols that the sets do not know from their OCAD definition (point, single-colour line, filled area first; patterns and decorations later; ISOM forest maps need it) is its own spec and plan, started after this one ships and a real file shows what clubs use.
