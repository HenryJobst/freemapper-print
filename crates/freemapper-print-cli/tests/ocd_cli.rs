// SPDX-License-Identifier: AGPL-3.0-or-later

//! Runs the `freemapper-print` binary on OCAD files (`.ocd`, ADR 0087): the synthetic fixtures of
//! `tests/fixtures/ocd` and, when `FREEMAPPER_PRINT_OCAD_LOCAL` names one, a real file (counts only).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use freemapper_print::omap::read::read_map_file;
use freemapper_print::omap::{MapDocument, MapObjectKind};
use freemapper_print::project::FILE_NAME;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/ocd");

fn fixture(name: &str) -> PathBuf {
    Path::new(FIXTURES).join(name)
}

/// The binary with the program language `lang` forced, and the update check off.
fn command(lang: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_freemapper-print"));
    cmd.env("FREEMAPPER_LANG", lang)
        .env("FREEMAPPER_PRINT_UPDATE", "off")
        .env("LANG", "C")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES");
    cmd
}

fn run(lang: &str, args: &[&str]) -> Output {
    command(lang).args(args).output().expect("run binary")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// A temp dir with the fixture `name` copied in as `maps/<name>`, and the project made by `init`.
struct Event {
    dir: tempfile::TempDir,
    map: PathBuf,
}

impl Event {
    fn new(name: &str) -> Event {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("maps")).unwrap();
        let map = dir.path().join("maps").join(name);
        std::fs::copy(fixture(name), &map).unwrap();
        Event { dir, map }
    }

    fn folder(&self) -> PathBuf {
        self.dir.path().join("event")
    }

    fn init(&self) -> Output {
        run(
            "en",
            &[
                "init",
                self.folder().to_str().unwrap(),
                "--map",
                self.map.to_str().unwrap(),
                "--title",
                "Test",
                "--kind",
                "sprint",
            ],
        )
    }
}

fn json(o: &Output) -> serde_json::Value {
    serde_json::from_slice(&o.stdout)
        .unwrap_or_else(|e| panic!("stdout is no JSON ({e}): {}", stderr(o)))
}

/// Object counts per symbol code of the objects a map draws, without freemapper's title block and scale bar.
fn counts_by_code(doc: &MapDocument) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for part in &doc.parts {
        if part.name == "peripheral information" {
            continue;
        }
        for object in &part.objects {
            let code = doc
                .symbol_set
                .code_of(object.symbol_id)
                .unwrap_or("?")
                .to_string();
            *counts.entry(code).or_insert(0) += 1;
        }
    }
    counts
}

/// The `/MediaBox` entries of a PDF, in file order.
fn media_boxes(pdf: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(pdf);
    text.match_indices("/MediaBox")
        .map(|(i, _)| text[i..].split(']').next().unwrap_or("").to_string())
        .collect()
}

/// How often each path operator occurs in the page content streams of a PDF: `m`, `l`, `c`, `h` build paths, `f*`
/// and `S` fill and stroke them. A renderer that drops objects of a map shows up as a drop in these counts.
fn path_operators(pdf: &[u8]) -> BTreeMap<&'static str, usize> {
    const OPERATORS: [&str; 6] = ["m", "l", "c", "h", "f*", "S"];
    let mut counts: BTreeMap<&'static str, usize> = OPERATORS.iter().map(|&o| (o, 0)).collect();
    let mut rest = pdf;
    while let Some(start) = rest.windows(7).position(|w| w == b"stream\n") {
        let body = &rest[start + 7..];
        let Some(end) = body.windows(9).position(|w| w == b"endstream") else {
            break;
        };
        if let Ok(content) = miniz_oxide::inflate::decompress_to_vec_zlib(&body[..end]) {
            for line in String::from_utf8_lossy(&content).lines() {
                if let Some(op) = line.split_whitespace().last()
                    && let Some(key) = OPERATORS.iter().find(|&&o| o == op)
                {
                    *counts.get_mut(key).unwrap() += 1;
                }
            }
        }
        rest = &body[end + 9..];
    }
    counts
}

#[test]
fn render_ocd_and_omap_of_one_map_agree_in_structure() {
    // Not byte-equal by design (core ADR 0051): the origin is rounded to whole metres and OCAD has no combined scale
    // factor. So: the same sheet geometry, the same objects per symbol, and the
    // same amount of drawing in the two PDFs (path operators), which drops when the renderer loses objects of an
    // `.ocd` document.
    for name in ["sprint", "school", "shapes"] {
        let dir = tempfile::tempdir().unwrap();
        let ocd = dir.path().join("a.pdf");
        let omap = dir.path().join("b.pdf");
        for (map, out) in [
            (format!("{name}.ocd"), &ocd),
            (format!("{name}.omap"), &omap),
        ] {
            let o = run(
                "en",
                &[
                    "render",
                    fixture(&map).to_str().unwrap(),
                    "--out",
                    out.to_str().unwrap(),
                    "--kind",
                    if name == "school" {
                        "schoolyard"
                    } else {
                        "sprint"
                    },
                    "--paper",
                    "a3",
                ],
            );
            assert!(o.status.success(), "{map}: {}", stderr(&o));
        }
        let (a, b) = (std::fs::read(&ocd).unwrap(), std::fs::read(&omap).unwrap());
        assert!(a.starts_with(b"%PDF"));
        assert_eq!(
            media_boxes(&a),
            media_boxes(&b),
            "{name}: page size and count"
        );
        let (da, db) = (
            read_map_file(&fixture(&format!("{name}.ocd"))).unwrap(),
            read_map_file(&fixture(&format!("{name}.omap"))).unwrap(),
        );
        assert_eq!(da.georef.scale_denominator, db.georef.scale_denominator);
        assert_eq!(da.symbol_set.name, db.symbol_set.name, "{name}: symbol set");
        let (ca, mut cb) = (counts_by_code(&da), counts_by_code(&db));
        assert!(!cb.is_empty());
        if name == "shapes" {
            // The writer numbers the centred and the right-aligned text 704001 and 704002, which the reader does
            // not map back (core ADR 0051, M3): both drop with `ocd_symbol_unmapped`.
            *cb.get_mut("704").unwrap() -= 2;
        }
        assert_eq!(ca, cb, "{name}: objects per symbol");
        // The base area of a sprint map prints from the `.ocd` too (issue 46).
        assert_eq!(ca.contains_key("990"), name == "sprint", "{name}: {ca:?}");
        let (pa, pb) = (path_operators(&a), path_operators(&b));
        assert!(
            pb["l"] > 0 && pb["S"] > 0,
            "{name}: the digest sees no drawing: {pb:?}"
        );
        for op in ["m", "l", "c", "h", "f*", "S"] {
            let (x, y) = (pa[op] as f64, pb[op] as f64);
            // The project maps differ by the sheet furniture of the `.omap` and by line splitting at the rounded
            // origin (up to 30 %); the hand-made map has none of that and agrees to a few operators.
            let ok = if name == "shapes" {
                (x - y).abs() <= 2.0
            } else {
                (0.7..=1.3).contains(&(x / y.max(1.0))) || (x - y).abs() <= 2.0
            };
            assert!(
                ok,
                "{name}: operator {op} {x} in the .ocd PDF, {y} in the .omap PDF ({pa:?} / {pb:?})"
            );
        }
    }
}

#[test]
fn render_ocd_prints_its_import_notes() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("a.pdf");
    let o = run(
        "en",
        &[
            "render",
            fixture("sprint.ocd").to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
            "--kind",
            "sprint",
        ],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stderr(&o).contains("background map"), "{}", stderr(&o));
}

#[test]
fn the_shapes_fixture_keeps_its_rotated_point() {
    // Guards that the reader gives objects and not only a header.
    let doc = read_map_file(&fixture("shapes.ocd")).unwrap();
    assert!(doc.parts.iter().flat_map(|p| &p.objects).any(|o| matches!(
        o.kind,
        MapObjectKind::Point { rotation_rad } if rotation_rad > 0.1
    )));
}

#[test]
fn init_with_ocd_stores_the_ocd_path() {
    let ev = Event::new("sprint.ocd");
    let o = ev.init();
    assert!(o.status.success(), "{}", stderr(&o));
    let toml = std::fs::read_to_string(ev.folder().join(FILE_NAME)).unwrap();
    let line = toml
        .lines()
        .find(|l| l.trim_start().starts_with("map ="))
        .unwrap_or_else(|| panic!("no map line in:\n{toml}"));
    assert!(line.contains("sprint.ocd"), "{line}");
    assert!(!line.contains(".omap"), "{line}");
    assert!(line.contains("../maps/"), "relative to the project: {line}");
}

#[test]
fn check_lists_ocd_symbol_unmapped_with_numbers_and_count() {
    let ev = Event::new("shapes.ocd");
    assert!(ev.init().status.success());
    let folder = ev.folder();
    let folder = folder.to_str().unwrap();
    for (lang, count_text) in [("en", "2 objects"), ("de", "2 Objekte")] {
        let o = run(lang, &["check", folder, "--json"]);
        let doc = json(&o);
        assert_eq!(doc["version"], 1);
        let notes = doc["map_file"].as_array().expect("map_file notes");
        let note = notes
            .iter()
            .find(|n| n["kind"] == "ocd_symbol_unmapped")
            .unwrap_or_else(|| panic!("{notes:?}"));
        assert_eq!(note["severity"], "warning");
        let message = note["message"].as_str().unwrap();
        assert!(
            message.contains("704.001") && message.contains("704.002"),
            "{message}"
        );
        assert!(message.contains(count_text), "the count: {message}");
        assert_eq!(doc["needs_attention"], true);
        assert_eq!(o.status.code(), Some(1));
    }
    // The text of each language, not a mix.
    let en = json(&run("en", &["check", folder, "--json"]));
    let de = json(&run("de", &["check", folder, "--json"]));
    let pick = |d: &serde_json::Value| {
        d["map_file"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["kind"] == "ocd_symbol_unmapped")
            .unwrap()["message"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert!(pick(&en).contains("symbol"), "{}", pick(&en));
    assert!(
        pick(&de).contains("Symbol") && pick(&de).contains("nicht"),
        "{}",
        pick(&de)
    );
    // The text mode names them too.
    let o = run("en", &["check", folder]);
    assert!(stderr(&o).contains("704.001"), "{}", stderr(&o));
}

#[test]
fn check_of_an_omap_has_no_map_file_notes() {
    let dir = tempfile::tempdir().unwrap();
    let map = dir.path().join("sprint.omap");
    std::fs::copy(fixture("sprint.omap"), &map).unwrap();
    let folder = dir.path().join("event");
    let o = run(
        "en",
        &[
            "init",
            folder.to_str().unwrap(),
            "--map",
            map.to_str().unwrap(),
            "--kind",
            "sprint",
        ],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    let doc = json(&run("en", &["check", folder.to_str().unwrap(), "--json"]));
    assert!(
        doc.get("map_file").is_none(),
        "additive only for imports: {doc}"
    );
}

#[test]
fn check_of_a_sprint_ocd_names_the_ignored_parts_as_info() {
    let ev = Event::new("sprint.ocd");
    assert!(ev.init().status.success());
    let doc = json(&run(
        "en",
        &["check", ev.folder().to_str().unwrap(), "--json"],
    ));
    let notes = doc["map_file"].as_array().unwrap();
    let kinds: Vec<_> = notes.iter().map(|n| n["kind"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"ocd_sheet_objects_ignored"), "{kinds:?}");
    assert!(kinds.contains(&"ocd_template_ignored"), "{kinds:?}");
    for n in notes {
        if n["kind"] == "ocd_sheet_objects_ignored" || n["kind"] == "ocd_template_ignored" {
            assert_eq!(n["severity"], "info", "{n}");
        }
    }
}

#[test]
fn export_ocd_project_writes_pdf() {
    let ev = Event::new("sprint.ocd");
    assert!(ev.init().status.success());
    let out = ev.dir.path().join("pdf");
    std::fs::create_dir(&out).unwrap();
    let o = run(
        "en",
        &[
            "export",
            ev.folder().to_str().unwrap(),
            "--out-dir",
            out.to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let doc = json(&o);
    let file = doc["files"][0]["path"].as_str().expect("one file");
    assert!(std::fs::read(file).unwrap().starts_with(b"%PDF"));
    let kinds: Vec<_> = doc["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"ocd_template_ignored"), "{kinds:?}");
}

#[test]
fn frames_on_ocd_adds_no_layout_and_no_error() {
    let ev = Event::new("sprint.ocd");
    // A template next to the map would give frames for an `.omap`; an `.ocd` has none.
    let templates = ev.dir.path().join("maps/templates");
    std::fs::create_dir(&templates).unwrap();
    let frames = freemapper_contract::fixture("paper-frames").unwrap();
    let scratch = tempfile::tempdir().unwrap();
    frames.write_into(scratch.path()).unwrap();
    std::fs::copy(
        scratch.path().join("templates/paper-frame.omap"),
        templates.join("paper-frame.omap"),
    )
    .unwrap();
    let o = ev.init();
    assert!(o.status.success(), "{}", stderr(&o));
    let before = std::fs::read_to_string(ev.folder().join(FILE_NAME)).unwrap();
    assert!(
        !before.contains("frame-a4"),
        "init added a frame layout:\n{before}"
    );
    let o = run("en", &["frames", ev.folder().to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let after = std::fs::read_to_string(ev.folder().join(FILE_NAME)).unwrap();
    assert_eq!(before, after);
    assert!(
        !stderr(&o).to_lowercase().contains("error"),
        "{}",
        stderr(&o)
    );
}

/// The bytes of a file with the OCAD magic and a format version below 12.
fn old_ocad(version: u16) -> Vec<u8> {
    let mut bytes = vec![0xAD, 0x0C, 0, 0];
    bytes.extend(version.to_le_bytes());
    bytes.resize(64, 0);
    bytes
}

#[test]
fn an_old_ocad_version_is_refused_in_the_program_language() {
    let dir = tempfile::tempdir().unwrap();
    let map = dir.path().join("old.ocd");
    std::fs::write(&map, old_ocad(11)).unwrap();
    let out = dir.path().join("a.pdf");
    let args = [
        "render",
        map.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ];
    let en = run("en", &args);
    assert_eq!(en.status.code(), Some(1));
    let text = stderr(&en);
    assert!(
        text.contains("version 11") && text.contains("OCAD 12"),
        "{text}"
    );
    let de = run("de", &args);
    let text = stderr(&de);
    assert!(
        text.contains("Version 11") && text.contains("OCAD 12"),
        "{text}"
    );
    assert!(
        !text.contains("is not supported"),
        "German text, not core's English: {text}"
    );
}

#[test]
fn a_file_with_a_lying_extension_still_reads_by_its_magic() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("really-ocd.omap");
    let b = dir.path().join("really-omap.ocd");
    std::fs::copy(fixture("sprint.ocd"), &a).unwrap();
    std::fs::copy(fixture("sprint.omap"), &b).unwrap();
    for (map, name) in [(&a, "a.pdf"), (&b, "b.pdf")] {
        let out = dir.path().join(name);
        let o = run(
            "en",
            &[
                "render",
                map.to_str().unwrap(),
                "--out",
                out.to_str().unwrap(),
                "--kind",
                "sprint",
            ],
        );
        assert!(o.status.success(), "{}", stderr(&o));
    }
}

/// A real OCAD file named by `FREEMAPPER_PRINT_OCAD_LOCAL`: counts only, never content (the file may not be
/// published). Passes when the variable is unset.
#[test]
fn local_real_file_check() {
    let Some(path) = std::env::var_os("FREEMAPPER_PRINT_OCAD_LOCAL") else {
        eprintln!("FREEMAPPER_PRINT_OCAD_LOCAL is not set; skipped");
        return;
    };
    let path = PathBuf::from(path);
    let doc = read_map_file(&path).expect("the local OCAD file reads");
    let objects: usize = doc.parts.iter().map(|p| p.objects.len()).sum();
    eprintln!(
        "local OCAD file: scale 1:{}, {} part(s), {} object(s), {} import note(s)",
        doc.georef.scale_denominator,
        doc.parts.len(),
        objects,
        doc.import_notes.len()
    );
    assert!(objects > 0);
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("local.pdf");
    let o = run(
        "en",
        &[
            "render",
            path.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
            "--kind",
            "sprint",
        ],
    );
    eprintln!(
        "render: exit {:?}, {} line(s) on stderr",
        o.status.code(),
        stderr(&o).lines().count()
    );
    assert!(
        o.status.success()
            || stderr(&o).contains("overflow")
            || stderr(&o).contains("past the frame"),
        "render of the local file failed with exit {:?}",
        o.status.code()
    );
}

#[test]
fn check_text_after_info_only_notes_does_not_say_no_notes() {
    let ev = Event::new("sprint.ocd");
    assert!(ev.init().status.success());
    let folder = ev.folder();
    let folder = folder.to_str().unwrap();
    let en = run("en", &["check", folder]);
    assert_eq!(en.status.code(), Some(0), "{}", stderr(&en));
    assert!(
        stderr(&en).contains("no notes besides the info about the map file"),
        "{}",
        stderr(&en)
    );
    let de = run("de", &["check", folder]);
    assert_eq!(de.status.code(), Some(0), "{}", stderr(&de));
    assert!(
        stderr(&de).contains("keine Hinweise außer den Informationen zur Kartendatei"),
        "{}",
        stderr(&de)
    );
}

#[test]
fn check_text_for_warning_only_notes_has_no_zero_of_n_line() {
    let ev = Event::new("shapes.ocd");
    assert!(ev.init().status.success());
    let o = run("en", &["check", ev.folder().to_str().unwrap()]);
    let text = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{text}");
    assert!(
        text.contains("Reading the map file left something out"),
        "{text}"
    );
    assert!(!text.contains("with notes: 0"), "{text}");
    assert!(!text.contains("no notes."), "{text}");
}

/// `init` over `map` with `kind`, then `check --json` in `lang`.
fn check_json_of(map: &Path, kind: &str, lang: &str) -> (Output, serde_json::Value) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("event");
    let o = run(
        "en",
        &[
            "init",
            folder.to_str().unwrap(),
            "--map",
            map.to_str().unwrap(),
            "--kind",
            kind,
        ],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    let o = run(lang, &["check", folder.to_str().unwrap(), "--json"]);
    let doc = json(&o);
    (o, doc)
}

#[test]
fn a_forest_map_read_from_an_ocd_warns_that_it_prints_with_sprint_symbols() {
    // Core matches the numbers against the sprint and school sets only (ADR 0051), so an ISOM map would print
    // with sprint symbols and no word: print says so whenever an `.ocd` is used as a forest map.
    for (lang, word) in [("en", "sprint symbols"), ("de", "Sprintsymbolen")] {
        let (o, doc) = check_json_of(&fixture("sprint.ocd"), "forest", lang);
        let note = doc["map_file"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["kind"] == "ocd_forest_symbols")
            .unwrap_or_else(|| panic!("{doc}"));
        assert_eq!(note["severity"], "warning");
        assert!(note["message"].as_str().unwrap().contains(word), "{note}");
        assert_eq!(doc["needs_attention"], true);
        assert_eq!(o.status.code(), Some(1));
    }
    // The same map as a sprint map has no such note, and neither has a forest `.omap`.
    let (_, doc) = check_json_of(&fixture("sprint.ocd"), "sprint", "en");
    let kinds: Vec<_> = doc["map_file"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["kind"].as_str().unwrap())
        .collect();
    assert!(!kinds.contains(&"ocd_forest_symbols"), "{kinds:?}");
    let forest =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/maps/forest-sample.omap");
    let (_, doc) = check_json_of(&forest, "forest", "en");
    assert!(doc.get("map_file").is_none(), "{doc}");
}

#[test]
fn render_of_an_ocd_as_forest_map_prints_the_warning() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("a.pdf");
    let o = run(
        "en",
        &[
            "render",
            fixture("sprint.ocd").to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
            "--kind",
            "forest",
        ],
    );
    assert!(stderr(&o).contains("sprint symbols"), "{}", stderr(&o));
}

#[test]
fn render_shows_the_import_notes_also_when_the_map_kind_cannot_be_told() {
    // At 1:9000 an OCAD file has no kind (core names every set ISSprOM, so only 1:500 to 1:8000 reads as sprint).
    let dir = tempfile::tempdir().unwrap();
    let mut bytes = std::fs::read(fixture("sprint.ocd")).unwrap();
    let at = bytes
        .windows(6)
        .position(|w| w == b"\tm4000")
        .expect("the scale field");
    bytes[at..at + 6].copy_from_slice(b"\tm9000");
    let map = dir.path().join("odd.ocd");
    std::fs::write(&map, bytes).unwrap();
    let out = dir.path().join("a.pdf");
    let o = run(
        "en",
        &[
            "render",
            map.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ],
    );
    assert!(!o.status.success());
    let text = stderr(&o);
    assert!(text.contains("cannot tell the map kind"), "{text}");
    assert!(
        text.contains("background map"),
        "the import notes come first: {text}"
    );
}
