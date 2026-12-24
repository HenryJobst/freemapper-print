# Placeholders in Purple Pen texts: plan

**Goal:** Course sheets fill the `$(...)` placeholders of Purple Pen's text objects.

**Architecture:** A new module `sheet/course_texts.rs` turns the event into one with filled texts for one course;
`render_course_sheet` hands that event to the overprint only.

**Spec:** [design](../specs/2026-12-24-text-placeholders-design.md)

## Global constraints
- No core change. A course file without `$(` in its texts: PDFs byte-identical to `main`.
- At most 100,000 bytes inserted per sheet; at most 50 names in one note.

## Review focus
- A value that itself contains `$(CourseName)`: printed as it is.
- `$(`, `$()`, `$(a b)`, `$(coursename)` and a name of 41 characters: no panic, text kept.
- Text objects of another course: neither filled nor reported.
- A file full of placeholders: bounded memory and time.
- Two printed variations of a course: each sheet has its own code.

## Task 1: Filling
**Files:** create `crates/freemapper-print/src/sheet/course_texts.rs`; modify `sheet/mod.rs`, `sheet/course_sheet.rs`.

**Produces:** `CourseTextValues`, `fill_course_texts(&FittedEvent, &str, &CourseTextValues) -> (Cow<FittedEvent>,
Vec<SheetNote>)`, `SheetNote::CourseTextPlaceholder { course, problem, names }`, `PlaceholderProblem { Unknown, NoValue,
Relay }`. Only `Unknown` is a warning.

- [ ] Failing tests for every row of the design's table, the review focus and a drawn sheet; then the code.

## Task 2: Messages and documents
**Files:** `ops/note.rs`, `notes.rs`, both `.ftl`, `src/tests.rs`, `tests/variations.rs`, ADR 0098, glossary, manuals,
AGENTS.md, changelogs, roadmap.

**Produces:** the kinds `course_text_placeholder_unknown`, `course_text_value_unknown`, `course_text_relay`.

- [ ] Failing tests, then the code and the documents; full gates; byte comparison with `main`.
