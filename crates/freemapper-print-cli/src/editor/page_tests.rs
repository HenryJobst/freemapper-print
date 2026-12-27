// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tests of the editor page: its words in both catalogs and its assets against the suite rules.

use std::collections::BTreeSet;

use freemapper_print::web::{check_page_rules, suite_assets};

use crate::text::TEXTS;

const INDEX: &str = include_str!("web/index.html");
const APP_JS: &str = include_str!("web/app.js");
const SHEET_JS: &str = include_str!("web/sheet.js");
const FORMS_JS: &str = include_str!("web/forms.js");
const MASKS_JS: &str = include_str!("web/masks.js");
const NUMBERS_JS: &str = include_str!("web/numbers.js");
const KEYS_JS: &str = include_str!("web/keys.js");
const NOTES_JS: &str = include_str!("web/notes.js");
const START_JS: &str = include_str!("web/start.js");
const EXPORTER_JS: &str = include_str!("web/exporter.js");
const APP_CSS: &str = include_str!("web/app.css");

/// Size limit of the page's own assets plus the suite assets (core ADR 0030).
const BUDGET: usize = 300 * 1024;

fn family(code: &str) -> BTreeSet<String> {
    TEXTS
        .message_ids(code)
        .into_iter()
        .filter(|id| id.starts_with("editor-") || id.starts_with("suite-"))
        .collect()
}

#[test]
fn both_catalogs_have_the_same_page_messages() {
    let (en, de) = (family("en"), family("de"));
    assert!(en.contains("suite-banner-dismiss"));
    assert!(en.iter().filter(|id| id.starts_with("editor-")).count() > 10);
    assert_eq!(en, de);
}

#[test]
fn every_text_the_page_names_exists() {
    let known = family("en");
    let mut named: BTreeSet<String> = BTreeSet::new();
    for attribute in ["data-text", "data-label", "data-title", "data-placeholder"] {
        let needle = format!("{attribute}=\"");
        for (at, _) in INDEX.match_indices(&needle) {
            let rest = &INDEX[at + needle.len()..];
            let id = &rest[..rest.find('"').unwrap()];
            named.insert(id.to_owned());
        }
    }
    for source in [
        INDEX,
        APP_JS,
        SHEET_JS,
        FORMS_JS,
        MASKS_JS,
        NUMBERS_JS,
        EXPORTER_JS,
        KEYS_JS,
        START_JS,
    ] {
        for (at, _) in source.match_indices("\"editor-") {
            let rest = &source[at + 1..];
            named.insert(rest[..rest.find('"').unwrap()].to_owned());
        }
    }
    assert!(named.contains("editor-page-title"));
    // A count text (`tn`) is named by its stem; its forms end in -one and -other.
    let missing: Vec<_> = named
        .difference(&known)
        .filter(|id| {
            !(known.contains(&format!("{id}-one")) && known.contains(&format!("{id}-other")))
        })
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn the_page_and_the_suite_assets_keep_the_suite_rules() {
    let suite = suite_assets();
    let mut files: Vec<(&str, &[u8])> = suite
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();
    files.extend([
        ("index.html", INDEX.as_bytes()),
        ("app.js", APP_JS.as_bytes()),
        ("sheet.js", SHEET_JS.as_bytes()),
        ("forms.js", FORMS_JS.as_bytes()),
        ("masks.js", MASKS_JS.as_bytes()),
        ("numbers.js", NUMBERS_JS.as_bytes()),
        ("exporter.js", EXPORTER_JS.as_bytes()),
        ("notes.js", NOTES_JS.as_bytes()),
        ("keys.js", KEYS_JS.as_bytes()),
        ("start.js", START_JS.as_bytes()),
        ("app.css", APP_CSS.as_bytes()),
    ]);
    if let Err(problems) = check_page_rules(&files, BUDGET) {
        panic!("{problems:#?}");
    }
}

#[test]
fn the_page_names_the_class_names_and_ids_of_the_suite_frame() {
    for needle in [
        "class=\"frame signage\"",
        "suite/suite-signage.css",
        "class=\"menubar\"",
        "class=\"menu\"",
        "class=\"toolbar\"",
        "class=\"status\"",
        "id=\"status-message\"",
        "id=\"banner\"",
        "id=\"notices\" aria-live=",
        "<title data-text=\"editor-page-title\">",
    ] {
        assert!(INDEX.contains(needle), "{needle}");
    }
}

#[test]
fn the_page_knows_a_text_for_every_element_kind() {
    use freemapper_print::project::ElementKind::*;
    for kind in [
        TitleBlock,
        Text,
        Logo,
        ScaleCheckBar,
        CreditLine,
        CopyrightLine,
        ControlDescriptions,
    ] {
        let name = super::preview::kind_name(kind);
        assert!(
            APP_JS.contains(&format!("  {name}: \"editor-kind-")),
            "{name}"
        );
    }
    assert!(APP_JS.contains("footer: \"editor-kind-footer\""));
}

#[test]
fn the_page_turns_the_renderers_blend_style_into_a_class() {
    assert!(
        SHEET_JS.contains(
            r#"replaceAll(' style="mix-blend-mode:multiply"', ' class="blend-multiply"')"#
        )
    );
    assert!(!SHEET_JS.contains("moveStyles"));
    assert!(APP_CSS.contains(".blend-multiply { mix-blend-mode: multiply; }"));
}

/// The labels `notes.js` cuts from the front of a message.
fn cut_labels() -> Vec<String> {
    let line = NOTES_JS
        .lines()
        .find(|l| l.starts_with("const LABELS = ["))
        .expect("notes.js lists the labels it cuts");
    line["const LABELS = [".len()..line.rfind(']').unwrap()]
        .split(',')
        .map(|l| l.trim().trim_matches('"').to_owned())
        .collect()
}

#[test]
fn every_note_shows_its_severity_as_a_word_and_never_twice() {
    // Every note item is built in one place, with the severity word in its own span.
    assert!(NOTES_JS.contains(r#"word.className = "sev""#));
    assert!(
        NOTES_JS.contains("editor-severity-info") && NOTES_JS.contains("editor-severity-error")
    );
    for (name, source) in [
        ("app.js", APP_JS),
        ("exporter.js", EXPORTER_JS),
        ("forms.js", FORMS_JS),
    ] {
        assert!(
            source.contains("noteItem("),
            "{name} builds notes with noteItem"
        );
        assert!(
            !source.contains("note.message"),
            "{name} must not show a bare message"
        );
    }
    // A note's message begins with a label of its own ("Info:", "Note:", "Hinweis:", ...); the page cuts it, so
    // the word shown is the severity and never a second one. Every label the catalogs use must be on the list.
    let labels = cut_labels();
    for code in ["en", "de"] {
        let ftl = std::fs::read_to_string(format!(
            "{}/i18n/{code}/freemapper-print.ftl",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        for line in ftl.lines().filter(|l| l.starts_with("note-")) {
            let text = line.split_once(" = ").map_or("", |(_, text)| text);
            // A label is a short head before the first colon without placeholders or quotes.
            let Some((head, _)) = text.split_once(':') else {
                continue;
            };
            if head.chars().count() <= 20 && !head.contains(['{', '"', ',']) {
                assert!(labels.iter().any(|l| l == head), "{code}: {line}");
            }
        }
    }
}

/// The source of the function `name` in `source`: from its `function` line to the next top-level one.
fn function_body<'a>(source: &'a str, name: &str) -> &'a str {
    let start = ["async function ", "function "]
        .iter()
        .find_map(|kind| source.find(&format!("{kind}{name}(")))
        .unwrap_or_else(|| panic!("no function {name}"));
    let rest = &source[start..];
    let end = rest[1..]
        .find("\nasync function ")
        .into_iter()
        .chain(rest[1..].find("\nfunction "))
        .min()
        .map_or(rest.len(), |at| at + 1);
    &rest[..end]
}

#[test]
fn every_call_to_the_server_routes_a_dead_connection_through_the_shared_handler() {
    // The poll, the preview, a write and undo/redo each end in `lost()`, which says so, shows a banner with a
    // reload button and stops polling; the export dialog gets the same handler.
    for name in ["poll", "showSheet", "write", "step"] {
        let body = function_body(APP_JS, name);
        assert!(body.contains("lost()"), "{name} does not call lost()");
        assert!(body.contains("catch"), "{name} does not catch");
    }
    assert!(function_body(APP_JS, "poll").contains("state.misses >= 2"));
    let lost = function_body(APP_JS, "lost");
    assert!(lost.contains("clearInterval(state.timer)"));
    assert!(lost.contains(r#"showBanner(t("editor-status-lost"))"#));
    assert!(lost.contains("location.reload()"));
    assert!(APP_JS.contains("exporter.setup(lost)"));
    for name in ["go", "stop"] {
        assert!(
            function_body(EXPORTER_JS, name).contains("onLost()"),
            "{name} of the export dialog does not use the shared handler"
        );
    }
}

#[test]
fn work_chosen_for_a_window_mask_counts_as_unsent() {
    // The rule that `Fertig` and a change of sheet ask by: a corridor line half drawn, or controls typed or
    // clicked into the window form.
    let dirty = MASKS_JS
        .split("export const dirty")
        .nth(1)
        .expect("masks.js exports dirty");
    let dirty = &dirty[..dirty.find(";\n").unwrap()];
    assert!(dirty.contains(r#"tool.mode === "corridor" && tool.points.length > 0"#));
    assert!(dirty.contains(r#"tool.mode === "window""#));
    assert!(dirty.contains("tool.form.controls.input"));
    // The page asks through it before `Fertig`, a new sheet and undo.
    assert!(function_body(APP_JS, "leaveOk").contains("masks.dirty()"));
    assert!(function_body(APP_JS, "close").contains("leaveOk()"));
}

#[test]
fn no_request_is_built_from_a_printed_name() {
    // A printed name can stand for two sheets. Which sheet a request names, after a change of sheet too and for a
    // corridor drawn for another course, the browser tests check (tests/e2e, the tests about parts).
    for (name, source) in [
        ("app.js", APP_JS),
        ("masks.js", MASKS_JS),
        ("numbers.js", NUMBERS_JS),
    ] {
        assert!(source.contains("...keyFields("), "{name}");
        for by_name in [
            "course: state.",
            "course: course.input",
            "{ course, control",
        ] {
            assert!(!source.contains(by_name), "{name}: {by_name}");
        }
    }
    assert!(APP_JS.contains("{ sheets: [keyFields(course)] }"));
    assert!(function_body(APP_JS, "fillSelects").contains("option.value = keyText(course.key)"));
}

#[test]
fn a_page_names_itself_in_every_preview_request() {
    assert!(APP_JS.contains("page: state.pageId"));
    assert!(!APP_JS.contains("Date.now()"));
}

/// The value of the top-level `const NAME = <number>;` of a script.
fn constant(source: &str, name: &str) -> f64 {
    let head = format!("const {name} = ");
    let line = source
        .lines()
        .find(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("no {name}"));
    line[head.len()..]
        .trim_end_matches(';')
        .trim()
        .parse()
        .unwrap()
}

#[test]
fn every_key_move_uses_the_two_step_sizes() {
    // One place for both steps: 0.5 mm for a drag and an arrow key, 5 mm for Shift+arrow.
    assert_eq!(constant(APP_JS, "SNAP_MM"), 0.5);
    assert_eq!(constant(APP_JS, "JUMP_MM"), 5.0);
    let keys = function_body(APP_JS, "onSheetKey");
    let step = keys
        .lines()
        .find(|l| l.contains("event.shiftKey ?") && l.contains("const step"))
        .expect("onSheetKey picks the step by Shift");
    assert!(
        step.contains("JUMP_MM") && step.contains("SNAP_MM"),
        "{step}"
    );
    assert!(!step.chars().any(|c| c.is_ascii_digit()), "{step}");
    assert!(keys.contains("moveElement(state.selected.id"));
    // A key moves the selected element whatever its kind: the key handler does not look at the kind.
    assert!(!keys.contains("kind"));
    // The drag snaps to the small step.
    assert!(APP_JS.contains("/ SNAP_MM) * SNAP_MM"));
}

#[test]
fn the_description_of_a_course_sheet_moves_its_own_row() {
    let moving = function_body(APP_JS, "moveElement");
    assert!(moving.contains("isCourseDescription(id)"));
    assert!(moving.contains("set_description_placement"));
    // The question for a shared element does not apply to a course's row, and the box moves only on the course's
    // own layout.
    assert!(moving.contains("!description &&"));
    assert!(moving.contains("own_layout"));
    // The box the preview names is the course's description, with or without an element of its own.
    assert!(function_body(APP_JS, "isCourseDescription").contains("state.description.id === id"));
    assert!(function_body(APP_JS, "elementAt").contains("own_layout"));
    assert!(function_body(APP_JS, "selectElement").contains("descriptionForm(state.description"));
    // The form offers the way back to the automatic, shows the notes of the description, and without a row it
    // keeps fallback and cell size closed.
    let form = function_body(FORMS_JS, "descriptionForm");
    assert!(form.contains(r#"at: "auto""#));
    assert!(form.contains("noteItem(note)"));
    assert!(form.contains("disabled = !placement"));
}

/// The `editor-start-*` ids a source names in double quotes.
fn start_ids(source: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for (at, _) in source.match_indices("\"editor-start-") {
        let rest = &source[at + 1..];
        ids.insert(rest[..rest.find('"').unwrap()].to_owned());
    }
    ids
}

#[test]
fn the_start_view_uses_exactly_the_start_texts_of_both_catalogs() {
    let mut used = start_ids(START_JS);
    used.extend(start_ids(INDEX));
    for attribute in ["data-text", "data-label"] {
        let needle = format!("{attribute}=\"editor-start-");
        for (at, _) in INDEX.match_indices(&needle) {
            let rest = &INDEX[at + attribute.len() + 2..];
            used.insert(rest[..rest.find('"').unwrap()].to_owned());
        }
    }
    assert!(used.len() > 10, "{used:?}");
    for code in ["en", "de"] {
        let known: BTreeSet<String> = family(code)
            .into_iter()
            .filter(|id| id.starts_with("editor-start-"))
            .collect();
        assert_eq!(used, known, "{code}");
    }
}

#[test]
fn the_page_loads_the_start_view_and_asks_the_project_first() {
    assert!(APP_JS.contains(r#"import * as startView from "./start.js";"#));
    let begin = function_body(APP_JS, "begin");
    let ask = begin
        .find(r#"get("api/project")"#)
        .expect("asks api/project");
    assert!(begin.contains("409") && begin.contains("start"));
    assert!(begin.contains("startView.show("));
    assert!(ask < begin.find("startView.show(").unwrap());
    // After create or open the page runs the editor's own start.
    assert!(begin.contains("openEditor"));
    assert!(START_JS.contains("onStarted"));
}

#[test]
fn the_start_view_ends_the_program_like_the_editor_does() {
    assert!(START_JS.contains(r#"post("api/done")"#));
    assert!(START_JS.contains(r#"say("editor-status-closed")"#));
}

#[test]
fn the_picker_asks_three_kinds_and_builds_paths_only_from_browse_answers() {
    assert!(START_JS.contains(r#"const KINDS = ["omap", "courses", "folder"];"#));
    assert!(START_JS.contains("KINDS.includes(kind)"));
    assert!(!START_JS.contains("kinds=project"));
    // The address of a listing comes from an answer (`dir` of a listing, an entry, a place or `parent`).
    assert!(START_JS.contains("api/start/browse?kinds="));
    assert!(START_JS.contains("encodeURIComponent("));
    // No path is joined from pieces on the page.
    for needle in [r#"+ "/""#, r#"+ "\\""#, r#"`${"#, ".join("] {
        let hits = START_JS.matches(needle).count();
        if needle == r#"`${"# {
            // Template strings may only build the urls of the routes, never a path.
            for line in START_JS.lines().filter(|l| l.contains(needle)) {
                assert!(line.contains("api/start/"), "{line}");
            }
        } else {
            assert_eq!(hits, 0, "{needle}");
        }
    }
    // The picker offers the way back to the start places when a folder has no parent.
    assert!(START_JS.contains("listing.parent"));
    assert!(START_JS.contains("listing.places"));
}

#[test]
fn the_start_view_puts_data_in_as_text_only() {
    for needle in [
        "innerHTML",
        "insertAdjacentHTML",
        "outerHTML",
        "document.write",
    ] {
        assert!(!START_JS.contains(needle), "{needle}");
    }
    assert!(START_JS.contains("textContent") || START_JS.contains("text:"));
}

#[test]
fn the_start_calls_cover_the_routes_and_the_three_answers_of_create() {
    for route in [
        "api/start/recent",
        "api/start/browse",
        "api/start/defaults?map=",
        "api/start/create",
        "api/start/open",
    ] {
        assert!(START_JS.contains(route), "{route}");
    }
    assert!(START_JS.contains("need_kind"));
    assert!(START_JS.contains("exists"));
    for kind in ["sprint", "schoolyard", "forest"] {
        assert!(START_JS.contains(&format!("\"{kind}\"")), "{kind}");
    }
}

#[test]
fn the_start_view_sends_one_request_at_a_time_and_starts_the_editor_once() {
    // Every action goes through `run`, which turns the buttons off; `started` runs once.
    assert!(START_JS.contains("if (busy) return;"));
    assert!(START_JS.contains("if (begun) return;"));
    assert!(START_JS.contains("button.disabled = true"));
    for call in [
        "run(() => open(project.path))",
        "run(() => open(folder))",
        "run(createProject)",
        "run(() => open(answer.data.exists))",
    ] {
        assert!(START_JS.contains(call), "{call}");
    }
    // Only `run`'s callers post to open and create.
    assert_eq!(START_JS.matches(r#"post("api/start/create""#).count(), 1);
    assert_eq!(START_JS.matches(r#"post("api/start/open""#).count(), 1);
}

#[test]
fn the_picker_moves_focus_after_each_listing_and_the_kind_question_follows_the_inputs() {
    assert!(START_JS.contains(r#"?? $("picker-title")).focus()"#));
    assert!(INDEX.contains(r#"id="picker-title" tabindex="-1""#));
    assert!(START_JS.contains("const changed = () => {"));
    assert!(START_JS.matches("changed();").count() >= 4);
}

#[test]
fn keys_and_undo_do_nothing_while_the_start_view_shows() {
    // `starting` is the body class the start view sets; no project is open then.
    let guard = r#"document.body.classList.contains("starting")"#;
    let key = APP_JS.split("function onKey(event) {").nth(1).unwrap();
    assert!(
        key.trim_start()
            .starts_with(&format!("if ({guard}) return;"))
    );
    let step = APP_JS.split("async function step(which) {").nth(1).unwrap();
    assert!(step[..120].contains(&format!("if ({guard}) return;")));
    let sheet_key = APP_JS.split("function onSheetKey(event) {").nth(1).unwrap();
    assert!(sheet_key.trim_start().starts_with(&format!("if ({guard}")));
}

#[test]
fn a_started_answer_to_create_or_open_switches_to_the_editor() {
    // 409 { started: true }: another tab or an earlier click already filled the slot.
    assert!(START_JS.contains("answer.status === 409 && answer.data?.started"));
    assert_eq!(START_JS.matches("answer.data?.started").count(), 2);
}

#[test]
fn check_all_lists_the_notes_of_the_map_file_before_those_of_the_course_file() {
    let map = EXPORTER_JS
        .find(r#"data.map_file ?? []"#)
        .expect("map_file is listed");
    let course = EXPORTER_JS.find(r#"data.course_file ?? []"#).unwrap();
    assert!(map < course);
    assert!(EXPORTER_JS.contains(r#"t("editor-check-map-file")"#));
}
