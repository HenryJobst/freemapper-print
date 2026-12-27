# Course parts implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Purple Pen course with map exchanges prints one sheet per part, each with its own controls, map section and control description; parts joined by a map flip are front and back of one PDF.

**Architecture:** `freemapper-course` (core) reads the part data of a `.ppen` and cuts a fitted course into ordinary courses that carry a `CoursePart`. `freemapper-render` (core) draws the few things that differ at a cut. print cuts as the last step of `fit_course_file`, so the stale checks still see whole courses, and finds project rows through a `RowKey` (course and part) in place of a name.

**Tech Stack:** Rust 2024, quick-xml through core's `xml::drive`, toml/toml_edit as the project file uses it, clap, rmcp, serde. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-26-course-parts-design.md` (accepted, issue #35). Read it first; its Purple Pen rules are not repeated here.

## Global Constraints

- Core changes are additive: `Course` gains one field and is built with `..Default::default()`; no public signature changes. The courseplan session is told over SendMessage before the tag. The tag comes only after every CI check of the merged commit has been read as green.
- Courses without a map exchange, and every course with `split = false`, print byte-identical PDFs.
- No control, leg or number of a later part on an earlier sheet.
- Parts count from 1 in our data, project file and names; Purple Pen's `part` attributes count from 0.
- Names: `<course>-<n>`; of a variation `<course> <code>-<n>`.
- Caps: `MAX_PARTS_PER_COURSE = 50`, `MAX_PRINTED_PARTS = 2000` over all courses. A course over a cap prints whole, with the warning `parts_too_many`.
- Note kinds and severities: `course_parts` info; `part_flip_page_differs`, `part_flip_third_side`, `part_back_taken`, `part_mask_uncovers`, `stale_part_row`, `parts_too_many` warnings.
- JSON: `course` stays the printed name; added `base_course`, `part`, `page`; `version` stays 1.
- A local `[patch]` to `../freemapper-core` may be used while building and never reaches `main`.
- Gates per task: `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` (core: `--all-features` too), `cargo test`. Never use `timeout`; it does not exist on this Mac.
- Source English; notes, help and manuals German and English; user-facing text through `unslop` and `humanizer`. Conventional Commits with scope and the session's trailer lines.
- Purple Pen sources and files are fetched at commit `ea4b513` into a new empty directory in the scratchpad, read as data, never run. Fixtures get a README row with source or date and licence.

## Review Focus

- A real course named `X-2` beside the split course `X`: both print, two files, each with its own special objects, and `--course X-2` takes the real course (Tasks 5 and 6).
- Exporting one side of a flip pair into a folder that holds the pair's `X.pdf`: the pair's file is untouched, the side goes to `X-2.pdf` (Task 6).
- A control visited in two parts: its texts, number and correction are those of the visit on that sheet (Tasks 2, 4 and 5).
- Rows left over after an exchange was removed in Purple Pen: the course prints whole on its course row, and `check` names the stale part row (Task 7).
- `init --update` on a course with exchanges: one row per course, no row per part, nothing called new or stale (Task 8).

---

## Core phase (`../freemapper-core`, worktree `.worktrees/feat/course-parts`)

### Task 1: Read the part data and cut a course

**Files:**
- Create: `crates/freemapper-course/src/parts.rs`, `crates/freemapper-course/tests/parts.rs`, `crates/freemapper-course/tests/fixtures/courses/parts.ppen` (hand-made; README row)
- Modify: `crates/freemapper-course/src/model.rs` (`Course::part`), `src/ppen/mod.rs` (parse), `src/lib.rs` (re-exports), and every full `Course { … }` literal

**Interfaces (all produced, re-exported from `lib.rs`):**

```rust
/// On `Course<P>`: None for a whole course.
pub part: Option<CoursePart>,

#[derive(Debug, Clone, PartialEq)]
pub struct CoursePart {
    pub course: String,        // name of the course that was cut (`X`, or `Gabel A`)
    pub number: u32,           // from 1
    pub count: u32,
    pub first_stop: usize,     // index of the part's first stop in the whole course
    pub controls: usize,       // numbered controls of the whole course
    pub ends_at_exchange: bool,
    pub ends_with_flip: bool,
    pub finish: Option<Stop>,  // drawn without leg and row (`show-finish`), never on the last part
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PartData {
    /// Parts that show the finish, by Purple Pen's course id.
    pub show_finish: BTreeMap<u32, BTreeSet<u32>>,
    /// By index in `RawEvent::specials`, then course name: the parts the object is limited to. A course listed
    /// without `part` has no entry.
    pub specials: BTreeMap<usize, BTreeMap<String, BTreeSet<u32>>>,
}

pub fn read_ppen_parts(bytes: &[u8]) -> Result<PartData, CourseError>;
pub fn part_name(course: &str, number: u32) -> String; // "<course>-<n>"
/// The parts of `course`; empty when nothing cuts it.
pub fn course_parts<P: Clone>(course: &Course<P>, controls: &[Control<P>], show_finish: &BTreeSet<u32>) -> Vec<Course<P>>;
/// Lets the objects of `part`'s course apply to `part` where `data` does not limit them to other parts.
/// `limits` is the name under which `data` lists the course (the base course for a variation).
/// Each name it adds is paid from `text_left` (one budget of `MAX_TOTAL_TEXT_BYTES` per file), else `Limit`.
pub fn share_part_specials<P>(specials: &mut [Special<P>], data: &PartData, limits: &str, part: &Course<P>,
    text_left: &mut usize) -> Result<(), CourseError>;
/// How many parts `course` has, 1 when nothing cuts it. Callers apply their cap with it before cutting.
pub fn part_count<P>(course: &Course<P>, controls: &[Control<P>]) -> usize;
impl<P> Course<P> { pub fn filter_name(&self) -> Cow<'_, str> }
```

Decisions:
- `filter_name` is `name` for a whole course and `"<part.course>\u{1F}<number>"` for a part. Valid XML 1.0 cannot hold U+001F; the reader takes `&#31;`, so a crafted file can make such a name, and then a special object is shared, nothing more; `share_part_specials` pushes this name into `CourseFilter::Only`.
- A stop cuts when its effective kind (`stop.kind`, else the control's kind) is `MapExchange` and it is neither first nor last. Score courses are never cut.
- A part keeps `id`, `kind`, `climb_m`, `length_m`, scale, ratio, titles, load and score column; `family` too. `first_control_number` is the whole course's plus the numbered stops before `first_stop`, so an exchange at a control has one number on both parts. The rule for "numbered" is `numbered` in `freemapper-render/src/overprint/mod.rs:165`; move it to `freemapper-course` and use it from both.
- The reader keeps the index of a special object as it stands in `RawEvent::specials` (objects left out do not count) and must accept the same course listed several times with different `part` values. A listing without `part` lifts the limit for that course. A `part` or `part-options` value that is no number from 0 on is ignored, not an error.
- `finish` is the last stop of the whole course, if its kind is `Finish`.

- [ ] **Step 1: Write the failing tests** in `tests/parts.rs`. `parts.ppen` holds: `Wechsel` (start, 31, 32 with `map-exchange`, 33, 31, finish; `part-options part="0" show-finish="true"`), `Wende` (the same with `map-flip`), `Punkt` (exchange point of its own between 32 and 33), `Rand` (exchange at the first control and at the finish side only as first/last stop), a score course with an exchange flag, and special objects: water for `Wechsel` part 1 only, a text for `Wechsel` without part, a boundary for all.
  - `cuts_at_a_control`: names `["Wechsel-1", "Wechsel-2"]`; stop codes `[S,31,32]` and `[32,33,31,F]`; `legs.len() == stops.len() - 1` on both; `first_stop` 0 and 2; `first_control_number` 1 and 2; `controls == 4` on both; `ends_at_exchange` true, false; bends and gaps equal those of the whole course's legs.
  - `cuts_at_a_point_of_its_own`: the point is the last stop of part 1 and the first of part 2; the first control of part 2 has the number after the last of part 1.
  - `a_flip_is_marked`: `ends_with_flip` on `Wende-1` only.
  - `first_and_last_stop_cut_nothing`, `a_score_course_is_not_cut`: empty.
  - `sampleevent8_exchanges_has_four_parts`: stops per part `[1,59,53,41]`, `[41,72,47,<81>]`, `[<81>,71,77,78,43,75]`, `[75,45,80,38,2]`; only part 3 ends with a flip.
  - `show_finish_gives_the_finish_to_part_one`; without the option `finish` is `None`; never on the last part.
  - `specials_follow_their_part`: after `share_part_specials` the water applies to part 1 only, the text to both, `All` is unchanged; calling twice adds once.
  - `a_course_with_the_name_of_a_part_gets_nothing`: a plain course `Wechsel-2` shares no object with part 2.
  - `the_event_is_unchanged`: `read_ppen` gives the same event as before for every fixture (all `part` are `None`).
  - `bad_part_values_are_ignored`: `part="-1"`, `part="x"`.
- [ ] **Step 2: Run, expect FAIL:** `cargo test -p freemapper-course --test parts`.
- [ ] **Step 3: Implement.** `read_ppen_parts` is a reader pass of its own like `read_ppen_descriptions`.
- [ ] **Step 4: Run, expect PASS**, plus `cargo test --workspace --all-features`.
- [ ] **Step 5: Commit** `feat(course): cut a course at its map exchanges`.

### Task 2: Draw a part, and report the overflow of both orientations

**Files:**
- Modify: `crates/freemapper-render/src/overprint/mod.rs` (`placed_stops`, the match at :752-805, `drawn_legs`, the specials at :860), `src/overprint/looks.rs`, `src/build.rs`
- Test: the tests in those modules

**Interfaces:**
- Consumes: `Course::part`, `Course::filter_name` (Task 1).
- Produces: `BuildReport::orientation_overflow: Option<[(f64, f64); 2]>`, portrait then landscape, each `(area, dx + dy)` as `page_size` compares them; `None` for an empty map. `page_size` uses the same numbers, so both never disagree.

Decisions: on the last stop of a part with `ends_at_exchange`, a control draws its circle without the triangle, and an exchange point of its own draws nothing while its leg stays. `CoursePart::finish` is drawn as the finish circles, without leg and number. Special objects are filtered by `filter_name()`.

- [ ] **Step 1: Look up two rules** in Purple Pen at `ea4b513` (`CourseFormatter.cs`, `CourseView.cs`): where the leg to an undrawn exchange point ends (at the point or at the triangle's radius), and whether `show-finish` applies when the part's last stop is the finish control's neighbour. Follow what is there; quote file and line in the core ADR.
- [ ] **Step 2: Write the failing tests:** `a_part_that_ends_at_a_control_has_no_triangle` (one circle, no triangle on part 1; circle and triangle on part 2), `an_exchange_point_at_the_end_is_not_drawn_but_its_route_is`, `the_finish_of_show_finish_has_no_leg_and_no_number`, `numbers_run_on_across_the_cut` (labels of part 2 start with the exchange control's number), `special_objects_follow_the_filter_name`, `a_whole_course_draws_as_before` (Overprint equal to the one of the same course before the change, by the existing snapshots), and in `build.rs` `both_orientations_report_their_overflow` (a wide map: landscape smaller; `Auto` picks the smaller).
- [ ] **Step 3: Run, expect FAIL.** `cargo test -p freemapper-render --all-features`
- [ ] **Step 4: Implement. Step 5: PASS.**
- [ ] **Step 6: Commit** `feat(render): draw a part of a course`, `feat(render): report the overflow of both orientations`.

### Task 3: Core documents and release v0.56.0

**Files:** core `docs/adr/0067-course-parts.md` and its index, `docs/glossary.md` (part, map flip), `CHANGELOG.md`, `CHANGELOG.en.md`, `docs/tests.json`, READMEs if they list features, version files.

- [ ] Write the ADR (cut into ordinary courses, `filter_name`, additive field, the Purple Pen sources), changelog entries, glossary rows.
- [ ] `scripts/check.sh` and its `doc coverage msrv complexity hack mutants architecture tests` runs pass; add tests for surviving mutants of the new code.
- [ ] Review, PR, read every check as green, merge `--no-ff`, push both remotes. Message the courseplan session: additive change, new tag coming.
- [ ] After green CI on `main`: release commit, annotated tag `v0.56.0`, push, check CI.

---

## Print phase (this branch)

### Task 4: Rows for parts in the project file

**Files:**
- Modify: `Cargo.toml` (core tag), `crates/freemapper-print/src/project.rs`, `src/courses.rs` (`layout_for`, `mask_for`), `src/numbers.rs`, `src/sheet/course_sheet.rs`, and the callers of `settings_name` and `layout_for` in both crates; `docs/glossary.md`
- Test: `project.rs`, `courses.rs`, `numbers.rs`

**Interfaces:**

```rust
/// The project rows that apply to a printed course.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowKey<'a> { pub course: &'a str, pub part: Option<u32> }
// Assignment: + part: Option<u32>, + split: bool (default true, written only when false), + no_mask: bool (default false)
// DescriptionPlacement, NumberCorrection: + part: Option<u32>
impl Project {
    pub fn assignment(&self, key: RowKey<'_>) -> Option<&Assignment>;          // part row, else course row
    pub fn mask_id(&self, key: RowKey<'_>) -> Option<&str>;                    // see below
    pub fn description_placement(&self, key: RowKey<'_>) -> Option<&DescriptionPlacement>; // part row, else course row
    pub fn number_correction(&self, key: RowKey<'_>, control: &str) -> Option<&NumberCorrection>; // same
}
impl LoadedCourses { pub fn row_key<'a>(&'a self, course: &'a Course<MapCoord>) -> RowKey<'a>; } // replaces settings_name
pub fn layout_for<'a>(project: &'a Project, key: RowKey<'_>) -> (&'a LayoutSpec, Option<LayoutNote>);
pub fn mask_for<'a>(project: &'a Project, loaded: &LoadedCourses, course: &Course<MapCoord>) -> Vec<MaskRef<'a>>;
```

Decisions: `mask_id` of a part is its row's `mask`; `None` with `no_mask`; else the course row's. `no_mask = true` on a part means no `[[masks]]` entry; the white-outs of the course file still apply as they do for a course without `mask`. `append_mask` takes the key: an existing row gets the `mask` line, a part without a row gets a new `[[assignments]]` table with `part` and the course's layout. White-outs filter by `course.filter_name()`.

- [ ] **Step 1: Failing tests:** rows with `part`, `split = false`, `no_mask = true` load and round-trip, and a file without them saves byte-identical; refused with the field named: `part = 0`, two rows for one course and part (in each of the three tables), `split` or `variations` on a part row, `no_mask` on a course row, `no_mask` with `mask`, `part` on a layout-scoped `[[numbers]]` row; lookup: part row wins, falls back to the course row, `mask_id` inherits and `no_mask` stops it; `append_mask` for a part with and without a row, and refused when the part has a mask.
- [ ] **Step 2: FAIL. Step 3: Implement. Step 4: PASS** with all existing tests unchanged except for the new signatures.
- [ ] **Step 5: Commit** `feat(project): rows for the parts of a course`.

### Task 5: Cut the courses and draw the sheet of a part

**Files:**
- Create: `crates/freemapper-print/src/parts.rs`, `crates/freemapper-print/tests/parts.rs`, fixture project `crates/freemapper-print/tests/fixtures/courses/luebeck-parts.ppen` on the Lübeck map of `luebeck-variations.ppen` (hand-made, README row) with courses `Wechsel`, `Wende`, `Dreifach` (exchange, then flip), `Doppelwende` (flip, flip), `Gabel` (fork, then exchange) and a plain `Wechsel-2` with a special object of its own
- Modify: `src/courses.rs`, `src/describe/texts.rs`, `src/describe/rows.rs`, `src/sheet/course_sheet.rs`, `src/sheet/course_texts.rs`, `src/sheet/mask_check.rs`

**Interfaces:**

```rust
// parts.rs
pub const MAX_PARTS_PER_COURSE: usize = 50;
pub const MAX_PRINTED_PARTS: usize = 2000;
/// A course that prints in parts.
pub struct SplitCourse { pub course: String, pub settings: String, pub parts: Vec<String> } // names X-1, X-2
pub enum PartNote { Parts { course, parts: usize, files: Vec<String> }, TooMany { course, parts: usize },
    FlipPageDiffers { course, front: u32, back: u32 }, FlipThirdSide { course, part: u32 },
    StaleRow { table: RowTable, course, part: Option<u32> } }
// CourseFile + parts: PartData; LoadedCourses + split: Vec<SplitCourse>, + part_notes: Vec<PartNote>
impl LoadedCourses {
    /// The event course `name`; a whole course wins over a part of the same name.
    pub fn course(&self, name: &str) -> Option<&Course<MapCoord>>;
}
```

Decisions:
- `fit_course_file` cuts last, after the stale entries, `changed_bases` and the variation notes, which keep seeing whole courses. The parts take the place of their course. White-outs and `SpecialLook` are built after `share_part_specials`.
- `part_count` is checked against the caps before anything is copied. The points of the parts are paid from what `MAX_TOTAL_POINTS` leaves, the names of special objects from one `MAX_TOTAL_TEXT_BYTES`; an overrun is `CourseLoadError::Read` with `CourseError::Limit`, as for variations.
- Each part's `length_m` is set to `course_length_m` of the whole course and the number of controls comes from `part.controls`, so title block, header and `$(CourseLength)` show the whole.
- `FileDescriptions::visit` looks up `part.course` and `first_stop + stop`.
- `$(CourseName)` is the settings course, `$(Variation)` the code without the part, `$(CoursePart)` the number. `{course}` and the header's course name are the printed name.
- `part.finish` widens the centring box and counts for `CourseOutsideFrame` and the obstacles of the automatic box; it gets no number, no row, and no note about being hidden by a mask.
- `DefaultLayout` is noted once per course, on its first part.
- Every lookup of an event course by name goes through `course()`.

- [ ] **Step 1: Failing tests** in `tests/parts.rs`:
  - `a_part_shows_only_its_own_stops`: the numbers on sheet 1 and 2 of `Wechsel`; no number, circle or leg of part 2 on sheet 1.
  - `split_false_and_plain_courses_give_the_bytes_of_today`: PDF bytes equal to those of the same project with the cutting code bypassed (compare with a checked-in SHA-256 taken from `main` before this task).
  - `the_sheet_centres_on_the_part`, and with `show-finish` on part and finish.
  - `the_description_of_a_part`: numbers run on; 13.5control or 15.6 on the part that ends; 13.5 before an exchange point; the header has the whole course's length and climb; no finish row for `show-finish`.
  - `the_texts_of_a_visit_follow_the_part`: a control visited in both parts with different visit lines.
  - `placeholders_name_the_part`: `$(CoursePart)`, `$(CourseName)`, `$(Variation)`, `{course}` for `Wechsel-2` and `Gabel A-2`.
  - `special_objects_and_white_outs_follow_the_part`; `a_real_course_named_like_a_part_keeps_its_own_objects`.
  - `rows_of_a_part`: layout, mask, `no_mask` under a masked course, description placement and number correction on one side of the exchange; a part row counts for every variation of `Gabel`.
  - `too_many_parts_print_whole_with_a_warning`: 51 parts.
- [ ] **Step 2: FAIL. Step 3: Implement. Step 4: PASS**, all existing tests green.
- [ ] **Step 5: Commit** `feat(courses): one sheet per part of a course`.

### Task 6: Files, flip pairs, selection

**Files:** Modify `crates/freemapper-print/src/export.rs`, `src/parts.rs`, `src/print.rs` (`PrintReport::orientation_overflow`), `src/sheet/course_sheet.rs`, `crates/freemapper-print-cli/src/editor/preview.rs`; tests in `export.rs` and `tests/parts.rs`

**Interfaces:**

```rust
/// Which parts share a sheet of paper, from the cuts in order (true: map flip). Pairs form from the front.
pub fn part_groups(flips: &[bool]) -> Vec<Vec<u32>>;
/// The layout `course` is drawn on: its row's, with the orientation its flip pair shares.
pub fn sheet_layout<'a>(project: &'a LoadedProject, map: &MapDocument, courses: &LoadedCourses,
    course: &Course<MapCoord>) -> Result<Cow<'a, LayoutSpec>, SheetError>;
```

Decisions:
- `part_groups`: `[] → [[1]]`, `[f] → [[1],[2]]`, `[t] → [[1,2]]`, `[f,t] → [[1],[2,3]]`, `[t,t] → [[1,2],[3]]`, `[t,t,t] → [[1,2],[3,4]]`. The third-side note is given for every flip that starts a new file.
- Stem: the course's plain stem for a group of all parts, else `<course>-1`, `<course>-1+2`. Names for sides exported alone (`X-2`) are reserved with the others, so no file name means two things and a real course `X-2` and the part get different files whatever is selected.
- An export that selects both sides of a pair writes one file and calls `on_course` for each side with `page` 1 and 2; one side alone is its own file. In the single file the parts are consecutive pages.
- Orientation: both `auto` → sum `orientation_overflow` of both sides, smaller area, then length, then portrait; one fixed → the other follows; both fixed → each its own. Drawing a pair on `auto` builds each map page once more; accept it and say so in the ADR.
- `FlipPageDiffers` when page sizes differ or the fixed orientations do.
- `fallback = "back"` on a side of a pair acts as `warn` and adds `SheetNote::PartBackTaken`.
- `select_courses`: a name of the event by `course()`, then a split course (all parts), then a variation course (its chosen variations with their parts). `resolve_selection` lets `<course> <code>-<n>` add `<code>` to the choice.

- [ ] **Step 1: Failing tests:** `part_groups` for the six cases; the four rows of the spec's file table with page counts, and the third-side note; `one_side_alone_leaves_the_file_of_the_pair` (bytes of `Wende.pdf` unchanged, `Wende-2.pdf` written); `a_real_x_2_and_the_part_get_two_files`; `course_x_selects_all_parts_and_x_2_the_real_course`; `a_part_of_an_unchosen_variation_can_be_selected` (`Gabel A-2`); `a_pair_on_auto_shares_one_orientation` where the sides alone would differ, and `check`, export of one side and the editor preview give the same page size; one side fixed; different paper warns; `back` on a pair warns; single file has consecutive pages; at most one rendered page alive (`live_pages`).
- [ ] **Step 2: FAIL. Step 3: Implement. Step 4: PASS. Step 5: Commit** `feat(export): a map flip is front and back of one PDF`.

### Task 7: Notes

**Files:** Modify `crates/freemapper-print/src/{parts,courses}.rs`, `src/sheet/{mod,mask_check}.rs`, `crates/freemapper-print-cli/src/{notes.rs,ops/note.rs}` and the `ftl` files de/en

**Interfaces:** `SheetNote::PartMaskUncovers { course: String, controls: Vec<String> }`; note kinds as in Global Constraints.

Decisions: `course_parts` names the number of parts, their files and `split = false`. `part_mask_uncovers` looks only at `[[masks]]` entries applied to the part: it names controls of the same course that the part does not visit, whose centre is in the frame and not under a mask, while the masks do cover part of the map; the finish of `show-finish` does not count; the text gives `masks window --course "<part>" --assign`. `stale_part_row` covers assignment, number and placement rows whose part does not exist or whose course is not split; a number row also stays subject to `Stale::Correction` when the part does not visit its control.

- [ ] **Step 1: Failing tests:** one per kind with its severity and both languages; a course-wide window mask on a part warns, a mask built for the part does not; an exchange removed from the file leaves `stale_part_row` and a whole sheet; `check` exits 0 with `course_parts` alone and 1 with a warning.
- [ ] **Step 2: FAIL. Step 3: Implement. Step 4: PASS. Step 5: Commit** `feat(check): notes about the parts of a course`.

### Task 8: Command line, MCP and JSON

**Files:** Modify `crates/freemapper-print-cli/src/ops/{mod,error,check,export,numbers,masks,descriptions,edit,init,project}.rs`, `src/{args,report,mcp,errors}.rs`, `ftl`; tests beside them and in `tests/project_cli.rs`, `tests/mcp_cli.rs`

**Interfaces:** `OpError::NeedsPart { course: String, parts: Vec<String> }`; `settings_course(courses, name) -> Result<OwnedRowKey, OpError>` with `OwnedRowKey { course: String, part: Option<u32> }`; `Sheet`, `CourseInfo` + `base_course: Option<String>`, `part: Option<u32>` (left out when `None`); written entries of `files` in JSON + `page` for a flip pair, one entry per sheet with the same `path`.

- [ ] **Step 1: Failing tests:** `numbers accept`, `masks window`, `descriptions accept` with `Wechsel` refuse with exit 2 and list the parts, with `Wechsel-2` write a row with `part = 2`; `descriptions set` and `assign_mask` with `Wechsel` write the course row, with `Wechsel-2` the part row; `assign_mask` without a mask on a part writes `no_mask = true`, and with a mask removes it; `set_variations` refuses a part; the scope text of `numbers accept` names the part; `descriptions --course Wechsel` lists its parts; `export --json` and `check --json` of `Wende`: `base_course`, `part`, `page` 1 and 2, `version` 1, and no new field on a plain course; `init` and `init --update` write one row for `Wechsel` and a second run says nothing is new; `masks corridor --course Wechsel` works with the course row.
- [ ] **Step 2: FAIL. Step 3: Implement. Step 4: PASS. Step 5: Commit** `feat(cli): commands and JSON know the parts of a course`.

### Task 9: Editor

**Files:** Modify `crates/freemapper-print-cli/src/editor/{api,edits,preview,state}.rs`, `src/editor/web/*.js` where needed, `tests/e2e/editor.test.mjs`

Decisions: parts are listed like courses, in order, under their printed names. An edit on a part's sheet writes the part's row; the description form and the mask choice say which part they apply to; choosing "no mask" writes `no_mask`.

- [ ] **Step 1: Failing tests:** in `server.rs`: the list has `Wende-1`, `Wende-2`; moving the description on `Wende-2` writes a row with `part = 2` and leaves the sheet of `Wende-1` unchanged; one e2e test selects a part, moves the box and undoes it.
- [ ] **Step 2: FAIL. Step 3: Implement. Step 4: PASS**, with `scripts/e2e.sh`. **Step 5: Commit** `feat(editor): the parts of a course`.

### Task 10: Documents

**Files:** `docs/adr/0099-course-parts.md` and index, `docs/manual/{de,en}.md` (chapters 5 and 8), `README.md`, `README.en.md`, `AGENTS.md`, both changelogs, `docs/glossary.md`, `docs/tests.json`, badges

- [ ] ADR with the decisions of spec and plan and every `Ruling:` of the ledger; the manual explains files, rows, `split = false`, duplex printing and that a single file with an odd number of pages before a flip pair is not for duplex; it says that Purple Pen's print areas are not read. The changelog says first that existing projects with map exchanges now print several sheets.
- [ ] All of it through `unslop` and `humanizer`. `scripts/check.sh`, `check.sh doc coverage msrv complexity hack mutants architecture`, `tests --fix`, `sbom --fix`.
- [ ] Look at the PDFs of `Wechsel`, `Wende` and `Dreifach` as images before the merge.
- [ ] **Commit**, whole-branch review, PR, merge after green CI, close #35.
