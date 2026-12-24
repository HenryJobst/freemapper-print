# Control description, complete: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox syntax.

**Goal:** The description box prints text lines, key, text column and several columns.

**Architecture:** The core reads the texts and builds the sentences (grammar of Purple Pen's `Textifier`). Print turns
them into rows and draws the rows in one to four columns.

**Tech Stack:** Rust 2024, freemapper-core (`freemapper-course`), freemapper-print.

**Spec:** [design](../specs/2026-12-24-description-content-design.md)

## Global constraints
- Without such data in the file and without the new keys: PDFs byte-identical to `main` before this branch.
- `columns` 1 to 4; gap 0.6 cells; text column 5 cells; em sizes 0.40 (text), 0.52 (key), 0.50 bold (text line).
- Present public signatures and structs of the core stay. No `[patch]` on `main`; core is tagged after green CI.

## Review focus
- The same control visited twice with a line at one visit: the line prints once, at that visit (Tasks 1, 3).
- A variation shows only the lines of its own branch (Tasks 1, 3).
- A text of 10,000 characters, one word wider than the cell, an empty text and `||`: no panic, no endless loop (Task 3).
- A placeholder such as `{0}`, `{7}` or `{` in an own symbol text: printed as text, no panic (Task 2).
- More columns than rows: no empty column, no division by zero (Task 3).

## Task 1: Core reads the texts (branch `feat/description-text`)
**Files:** `crates/freemapper-course/src/ppen/mod.rs`, `variation.rs`, new `description_texts.rs`.

**Produces:**
- `enum DescriptionKind { Symbols, Text, SymbolsAndText }`, default `Symbols`
- `struct DescriptionTexts { kinds: BTreeMap<String, DescriptionKind>, symbols: Vec<CustomSymbol>, controls:
  BTreeMap<String, ControlTexts>, visits: BTreeMap<i64, StopExtras>, stops: BTreeMap<String, Vec<i64>> }`, keyed by
  course name, control code and course-control id; `struct ControlTexts { description, before, after: Option<String> }`
- `read_ppen_descriptions(bytes: &[u8]) -> Result<DescriptionTexts, CourseError>`
- `VariationCourse::visit_ids(&self, code: &str) -> Result<Vec<i64>, VariationError>`, one id per stop of `expand`

- [ ] Failing tests: `sheet-texts`-like fixture gives kinds, lines and texts; a control visited twice keeps its lines
  apart; `visit_ids` has the length and order of the stops of `expand` for a fork and a loop; a text over the limit is
  an error that names it.
- [ ] Implement, run the crate's tests, commit.

## Task 2: Core builds the sentences
**Files:** `description_symbols/db.rs` (all texts with gender, case, plural; `size-is-depth`), new
`description_symbols/textify.rs`.

**Produces:**
- `control_text(kind: ControlKind, description: &Description, own: Option<&str>, symbols: &[CustomSymbol], lang:
  TextLang) -> String`
- `directive_text(symbol_id: &str, distance: &str, lang: TextLang) -> Option<String>`
- `custom_symbol_text(symbols: &[CustomSymbol], id: &str, lang: TextLang) -> Option<&str>`

- [ ] Failing tests with the English cases of Purple Pen's `TextifierTests.cs`, German cases for gender, plural,
  crossing, between and sizes, and the placeholder cases of the review focus.
- [ ] Implement; ADR 0065; changelogs; fmt, clippy, tests, `scripts/check.sh`; merge, push, CI, tag v0.53.0.

## Task 3: Print lays out and draws
**Files:** `describe/mod.rs` (split into `rows.rs`, `draw.rs`), `courses.rs`, `project.rs`, `project/edit.rs`,
`sheet/course_sheet.rs`.

**Produces:** `Row::Text { text, group }`, `Row::Key { symbol, text }`, a sentence per control and instruction row;
`struct BoxShape { content: DescriptionKind, columns: u8 }`; keys `content` and `columns`.

- [ ] Failing tests: order of lines around a control; key only without texts; widths 8, 13 and 16.6 cells; rows 7 in 3
  columns are 3, 2, 2; each column closes with a thick line; the row's `columns` beats the element's; bad keys name
  file, line and key; the review focus cases.
- [ ] Implement, compare the 31 example PDFs byte by byte, commit.

## Task 4: Commands, notes, documents
**Files:** CLI `descriptions set --columns`, MCP `set_description_placement` and `set_element`, note kinds
`description_texts_unread` (warning) and `description_text_language` (info), texts DE/EN, ADR 0097, glossary, manuals,
READMEs, AGENTS.md, changelogs, roadmap, issue text.

- [ ] Failing tests for the command, the tools and both notes in `check --json`; implement.
- [ ] Look at a sheet of each content and one with two columns.
- [ ] Independent review of both branches; fix findings; all checks; pin v0.53.0; merge; push; CI; tell courseplan.
