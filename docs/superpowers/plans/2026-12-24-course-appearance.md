# Appearance settings of the course file: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox syntax.

**Goal:** Course sheets take circle size, line width, number look, centre dot and purple from the `.ppen`.

**Architecture:** The core draws the parts the size table cannot express (bold, outline, dot, two fixed symbols) through
one additive function. Print turns the file's values into one `Appearance` per event, and every user of the course
symbol sizes takes them from there.

**Tech Stack:** Rust 2024, freemapper-core (`freemapper-course`, `freemapper-render`), freemapper-print.

**Spec:** [design](../specs/2026-12-24-course-appearance-design.md)

## Global constraints
- No file values, or IOF XML: PDFs byte-identical to v0.21.0.
- Order of factors: standard size × file ratio × course factor. Outline and dot take the course factor.
- Ratios 0.25 to 4, outline and dot 0 to 5 mm, colour parts 0 to 1; a value outside is not applied and warned about.
- `scale-sizes`, number font, blend, auto leg gap and the colour of the descriptions stay unused.
- Present public signatures of the core stay. No `[patch]` on `main`; core is tagged after green CI.

## Review focus
- A ratio of 0, negative, NaN or 1e9: not applied, warned, no panic, no huge output (Task 2).
- Default values written out in the file (`control-circle-size-ratio="1"`, black outline 0): no note, same bytes (Task 2).
- A number correction with `base_seen` in a project whose file has ratios: at most reported as changed, never lost (Task 3).
- A file whose texts exceed the budget of `read_ppen_full`: still prints, with a warning (Task 2).
- A printed variation, a map exchange and a score course take the same look as a plain course (Task 3).

## Task 1: Core draws the look (worktree of freemapper-core, branch `feat/course-look`)
**Files:** `crates/freemapper-render/src/overprint/mod.rs`, `overprint/symbols.rs`; ADR 0064; changelogs.

**Produces:**
- `pub struct CourseLook { circle_ratio: f64, number_bold: bool, number_outline_mm: f64, center_dot_mm: f64 }`, `Default`
  = 1.0, false, 0.0, 0.0
- `overprint_with_course_look(…the parameters of overprint_with_looks…, look: &CourseLook) -> Overprint`
- `stop_symbols_with_look(…the parameters of stop_symbols…, look: &CourseLook)`
- `number_size_styled(text: &str, height: f64, look: &CourseLook) -> (f64, f64)`: bold width; the outline adds its
  width on every side (`height` and outline already scaled by the caller)

- [ ] Failing tests: the default look equals `overprint_with_looks`; a dot of 0.5 mm at factor 1.5 is a filled ring of
  0.75 mm across in `upper` for a control and for a map exchange at a control, none at start and finish; bold numbers
  have `bold: true` and the bold width; an outline adds one white stroked text per number to `own`, last; the bar of
  a map issue point and the forbidden crosses grow with `circle_ratio`, the spacing of the crosses does not.
- [ ] Implement; the old functions call the new ones with the default.
- [ ] fmt, clippy, tests, `scripts/check.sh`; merge, push, CI, tag v0.52.0.

## Task 2: Print reads and limits the values
**Files:** create `crates/freemapper-print/src/appearance.rs`; modify `courses.rs`, `project.rs` (`Sources`).

**Produces:**
- `[sources] course_appearance = "file" | "standard"`: `enum CourseAppearance { File, Standard }`, default `File`, not
  written when default
- `CourseFile::appearance: FileAppearance` and `LoadedCourses::appearance: Appearance`
- `Appearance::sizes(&self, rules: &RuleSet, kind: MapKind) -> CourseSymbolSizes`, `Appearance::purple(&self, rules) ->
  [f64; 4]`, `Appearance::look(&self) -> CourseLook`
- `enum AppearanceNote { Applied(Vec<Difference>), Unused(Vec<Difference>), OutOfRange { name, value }, NotRead }`;
  only the last two are warnings

- [ ] Failing tests: the ratios multiply exactly the sizes of the spec's table and no other; each limit from both
  sides; NaN; written defaults give no note; `standard` gives `Unused` and the plain sizes; over budget gives
  `NotRead` and loads.
- [ ] Implement, run, commit.

## Task 3: Every sheet uses them
**Files:** `sheet/course_sheet.rs`, `numbers.rs`; test `crates/freemapper-print/tests/appearance.rs` with
`tests/fixtures/appearance/` (own small `.ppen` and README).

- [ ] Failing tests: circle radius, line width, digit height, dot, outline and CMYK on the page; number placement keeps
  its gap from the larger circle; a variation and a score course take the look; the example projects stay
  byte-identical.
- [ ] Replace each call of `rules.course_symbol` and `rules.purple_cmyk` for course sheets. `resolve` and
  `changed_bases` take the `Appearance`.
- [ ] Run, commit.

## Task 4: Notes, documents, release of the branch
**Files:** `freemapper-print-cli/src/{notes.rs,ops/note.rs,ops/check.rs}`, both locale files, ADR 0096, glossary, both
manuals, AGENTS.md, roadmap, changelogs, `docs/tests.json`.

- [ ] Failing tests: kinds `course_appearance` (info), `course_appearance_unused` (info), `course_appearance_range` and
  `course_appearance_unread` (warning); exit code of `check` 0 with info only; texts in both languages.
- [ ] Implement, write the documents with `unslop` and `humanizer`.
- [ ] Look at a rendered sheet; full checks; independent review of the branch; merge `--no-ff`, checks on main, README
  check, push, CI; tell courseplan; clean up.
