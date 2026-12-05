# Course variations (forks and loops from the `.ppen`) implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Purple Pen course with forks or loops prints one sheet per chosen variation, `<course> <code>.pdf` with the control description of exactly that path. The person chooses the variations in the project file, on the command line, over MCP or through an IOF XML team table.

**Architecture:** Core phase first (`../freemapper-core`, crate `freemapper-course`, owned by this project). The `.ppen` reader keeps the fork and loop graph of each variation course as a new type `VariationCourse` next to `Course`. The type counts variations without enumerating them, gives letters and codes by Purple Pen's rule, and expands one code into an ordinary `Course<RawPoint>` named `<course> <code>` with family `<course>`. A reader for the IOF XML team table comes with it. Core is tagged; then the print phase bumps the tag. Print chooses the codes (project ∪ team table, or the command line instead), expands them into the raw event before the fit, and widens special-object filters to the variation names. Sheet code then draws the variations as plain courses. Project rows (layout, mask, description placement, number corrections) stay keyed by the base course and are looked up through `LoadedCourses::settings_name`.

**Tech Stack:** Rust 2024, quick-xml through core's `xml::drive`, clap, rmcp, serde. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-05-course-variations-design.md` (Accepted, issue #22). Read it first, together with the research summary below. The research report in `/tmp` will not survive, so its load-bearing facts are copied here.

**Timing:** after #20 and #21 (released in 0.17.0), before the OCAD plan. This plan takes ADR 0086 in print; the OCAD plan's ADR becomes 0087 (that plan's file is not edited here; whoever builds it renumbers). Core's next ADR is 0048.

### Purple Pen facts the code must follow (research of 2026-12-05, Purple Pen commit `bcd20c43c15a1f7746c68fa1ea9c881228ea5aee`)

- A split is a `course-control` with `variation="fork"|"loop"`, `variation-end="<cc id>"`, a `next`, and an ordered list of `<variation course-control="<cc id>"/>` children. Every member of a group carries the same `variation`, `variation-end` and list, each with its own `control` (usually the same control id) and its own `next`. `<variation>` children on a cc without `variation` is an error in Purple Pen.
- Fork of n: the list has n members, one of them the trunk cc itself; `variation-end` is the join (the original cc's `next`). A branch is the member followed along `next` up to the join (exclusive). The member is the branch's first stop, so the split control is visited once in every variation.
- Loop of m: the list has m+1 entries; entry 0 is the exit and equals `variation-end` and the trunk cc. Loop i is member i followed along `next` until it comes back to the exit (exclusive). A variation runs all m loops in some order, each starting with its member (same control as the exit), then visits the exit once and goes on along the exit's `next`.
- Splits nest inside branches and loop bodies (sample: a fork inside one loop body).
- Variation path (Purple Pen `VariationInfo.VariationPath`): the chosen member id at each split in walk order. A loop contributes its members in the order run, then the exit id. Example: `2,27,30,26,25,4,28` ↔ `AEFDCI`.
- Letters (Purple Pen `GetVariantCodeMapping`): one per branch-start member, per course, `A`–`Z` then `a`–`z`; loop entry 0 gets none. Groups take their letters when the combined walk first reaches any of their members; inside a group, array order. Combined walk: along the trunk; at a split, first every other member's branch in array order (skipping the arriving cc), then the arriving cc's branch, then the join (fork) or the exit's `next` (loop). Sample letters: fork `{2,24}` A,B; loop `{4,25,26,27}` C,D,E; nested fork `{30,21}` F,G; fork `{9,28,29}` H,I,J.
- Code = the letters of the path's members in walk order, exits skipped. Name = `<course name> <code>`. All variations sort by code with `OrdinalIgnoreCase`.
- Count: splits in sequence multiply; a fork is the sum of its branches' counts; a loop of m is m! times the product of its bodies' counts. Sample Course 1 (`variations.ppen`): 37.
- Not in the `.ppen`: letters, the variation list, relay team/leg assignments. The IOF XML 3.0 export writes per team a `TeamCourseAssignment` with `BibNumber`, `TeamName` and per leg `TeamMemberCourseAssignment` with `Leg`, `CourseName` (`<course> <code>`) and `CourseFamily` (`<course>`).
- Licence of Purple Pen files: the precedent in `freemapper-core/crates/freemapper-course/tests/fixtures/courses/ppen/README.md` (BSD 3-clause text taken from the source headers, "Copyright (c) 2006-2008, Peter Golde"; the repository has no top-level licence file). The research report said MS-PL, which was wrong (BSD-3); check the header of the fetched files and of `src/PurplePenCore/EventDB.cs` at the pinned commit, and copy the text that is actually there.

## Global Constraints

- Letters and codes follow Purple Pen's rule exactly. A structure the oracle does not cover is refused with a note until a real sample shows its letters. Codes compare case-sensitively.
- Caps: count with saturating `u64` arithmetic; `MAX_VARIATIONS_LISTED = 5_000` (enumeration); `MAX_BRANCH_LETTERS = 52`; `MAX_SPLIT_DEPTH = 16`; at most 53 `<variation>` entries per cc; `MAX_CHOSEN_VARIATIONS = 500` per course (print); `LISTED_CODES = 50` (codes in the unchosen note); `FIRST_CODES = 10` (codes `list_courses`, `check` and error messages show).
- A course the reader cannot walk is left out with a note; the other courses read and print. Broken structure is an `Err`/note, never a panic, never a whole-file error.
- `read_ppen` returns exactly what it returns today (same courses, same `CourseNote::Variations` notes). Every core change is additive: no public type changes shape. If one must after all, tell the courseplan session over SendMessage before the core tag.
- Plain courses print byte-identical PDFs.
- Per-course project rows stay keyed by the base course name and apply to every variation. A variation has no rows of its own; a write command given a variation name writes the base course's row.
- `--variant` (and MCP `variants`) replaces the project's and the team table's choice for that run; without it, project ∪ team table applies. `--course "<course> <code>"` is shorthand for one variation; a plain course with exactly that name wins.
- Stable note codes: `course_variations` (warning, unchosen: count and up to 50 codes), `variation_unknown` (error, project code the course lacks; export stops), `variation_too_many` (error, chosen list over 500), `variation_assignments_unmatched` (warning, team-table code the course lacks; export goes on, `check` exits 1), `variation_family_unknown` (info, team-table family the `.ppen` lacks). Builder additions, recorded in the ADR: `course_variations_unreadable` (warning), `variation_name_taken` (error), `variation_control_not_visited` (info).
- Core: two phases. Core reader, tests and tag first; during development a local `[patch]` to `../freemapper-core` in the print worktree may be used, and it never reaches `main`. Then the print phase bumps every core git dependency to the new tag. Core rules from `../freemapper-core/CLAUDE.md` apply in core (its gates, its ADR and changelog, crate as commit scope).
- Fixtures name source, date or commit, and licence in a README next to them. Downloads go into their own new empty directory in the session scratchpad and are read as data, never run.
- Print gates per task: `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test`. Before a push also `scripts/check.sh`, `scripts/check.sh doc`, `scripts/check.sh tests --fix` and `scripts/badges.sh`, each as its own commit when it changes files, and README.md and README.en.md current.
- Texts de and en (`ftl`). User-facing text (manual, READMEs, AGENTS.md, changelogs, ADR, notes, CLI help, MCP tool descriptions) goes through `unslop` and `humanizer`. Source English, terms from `docs/glossary.md` (new terms there first). Conventional Commits with scope and the two trailer lines the session gives. Branch and worktree per repository: `.worktrees/feat/course-variations`.

## Review Focus

- Two codes that differ only in case (`Ab`, `AB`, past letter 26) on a case-insensitive file system: two distinct PDF files, neither overwrites the other (test in Task 8).
- A code typed in the wrong case (`abc` for `ABC`) in the project or on the command line: refused as unknown, and the message lists valid codes, so the person sees the case (tests in Tasks 7 and 9).
- A team table exported from an older state of the `.ppen` (a code or a course that no longer exists): the export goes on, `check` exits 1 with `variation_assignments_unmatched` or informs with `variation_family_unknown` (tests in Tasks 7 and 9).
- A loop of 8 branches and nothing chosen: the note gives 40,320 without codes, `list_courses` still shows the first ten codes, and both come back at once (tests in Tasks 2 and 7).
- A plain course named like a variation (`Gabel A` next to forked `Gabel`): `--course "Gabel A"` takes the plain one; choosing `A` for `Gabel` as well is the error `variation_name_taken`, never two sheets of one name (tests in Tasks 7 and 9).

---

## Core phase (repository `../freemapper-core`, worktree `.worktrees/feat/course-variations`)

### Task 1: Read the fork and loop graph

**Files:**
- Create: `crates/freemapper-course/src/variation/mod.rs` (public types, graph, validation)
- Modify: `crates/freemapper-course/src/ppen/mod.rs` (`PCc` gains `split: Option<PSplit>`, parse `variation`, `variation-end`, the `<variation course-control>` list; `known_children` adds `variation-naming` as skipped; `finish` builds a `VariationCourse` or a `RefusedCourse` where it now only notes `CourseNote::Variations`; the module doc), `crates/freemapper-course/src/lib.rs` (`pub mod variation;` and re-exports)
- Test: `crates/freemapper-course/tests/variations.rs` (new), `crates/freemapper-course/tests/fixtures/courses/` (hand-made `fork.ppen`, `loop.ppen`, rows in `fixtures/courses/README.md`: hand-written, date, AGPL like the repo)

**Interfaces:**
- Produces:
  - `pub fn read_ppen_with_variations(bytes: &[u8]) -> Result<(RawEvent, Variations), CourseError>` in `ppen/mod.rs`. `read_ppen(bytes)` becomes `read_ppen_with_variations(bytes).map(|(e, _)| e)`.
  - `#[derive(Debug, Clone, PartialEq, Default)] pub struct Variations { pub courses: Vec<VariationCourse>, pub refused: Vec<RefusedCourse> }`, in course order.
  - `#[derive(Debug, Clone, PartialEq)] pub struct RefusedCourse { pub name: String, pub error: VariationError }`
  - `#[derive(Debug, Clone, PartialEq)] pub struct VariationCourse { pub id: Option<u32>, pub name: String, pub index: usize, pub print_scale_hint: Option<u32>, /* private: kind, climb, secondary_title, course_obj_ratio, nodes, splits, filtered leg table */ }`. `index` is the position in `RawEvent::courses` the course would have had.
  - `#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)] pub enum VariationError { UnknownKind { id: i64, value: String }, MissingEnd { id: i64 }, MissingBranches { id: i64 }, BranchesWithoutVariation { id: i64 }, Undefined { id: i64 }, Mismatch { id: i64 }, Unreachable { id: i64 }, UsedTwice { id: i64 }, TooManyBranches, TooDeep, Unverified { shape: &'static str }, Score, Control { id: i64 }, TooManyStops }` with one English sentence each (`Unverified` is produced in Task 2).
  - `pub const MAX_BRANCH_LETTERS: usize = 52; pub const MAX_SPLIT_DEPTH: usize = 16;`

Decisions: a `variation` value other than `fork`/`loop` refuses the course (Purple Pen would read it as no split; a silently wrong map is worse). Ids stay `i64` as the file has them; nothing is keyed by control id. The validation walks every branch once with a visited set and a step cap of `MAX_STOPS_PER_COURSE`. A branch that leaves its group, never reaches its join, or reuses a cc is `Unreachable`/`UsedTwice`. Score courses with a split are `Score`. A control without location on any branch is `Control`, and it refuses only that course.

- [ ] **Step 1: Write the failing tests** in `tests/variations.rs` (inline bodies through a `ppen(body)` helper like `tests/read_ppen.rs`, plus the two fixtures):
  - `read_ppen_is_unchanged`: for every fixture under `tests/fixtures/courses/` and the inline bodies of `tests/read_ppen.rs:530-545` and `:850-880`, `read_ppen(b).unwrap() == read_ppen_with_variations(b).unwrap().0`.
  - `fork_and_loop_courses_are_read_as_variation_courses`: `fork.ppen` gives `courses[0].name == "Gabel"`, `refused.is_empty()`, and `index` equal to the number of plain courses sorted before it; the event still has `CourseNote::Variations("Gabel")` and the plain course `Plain`.
  - `members_with_the_same_control_are_kept_apart`: in `fork.ppen` both members use one control id; the course reads (no `UsedTwice`).
  - One test per refusal, each asserting the exact `VariationError` and that the other course of the body still reads: `missing_variation_end`, `member_without_branch_list`, `branch_list_without_variation`, `unknown_variation_kind` (`variation="split"`), `undefined_member`, `members_disagree` (different `variation-end`), `branch_cycle` (body `next` loops back into itself, never to the exit), `branch_never_joins`, `cc_used_twice`, `fifty_three_branches` (`TooManyBranches`), `score_course_with_fork`, `branch_control_without_location`.
- [ ] **Step 2: Run, expect FAIL:** `cargo test -p freemapper-course --test variations` (unresolved `read_ppen_with_variations`).
- [ ] **Step 3: Implement** the parse in `ppen/mod.rs` and the graph build and validation in `variation/mod.rs`. Refactor the leg construction of `finish` (`ppen/mod.rs:1137-1162`) into one function that the plain path and the variation course both use. The variation course keeps the legs whose two control ids both belong to its nodes, paid from the same point budget, so `expand` (Task 3) builds legs exactly as the plain path does.
- [ ] **Step 4: Run, expect PASS**, plus `cargo test -p freemapper-course` (all existing reader and patch tests green; `write/patch.rs` keeps refusing variation courses unchanged).
- [ ] **Step 5: Commit** `feat(course): read the fork and loop graph of Purple Pen courses`.

### Task 2: Count, letters, codes; Purple Pen's samples as the oracle

**Files:**
- Create: `crates/freemapper-course/src/variation/walk.rs` (count, letters, combined walk, code parse, lazy enumeration)
- Create: `crates/freemapper-course/tests/fixtures/courses/ppen/variations.ppen` (Purple Pen sample, unchanged), `tests/fixtures/courses/pp-examples.ppen` (hand-made rebuild of the same structure with the ids of the research), `tests/fixtures/courses/fork-in-fork.ppen` (hand-made)
- Modify: `tests/fixtures/courses/ppen/README.md` (row, SHA-256, commit `bcd20c43…`, licence as found), `tests/fixtures/courses/README.md`, `src/variation/mod.rs`
- Test: `tests/variations.rs`

**Interfaces:**
- Consumes: `VariationCourse`, `Variations` (Task 1).
- Produces on `impl VariationCourse`: `pub fn count(&self) -> u64` (saturating); `pub fn first_codes(&self, n: usize) -> Vec<String>`; `pub fn codes(&self) -> Result<Vec<String>, CodeError>`; `pub fn variation_path(&self, code: &str) -> Result<Vec<i64>, CodeError>`. Also `pub const MAX_VARIATIONS_LISTED: usize = 5_000;` and `#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)] pub enum CodeError { Unknown { course: String, code: String }, TooMany { course: String, count: u64, cap: usize } }`.

Decisions:
- `codes()` refuses above `MAX_VARIATIONS_LISTED` before enumerating. It sorts with ASCII-uppercase comparison (`OrdinalIgnoreCase` for letters), ties broken by plain byte order.
- `first_codes(n)` is a lazy depth-first walk taking branches in letter order. It stops after n codes and never enumerates the rest. With at most 26 letters this is exactly the sorted order, and a test pins it.
- `variation_path` parses the code in one walk: at a fork the next letter must name one of its members; at a loop, letters are read until every member is run once, each body walked, nested letters included. Leftover or missing letters, or a letter of the wrong group, give `Unknown`. No enumeration.
- Oracle-covered shapes: splits in sequence on the trunk, and a fork inside one loop body whose branches hold no further split. Anything else (a split inside a fork branch, a loop inside a loop body, forks in two bodies of one loop, deeper nesting) is refused in the Task 1 validation with `Unverified { shape }`. If a fetched sample with expected codes contains one of these shapes, allow exactly that shape, pin it with that sample's test, and name it in core ADR 0048.

- [ ] **Step 1: Fetch the oracle** into a new empty directory (data only; nothing is run):

```bash
d=$(mktemp -d "<scratchpad>/purplepen.XXXX"); c=bcd20c43c15a1f7746c68fa1ea9c881228ea5aee
base="https://raw.githubusercontent.com/petergolde/PurplePen/$c"
for p in src/TestFiles/queryevent/variations.ppen src/PurplePen_Tests/PurplePen/QueryEventTests.cs \
         src/PurplePen_Tests/PurplePen/RelayVariationsTests.cs src/PurplePenCore/EventDB.cs \
         src/TestFiles/relay/doubleBranch_baseline.xml src/TestFiles/relay/threeloop.txt \
         src/TestFiles/relay/twowayfork.txt src/TestFiles/relay/relay.ppen src/TestFiles/relay/gaffle.ppen \
         src/TestFiles/relay/harper.ppen; do curl -fsSL --create-dirs -o "$d/$p" "$base/$p"; done
```

  Copy the expected strings from `QueryEventTests.cs` (around lines 2041-2110: the path ↔ code pairs and the `GetAllVariations` list) into the test as data, with file and line in a comment. Check the licence header as described above. Grep the test files for `doubleBranch` and for the `.txt` baselines to learn which `.ppen` each was made from (Task 4 and Step 2 use them).
- [ ] **Step 2: Write the failing tests:**
  - `count_follows_purple_pen`: `fork.ppen` 2; `loop.ppen` 6; inline fork-2-then-loop-3 12; `pp-examples.ppen` and `variations.ppen` Course 1: 37; inline loop of 8: 40_320; inline loop of 21: `u64::MAX` (saturated, no overflow panic in debug).
  - `letters_follow_purple_pen`: on `variations.ppen` Course 1 and on `pp-examples.ppen`, `variation_path("AEFDCI") == [2, 27, 30, 26, 25, 4, 28]`, and the `ACDEFH` pair as `QueryEventTests.cs` gives it.
  - `codes_equal_purple_pen_list`: `codes().unwrap()` of `variations.ppen` Course 1 equals the copied `GetAllVariations` list (length 37) and `count()` equals its length; `first_codes(10) == codes()[..10]`.
  - `relay_baselines_name_existing_codes`: every code in `threeloop.txt` and `twowayfork.txt` is accepted by `variation_path` on a course of that shape (the sample `.ppen` if Step 1 found one, else a hand-made fixture of the same shape), and the distinct codes number 6 and 2.
  - `loop_of_eight_counts_without_enumerating`: `codes()` is `Err(CodeError::TooMany { count: 40_320, cap: 5_000, .. })`; `first_codes(10)` is `["ABCDEFGH", "ABCDEFHG", "ABCDEGFH", …]` (the ten smallest permutations).
  - `unknown_codes_are_refused`: on `loop.ppen`, `"Z"`, `"abc"` (case), `"AB"` (loop not finished), `"ABCA"` (extra letter), `"AAB"` (repeat) are all `CodeError::Unknown`.
  - `fork_in_fork_is_refused_until_a_sample_shows_it`: `fork-in-fork.ppen` lands in `refused` with `VariationError::Unverified { .. }`, the other courses read. (Change to a letters test if Step 1 found a sample covering it.)
- [ ] **Step 3: Run, expect FAIL** (`cargo test -p freemapper-course --test variations`).
- [ ] **Step 4: Implement** `walk.rs`: the combined walk and the letters as the facts above state; count by recursion over the split tree with `saturating_add`/`saturating_mul` (m! saturating); the parse and the lazy enumeration as decided. Add the `Unverified` shape check to the validation.
- [ ] **Step 5: Run, expect PASS.** Commit `feat(course): count, letter and name course variations as Purple Pen does`.

### Task 3: Expand a code into an ordinary course

**Files:**
- Modify: `crates/freemapper-course/src/variation/mod.rs`
- Test: `tests/variations.rs`

**Interfaces:**
- Produces: `impl VariationCourse { pub fn expand(&self, code: &str) -> Result<Course<RawPoint>, CodeError>; pub fn controls(&self) -> Vec<String> }`; `pub fn variation_name(course: &str, code: &str) -> String` (`"<course> <code>"`); `pub fn share_specials<P>(specials: &mut [Special<P>], course: &str, variation: &str)`; all re-exported from `lib.rs`.

Decisions: `expand` gives `Course { id: <base id>, name: variation_name(..), family: Some(<base name>), kind, legs, stops, climb_m: <course's>, length_m: None (print measures along the path), print_scale_hint, course_obj_ratio, secondary_title }`. Stops and legs come from the walked path, with the same stop and leg construction as the plain reader (map exchange, flip, `number_text_at`, circle gaps at the course's gap key, flagging and implied marked routes). `controls()` lists every control code any variation visits, in combined-walk order, each once. `share_specials` pushes `variation` into every `CourseFilter::Only` list that names `course` and leaves `All` alone. The "flag the controls where a variation differs" goal of the spec has no consumer once sheets are ordinary courses: deferred, and core ADR 0048 says so.

- [ ] **Step 1: Write the failing tests:**
  - `expanded_course_equals_plain_course_with_its_path`: an inline body holds `Gabel` (fork) and a plain course `Gabel A` whose chain is A's path. It uses new cc ids, the same controls, the same `number-location`s, and a bend on one leg. `expand("A")` equals the plain course read by `read_ppen` in every field but `id` and `family` (`family == Some("Gabel")`).
  - `loop_expansion_visits_the_centre_each_time`: `loop.ppen` `expand("BCA")` stop codes are `[S, 41, 42, <B body>, 42, <C body>, 42, <A body>, 42, F]` (the fixture's real codes); `legs.len() == stops.len() - 1`.
  - `expand_rejects_unknown_codes`: `expand("C")` on `fork.ppen` is `CodeError::Unknown`.
  - `controls_lists_every_branch_control_once`.
  - `share_specials_adds_the_variation_where_the_course_is_named`: `Only(["Gabel"])` gains `"Gabel A"`; `Only(["Plain"])` and `All` unchanged; calling twice adds once.
  - `local_real_file`: reads the path in `FREEMAPPER_COURSE_VARIATIONS_LOCAL` when set and prints per course the name, count and first three codes or the refusal; never prints content; prints one line and passes when unset. (The spec asks the user for one real file, kept private; ask for it when this task starts.)
- [ ] **Step 2: FAIL.** **Step 3: Implement.** **Step 4: PASS.**
- [ ] **Step 5: Commit** `feat(course): expand a course variation into an ordinary course`.

### Task 4: IOF XML team table reader

**Files:**
- Create: `crates/freemapper-course/src/iof_teams.rs`; `tests/fixtures/courses/ppen/doubleBranch_baseline.xml` (unchanged sample, README row; add its `.ppen` beside it if Task 2 Step 1 found which one it is)
- Modify: `src/lib.rs` (`pub mod iof_teams; pub use iof_teams::{read_team_assignments, TeamAssignments, TeamLeg};`)
- Test: `crates/freemapper-course/tests/teams.rs` (new)

**Interfaces:**
- Produces: `#[derive(Debug, Clone, PartialEq, Default)] pub struct TeamAssignments { pub legs: Vec<TeamLeg> }`; `#[derive(Debug, Clone, PartialEq)] pub struct TeamLeg { pub team: Option<String>, pub leg: Option<u32>, pub course: String, pub family: Option<String> }`; `pub fn read_team_assignments(bytes: &[u8]) -> Result<TeamAssignments, CourseError>`; `pub const MAX_TEAM_LEGS: usize = 100_000;`

Decisions: the reader lives in core, not in print, because it needs core's XML driver, limits and namespace handling (`xml::drive`, `local`) and belongs with the IOF reader. Print only wires it in (Task 7). Root must be `CourseData`, otherwise `CourseError::Unsupported("not an IOF XML 3.0 CourseData file")`. `team` is `BibNumber`, else `TeamName`. A `TeamMemberCourseAssignment` without `CourseName` is skipped. Names are capped at `MAX_NAME_LEN`, rows at `MAX_TEAM_LEGS` (`CourseError::Limit`), and the file at `MAX_COURSE_FILE_BYTES`. Everything else in the file is ignored.

- [ ] **Step 1: Write the failing tests:** `reads_purple_pen_team_table` (the baseline: row count, and the first and last row's team, leg, course and family as the file has them, with line numbers cited; every `course` starts with `family + " "`); `team_codes_exist_in_their_course` (only if the `.ppen` was found: every code after the family prefix passes `variation_path`); `rows_without_course_name_are_skipped`; `namespaced_and_plain_elements_read_alike`; `not_course_data_is_refused`; `too_many_legs_is_a_limit_error`.
- [ ] **Step 2: FAIL.** **Step 3: Implement** with a `Handler` like `iof_xml.rs`. **Step 4: PASS.**
- [ ] **Step 5: Commit** `feat(course): read the team table of an IOF XML 3.0 export`.

### Task 5: Core docs, gates, release

**Files:** Create `docs/adr/0048-course-variations.md` (letters rule, the oracle and its licence, the covered shapes and the refusal of the rest, the caps, additive API, team reader in core, the deferred "differs" flag; update `docs/adr/README.md`); modify `docs/glossary.md` (rows: variation course / Variantenbahn, variation code / Variantencode, team table / Staffelzuordnung, with their identifiers; the `Gabelung` row says `.ppen` variation courses are now read), `CHANGELOG.md`, `CHANGELOG.en.md` ("Unreleased", crate `freemapper-course`, additions only), the reader's module doc, `docs/tests.json`.

- [ ] **Step 1:** Write the texts; run `unslop` and `humanizer` over ADR, changelogs and public doc comments longer than a sentence.
- [ ] **Step 2:** Core gates green: `cargo fmt`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features`, `scripts/check.sh`, `scripts/check.sh doc`, `scripts/check.sh tests --fix` (commit what it changes).
- [ ] **Step 3:** Whole-branch review, fix wave, merge `--no-ff` into core `main`, gates again, push `main` to both remotes, CI green on GitHub.
- [ ] **Step 4:** Release per core CLAUDE.md: next minor version (`v0.36.0` unless `git tag` shows a newer one), `cargo update -w`, date both changelog sections, annotated tag, push tag to both remotes. Tell the courseplan session the new version (additive change, nothing to do for them). Remove the worktree after `cargo clean`.

---

## Print phase (this repository, worktree `.worktrees/feat/course-variations`)

### Task 6: Tag bump and the project keys

**Files:**
- Modify: `Cargo.toml` (every freemapper-core git dependency to the new tag), `Cargo.lock`; `crates/freemapper-print/src/project.rs` (`Assignment`, `Sources`, validation near `project.rs:1105`, every `Assignment {` and `Sources {` literal); `crates/freemapper-print/src/project/edit.rs` (`assignment_keys` at `edit.rs:771`)
- Create: `crates/freemapper-print/tests/fixtures/courses/luebeck-variations.ppen` (hand-made on `tests/fixtures/maps/luebeck.omap`: the controls of `luebeck-sheets.ppen`, plain `Kurz`, `Gabel` with a 2-way fork, `Schleife` with a 3-way loop), `luebeck-variations-path.ppen` (plain course `Gabel A` with exactly `Gabel`'s A path, same number locations and bends), `luebeck-variations-clash.ppen` (`luebeck-variations.ppen` plus a plain course `Gabel A` with fewer controls than path A), `luebeck-teams.xml` (hand-made team table: `Gabel A`, `Gabel B`, `Schleife ABC`, the unknown code `Gabel C`, the unknown family `Staffel`); rows in `tests/fixtures/courses/README.md`
- Test: `crates/freemapper-print/src/project.rs` tests, `project/edit.rs` tests

**Interfaces:**
- Produces: `Assignment.variations: Vec<String>` with `#[serde(default, skip_serializing_if = "Vec::is_empty")]`; `Sources.assignments: Option<PathBuf>` with `#[serde(default, skip_serializing_if = "Option::is_none")]` (path of the team table relative to the project file, read at every `check` and `export`); `Sources::new` sets it `None`.

Decisions: project load does not check codes (it does not read the course file). Duplicates are harmless and deduplicated later. `sources.assignments` must not be empty (same message as `sources.courses`).

- [ ] **Step 1: Bump the tag alone** and run the gates; commit `build(deps): pin freemapper-core <tag>`. Then export every example project (`examples/*/freemapper-print.toml`) and the fixture projects of `crates/freemapper-print-cli/tests` with this commit's build into the scratchpad (`baseline/`). Task 8 compares against these files.
- [ ] **Step 2: Write the failing tests:** `variations_key_reads_and_round_trips` (row with `variations = ["B", "A"]` reads in order); `assignment_without_variations_writes_as_before` (a project without the key writes byte for byte as before); `assign_mask_keeps_variations_on_the_row` (edit through `set_assignment` keeps the key and its comments); `sources_assignments_reads_and_empty_is_refused`.
- [ ] **Step 3: FAIL. Step 4: Implement. Step 5: PASS.**
- [ ] **Step 6: Commit** `feat(project): variations on assignment rows and the team table source`.

### Task 7: Choose and expand in the course loader

**Files:**
- Create: `crates/freemapper-print/src/variations.rs` (choice, notes, selection; `pub mod variations;` in `lib.rs`)
- Modify: `crates/freemapper-print/src/courses.rs` (`load_courses` at `courses.rs:145` split into read and fit; `LoadedCourses` fields; `stale_entries`, `mask_notes`; `CourseNote::Variations` filtered for courses with a variation note); `crates/freemapper-print-cli/src/ops/init.rs` (`plan_courses` at `init.rs:438` and the stale check of `update`)
- Test: `crates/freemapper-print/tests/variations.rs` (new, on the Task 6 fixtures), `ops/init.rs` tests

**Interfaces:**
- Consumes: `read_ppen_with_variations`, `Variations`, `VariationCourse::{count, first_codes, codes, variation_path, expand, controls}`, `variation_name`, `share_specials`, `read_team_assignments`, `TeamAssignments`, `CodeError` (Tasks 1-4).
- Produces in `variations.rs`:
  - `pub const MAX_CHOSEN_VARIATIONS: usize = 500; pub const LISTED_CODES: usize = 50; pub const FIRST_CODES: usize = 10;`
  - `#[derive(Debug, Clone, PartialEq, Serialize)] pub struct CourseVariations { pub course: String, pub count: u64, pub first_codes: Vec<String>, pub chosen: Vec<String>, #[serde(skip)] pub controls: Vec<String>, #[serde(skip)] pub print_scale_hint: Option<u32> }`
  - `#[derive(Debug, Clone, PartialEq)] pub enum VariationNote { Unchosen { course: String, count: u64, codes: Vec<String> }, Unreadable { course: String, reason: String }, Unknown { course: String, code: String, valid: Vec<String> }, TooMany { course: String, chosen: usize, max: usize }, AssignmentsUnmatched { course: String, codes: Vec<String> }, FamilyUnknown { family: String }, NameTaken { course: String, name: String }, ControlNotVisited { course: String, control: String } }` with `pub fn is_error(&self) -> bool` (`Unknown`, `TooMany`, `NameTaken`), `pub fn is_info(&self) -> bool` (`FamilyUnknown`, `ControlNotVisited`), `pub fn course(&self) -> Option<&str>`.
  - `#[derive(Debug, Clone, Default, PartialEq)] pub struct VariantRequest { pub replace: Vec<(String, Vec<String>)>, pub add: Vec<(String, Vec<String>)> }`
  - `#[derive(Debug, Clone, PartialEq)] pub struct Selection { pub names: Vec<String>, pub request: VariantRequest }`
  - `#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)] pub enum SelectionError { VariantNeedsOneCourse, VariantOnPlainCourse { course: String }, UnknownVariant { course: String, code: String, valid: Vec<String> }, TooManyVariants { course: String, given: usize, max: usize } }`
  - `pub fn resolve_selection(file: &CourseFile, courses: &[String], variants: &[String]) -> Result<Selection, SelectionError>`
- Produces in `courses.rs`:
  - `pub struct CourseFile { pub file: String, pub raw: RawEvent, pub variations: Variations, pub teams: Option<TeamAssignments> }`
  - `pub fn read_course_file(project: &LoadedProject) -> Result<Option<CourseFile>, CourseLoadError>`
  - `pub fn fit_course_file(project: &LoadedProject, map: &MapDocument, file: CourseFile, request: &VariantRequest) -> Result<LoadedCourses, CourseLoadError>`
  - `load_courses(project, map)` keeps its signature (read, then fit with `VariantRequest::default()`).
  - `LoadedCourses` gains `pub variations: Vec<CourseVariations>` (course order) and `pub variation_notes: Vec<VariationNote>`; `impl LoadedCourses { pub fn settings_name<'a>(&'a self, course: &'a str) -> &'a str }` (the base name for a printed variation, else `course`).
  - `CourseLoadError::Teams { file: String, source: CourseError }`; `Io`, `NotAFile` and `TooLarge` name the team file when it is the one that fails.

Choice per variation course, in course order:
1. `request.replace` names it: those codes only.
2. Otherwise the project row's `variations`, then the team table's codes of that family in row order, then `request.add`; deduplicated, first wins.
3. Project codes the course lacks: one `Unknown` per code with `valid = first_codes(FIRST_CODES)`. They are not expanded; the course's valid codes still are.
4. Team codes it lacks: one `AssignmentsUnmatched` per course listing them. A team family that is no variation course of the `.ppen`, including a plain course name: one `FamilyUnknown` per family. A team row without family is matched against `<course> <code>` of the variation courses, the longest course name first.
5. More than `MAX_CHOSEN_VARIATIONS` after the union: `TooMany`, nothing of that course expanded.
6. Nothing left: `Unchosen { count, codes }`, with `codes` = `codes()` when `count <= LISTED_CODES`, else empty.
7. Each chosen code: `expand`, insert into `raw.courses` at the course's `index` (shifted by earlier inserts) in chosen order, `share_specials`. Each expansion pays its points from `MAX_TOTAL_POINTS` minus the points already in the raw event; overrun is `CourseLoadError::Read` with `CourseError::Limit`. A name that a plain course already has: `NameTaken`, not inserted.
8. After the fit: a course-scoped number correction of the base whose control the variation does not visit gives one `ControlNotVisited { course: <variation name>, control }`.
9. Refused courses: `Unreadable { course, reason: error.to_string() }`. `CourseNote::Variations(name)` is dropped from `notes` for every course with a variation note or a printed variation.

`init` and `init --update` give each variation course an assignment row like a plain course: base name, layout by its `print_scale_hint`, no `variations` key. `init --update` does not report a variation course's row as `StaleEntry::NoCourse`.

Stale data: an assignment, description placement or correction naming a variation course (readable or refused) is not stale. A course-scoped correction is stale only when no control in `controls` matches. `mask_notes` look rows up by `settings_name` and give one `WhiteOutByNumber` per base course, not one per variation.

`resolve_selection`: `variants` non-empty needs exactly one name in `courses` (`VariantNeedsOneCourse`) and that name must be a variation course (`VariantOnPlainCourse`); each code must exist (`UnknownVariant`, `valid = first_codes(FIRST_CODES)`); more than 500 is `TooManyVariants`. The result: `replace = [(course, codes)]`, `names` = the variation names in given order. Without `variants`, each name is handled in this order. A plain course with that name keeps it. A variation course name stays as given (Task 8 expands it to its chosen variations). A name that is `<course> <code>` for a variation course, longest course first, adds `code` to `add` after `variation_path` checks it (`UnknownVariant` otherwise) and stays as given. Anything else stays as given, and `select_courses` reports it as unknown.

- [ ] **Step 1: Write the failing tests** (`tests/variations.rs`):
  - `unchosen_course_is_left_out_with_count_and_codes`: no rows, no teams → `Unchosen { course: "Schleife", count: 6, codes: ["ABC","ACB","BAC","BCA","CAB","CBA"] }`, no `Schleife*` course in the event, no `CourseNote::Variations("Schleife")` in `notes`.
  - `big_loop_unchosen_lists_no_codes_but_first_codes`: inline project on a body with a loop of 8: `count == 40_320`, `codes` empty, `variations[0].first_codes.len() == 10`, and the load completes (no enumeration).
  - `project_choice_expands_in_order_at_the_course_position`: `variations = ["B", "A"]` on `Gabel` → event course names `[…, "Gabel B", "Gabel A", …]` where `Gabel` sat; `family == Some("Gabel")`; `settings_name("Gabel B") == "Gabel"`; `settings_name("Kurz") == "Kurz"`.
  - `specials_of_the_course_apply_to_its_variations`: a special `Only(["Gabel"])` in the fixture applies to `Gabel A` after the load.
  - `team_table_unites_with_the_project_choice`: project `["A"]` plus `luebeck-teams.xml` → `chosen == ["A", "B"]` for `Gabel`, `["ABC"]` for `Schleife`; `AssignmentsUnmatched { course: "Gabel", codes: ["C"] }` (warning); `FamilyUnknown { family: "Staffel" }` (info).
  - `unknown_project_code_is_an_error_listing_valid_codes`: `["A", "a"]` → `Unknown { code: "a", valid: ["A", "B"] }` with `is_error()`, and `Gabel A` is still expanded.
  - `more_than_500_chosen_is_too_many`.
  - `replace_overrides_project_and_teams` and `add_extends_the_choice`.
  - `plain_course_named_like_a_variation_wins_and_the_clash_is_an_error`: `luebeck-variations-clash.ppen`; choosing `A` gives `NameTaken`, exactly one course `Gabel A` in the event.
  - `stale_entries_know_variation_courses`: an assignment for `Gabel` is not stale; a `Gabel` correction for a control on one branch is not stale; one for a control on no branch is.
  - `control_not_visited_is_info`.
  - `resolve_selection_*`: `shorthand_adds_the_code`, `base_name_stays`, `plain_name_wins_over_shorthand`, `variant_needs_exactly_one_course`, `variant_on_plain_course`, `unknown_variant_lists_valid_codes` (also for wrong case), `too_many_variants`.
  - In `ops/init.rs`: `init_adds_rows_for_variation_courses` (`luebeck-variations.ppen`: rows for `Kurz`, `Gabel`, `Schleife`); `init_update_does_not_call_variation_courses_stale`.
- [ ] **Step 2: FAIL. Step 3: Implement. Step 4: PASS** (with the full `cargo test`: all existing course and sheet tests green unchanged).
- [ ] **Step 5: Commit** `feat(courses): choose and expand course variations when loading`.

### Task 8: Sheets, selection and files

**Files:**
- Modify: the read sites that key project rows by course name use `courses.settings_name(&course.name)`: `export.rs:320`, `sheet/course_sheet.rs:279` and `:462`, `sheet/description_back.rs`, `numbers.rs:155` and `:188-189` (`changed_bases` takes the names as a parameter), and the `description_placement` lookups. Find them all with `grep -rn "layout_for(\|mask_for(\|description_placement(\|n.course.as_deref() == \|&c.name == course" crates/freemapper-print/src`. In `export.rs`, `select_courses` gets its new error type. `sheet/mod.rs`: `SheetNote::Variation(VariationNote)`, `is_info`, a new `pub fn is_error(&self) -> bool`. `sheet/course_sheet.rs`: `course_event_notes` chains `variation_notes`.
- Test: `crates/freemapper-print/tests/variations.rs`, `crates/freemapper-print/src/export.rs` tests

**Interfaces:**
- Consumes: `LoadedCourses::settings_name`, `LoadedCourses::{variations, variation_notes}`, `VariationNote::{is_error, is_info}` (Task 7).
- Produces: `#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)] pub enum SelectError { #[error(transparent)] Unknown(UnknownCourse), #[error("course {course} has {count} variations and none is chosen")] NothingChosen { course: String, count: u64, first_codes: Vec<String> } }`; `pub fn select_courses<'a>(courses: &'a LoadedCourses, names: &[String]) -> Result<Vec<&'a Course<MapCoord>>, SelectError>`. A variation course name selects its chosen variations in chosen order; with none chosen, `NothingChosen`. `UnknownCourse.known` lists event courses and variation course names.

- [ ] **Step 1: Write the failing tests:**
  - `variation_sheet_pdf_equals_plain_course_with_its_path`: a project on `luebeck-variations.ppen` with `variations = ["A"]` for `Gabel`, and one on `luebeck-variations-path.ppen`, otherwise equal. `course_sheet_pdf` of `Gabel A` from both are byte-equal (same name, title, description rows, numbers, legs).
  - `plain_courses_render_the_same_through_the_variation_loader`: for the example projects with a `.ppen`, the PDF of every course through `load_courses` equals the PDF through a `LoadedCourses` built from `read_ppen` + `fit` with empty `variations` (the pre-change path, built in the test).
  - `variation_sheet_takes_the_base_rows`: rows for `Gabel` (layout `a3-…`, a mask, a fixed description placement, a sheet correction for a control on path A) → the `Gabel A` report has that layout, `mask_ids`, `description.rect` and number placement; no `default_layout` note.
  - `variation_files_and_title`: `course_pdf_paths` contains `Gabel B.pdf` and `Gabel A.pdf`; `placeholders::fill("{course}", …)` for the expanded course gives `Gabel A`.
  - `variations_differing_only_in_case_get_distinct_files`: two expanded names `X Ab`, `X AB` (inline body with more than 26 letters, or a `LoadedCourses` built by hand) give two different paths whose lowercase forms differ.
  - `select_base_name_gives_chosen_variations_in_order` (`["Gabel"]` → `Gabel B`, `Gabel A`), `select_unchosen_base_is_nothing_chosen`, `single_file_pages_follow_the_chosen_order`.
  - `variation_notes_have_their_severity`: `SheetNote::Variation(Unknown{..}).is_error()`, `FamilyUnknown` is info, `Unchosen` is a warning.
- [ ] **Step 2: FAIL. Step 3: Implement. Step 4: PASS.**
- [ ] **Step 5: Verify byte identity against the baseline:** export the same projects as in Task 6 Step 1 with this build and `cmp` every PDF with `baseline/`. Expected: no difference. Delete the baseline.
- [ ] **Step 6: Commit** `feat(sheet): print course variations as course sheets`.

### Task 9: Command line, notes and texts

**Files:**
- Modify: `crates/freemapper-print-cli/src/main.rs` (`ExportArgs` at `main.rs:154`: `#[arg(long = "variant", value_name = "CODE", requires = "course")] variant: Vec<String>`; `op_error` at `main.rs:514`; `sheet_note_line` at `main.rs:2193` with a new `variation_note_line`; `check` at `main.rs:1814` prints one line per variation course; help texts), `ops/mod.rs` (`read_courses_with`), `ops/error.rs` (variants), `ops/export.rs` (`ExportArgs.variants`, selection, stop on error notes), `ops/check.rs` (`CheckResult.variations`), `ops/note.rs` (`sheet_note_kind` and `severity` for `SheetNote::Variation`), the write ops `ops/numbers.rs`, `ops/descriptions.rs`, `ops/masks.rs` (`--assign`), `ops/edit.rs` and `editor/server.rs` (course name through `settings_name` before writing), `i18n/{de,en}/freemapper-print.ftl`
- Test: `crates/freemapper-print-cli/tests/project_cli.rs`, unit tests in `ops/note.rs`, `ops/export.rs`, `ops/check.rs`, `main.rs`

**Interfaces:**
- Consumes: `read_course_file`, `fit_course_file`, `resolve_selection`, `Selection`, `SelectionError`, `SelectError`, `CourseVariations`, `VariationNote` (Tasks 7, 8).
- Produces: `pub fn read_courses_with(loaded: &LoadedProject, map: &MapDocument, courses: &[String], variants: &[String]) -> Result<Option<(LoadedCourses, Vec<String>)>, OpError>` (the loaded courses and the names to select); `OpError::Selection(SelectionError)` and `OpError::NothingChosen { course: String, count: u64, first_codes: Vec<String> }` (both `UsageError`, exit 2); `OpError::VariationChoice(Vec<VariationNote>)` (exit 1, worded with the notes' texts); `ExportArgs.variants: Vec<String>`; `CheckResult.variations: Vec<CourseVariations>`.

Texts (ftl keys, de and en, each through `unslop` and `humanizer`): `note-course-variations` (rewritten: count, the codes when given, how to choose: `variations` on the course's assignment row, `--variant`, or a team table), `note-course-variations-many` (count only; a select on `$saturated` for `u64::MAX`), `note-course-variations-unreadable`, `note-variation-unknown`, `note-variation-too-many`, `note-variation-assignments-unmatched`, `note-variation-family-unknown`, `note-variation-name-taken`, `note-variation-control-not-visited`, `check-variations` (`<course>: <count> variations; printed: …; first codes: …`), `help-variant`, `help-course` (mentions `"<course> <code>"`), `export-after-exit-codes` (2 also for an unknown variation code), `error-variant-needs-one-course`, `error-variant-plain-course`, `error-variant-unknown`, `error-variant-too-many`, `error-nothing-chosen`, `error-variation-choice`. Codes in a message are joined with `, `, at most `FIRST_CODES` for valid lists and `LISTED_CODES` in the unchosen note.

- [ ] **Step 1: Write the failing tests:**
  - `export_variant_writes_one_pdf_per_code`: `export p --course Gabel --variant B --variant A` writes `Gabel B.pdf` and `Gabel A.pdf` only, exit 0.
  - `export_course_shorthand_writes_that_variation`: `--course "Schleife CAB"` with no project choice writes `Schleife CAB.pdf`.
  - `export_plain_name_wins_over_shorthand`: on `luebeck-variations-clash.ppen` with no choice for `Gabel`, `--course "Gabel A"` exits 0 and writes `Gabel A.pdf` from the plain course (its stops are the plain course's, not path A's); with `variations = ["A"]` on `Gabel`, `export` exits 1 naming `variation_name_taken`.
  - `export_variant_without_exactly_one_course_exits_2` and `export_variant_on_plain_course_exits_2`.
  - `export_unknown_variant_exits_2_and_lists_codes` (en and de; `--variant abc` lists `ABC` among the valid codes).
  - `export_stops_on_an_unknown_project_code`: exit 1, no PDF written, the message names the course, the code and valid codes.
  - `export_base_without_choice_exits_2_naming_the_count`.
  - `check_shows_counts_first_codes_and_unchosen_note`: `check` without a choice prints the `course_variations` note with `6` and the six codes, and a `check-variations` line; exit 1.
  - `stale_team_table_warns_and_export_goes_on`: with `luebeck-teams.xml`, `check` exits 1 naming `Gabel C`, and `export` exits 0 and writes `Gabel A.pdf`, `Gabel B.pdf`, `Schleife ABC.pdf`.
  - `numbers_accept_on_a_variation_writes_the_base_row` and `descriptions_set_on_a_variation_writes_the_base_row`: the project file afterwards has `course = "Gabel"`.
  - `check_json_has_variations_and_note_kinds`: `check --json` has `variations[0].course`, `count`, `first_codes`, `chosen`, and note kinds `course_variations`, `variation_unknown` with severity `error`; `version` stays 1.
  - In `ops/note.rs`: every `VariationNote` maps to its stable kind and severity (table test like `description_notes_have_their_kind_course_and_severity`).
- [ ] **Step 2: FAIL. Step 3: Implement. Step 4: PASS.**
- [ ] **Step 5: Commit** `feat(cli): choose course variations with --variant and --course`.

### Task 10: MCP

**Files:** Modify `crates/freemapper-print-cli/src/mcp.rs` (`ExportIn` at `mcp.rs:565`: `#[serde(default)] variants: Vec<String>`; `export_project` passes it to `ExportArgs.variants`; `CoursesOut` and `courses_out` at `mcp.rs:681`: `variation_courses: Vec<CourseVariations>` and `more_variation_courses: usize` capped at `MAX_ENTRIES`; tool descriptions of `export_project`, `list_courses`, `check_project`), `crates/freemapper-print-cli/src/ops/project.rs` (`ProjectInfo.variation_courses`), `crates/freemapper-print-cli/src/report.rs` if the check result is reshaped there. Test: `mcp.rs` tests, `crates/freemapper-print-cli/tests/mcp_cli.rs`.

**Interfaces:**
- Consumes: `ExportArgs.variants`, `CheckResult.variations`, `CourseVariations` (Task 9).
- Produces: MCP `export_project` takes `variants`; `list_courses` and `project_info` return `variation_courses` (`course`, `count`, `first_codes`, `chosen`); `check_project` returns `variations`.

- [ ] **Step 1: Write the failing tests:** `export_project_variants_writes_what_the_cli_writes` (same files and bytes as the Task 9 CLI test); `export_project_variants_refused_like_the_cli` (needs one course, unknown code: tool error with the CLI's sentence); `list_courses_has_variation_courses` (`Schleife`, count 6, ten or fewer first codes, chosen empty); `check_project_has_variations_and_error_notes`.
- [ ] **Step 2: FAIL. Step 3: Implement**; tool descriptions through `unslop` and `humanizer`. **Step 4: PASS.**
- [ ] **Step 5: Commit** `feat(mcp): variants for export_project, variation courses in list_courses`.

### Task 11: Documentation, ADR, finish

**Files:** Create `docs/adr/0086-course-variations.md` (context; decisions: core reader and oracle, settings keyed by the base course, `settings_name`, selection rules (`--variant` with exactly one `--course`, shorthand, plain name wins), union and override, caps, error/warning/info per note, the three builder note codes, `length_m` measured along the path, `init` rows for variation courses, team reader in core; every `Ruling:` from the SDD ledger; consequences) and update `docs/adr/README.md`. Modify `docs/glossary.md` (variation course / Variantenbahn, variation code / Variantencode, team table / Staffelzuordnung; update the `Gabelung`, `Zuordnung` and `Bahnhinweis` rows), `docs/manual/de.md` and `docs/manual/en.md` (new section "Forks and loops" in chapter 8 with the three ways to choose, the names of files and titles, base rows applying to every variation, the team table; the note kinds list and the "left out" paragraph in "Results for programs: `--json`"; chapter 10 notes; chapter 3 tool list), `AGENTS.md` (drop the "left out with a note" bullet, add how to choose, `--variant`, `variants`, `variation_courses`, `[sources] assignments`; command and tool tables), `README.md`, `README.en.md` (what works), `CHANGELOG.md`, `CHANGELOG.en.md` ("Unveröffentlicht"/"Unreleased", issue #22), the spec's status line (Accepted → Implemented), `docs/tests.json`.

- [ ] **Step 1:** Write the texts, then run `unslop` and `humanizer` over every user-facing part.
- [ ] **Step 2:** `scripts/check.sh`, `scripts/check.sh doc`, `scripts/check.sh tests --fix`, `scripts/badges.sh`, `scripts/e2e.sh` (the editor server writes base rows now); commit what they change.
- [ ] **Step 3:** Commit `docs(adr): course variations` (and `docs(manual): …` as its own commit if large).
- [ ] **Step 4:** Final whole-branch review on the most capable model, one fix wave (Minor findings included), merge `--no-ff` into `main`, gates again on `main`, README check, push both remotes, watch CI on GitHub, remove worktree and branch, `cargo clean`, delete scratchpad builds. Release at own judgement after green CI; close issue #22 with the release.

## Self-review notes

- Spec coverage: reader and model (Tasks 1-3), oracle (Task 2, 4), caps (Global Constraints, Tasks 2, 7, 9), choice from project, command line, MCP, team table (Tasks 6, 7, 9, 10), unchosen note with count and codes (Task 7, 9), `check` drawing chosen variations (Task 8, 9), unknown code error (Tasks 7, 9), names, titles, single file (Task 8), base-course settings and the not-visited info (Tasks 7, 8), bad structure as a note (Task 1, 7), plain courses byte-identical (Task 8), core release (Task 5). Deferred with a reason: the spec's "flag the controls where a variation differs" (no consumer; core ADR 0048).
- Not in scope, as the spec says: Purple Pen's relay assignment, "all variations" without a choice, `patch` of variation courses, variations in IOF XML courses. `masks window --course` takes a printed variation's full name (it is an event course); `--assign` then writes the base row (Task 9).
