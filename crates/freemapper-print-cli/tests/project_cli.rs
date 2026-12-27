// SPDX-License-Identifier: AGPL-3.0-or-later

//! Runs the project commands `init`, `check` and `export` of the `freemapper-print` binary on
//! projects built in temp dirs around the fixture maps.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use freemapper_print::export::{export_layouts, live_pages, select_layouts};
use freemapper_print::omap::read::read_map_file;
use freemapper_print::project::{self, FILE_NAME};
use freemapper_print::scale::MapKind;
use freemapper_print::sheet::{LogoCache, render_sheet};

const LUEBECK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/maps/luebeck.omap"
);
const FOREST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/maps/forest-sample.omap"
);
const CLUB_PNG: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/logos/club.png"
);

/// The binary with the program language `lang` forced, so the system locale cannot break the
/// assertions.
fn command(lang: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_freemapper-print"));
    cmd.env("FREEMAPPER_LANG", lang)
        .env("LANG", "C")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove(freemapper_print::output::FAKE_FREE_SPACE_ENV);
    cmd
}

fn run(lang: &str, args: &[&str]) -> Output {
    command(lang).args(args).output().expect("run binary")
}

fn run_owned(lang: &str, args: &[String]) -> Output {
    command(lang).args(args).output().expect("run binary")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// A temp dir with `maps/<name>` copied from `map` and an empty `event/` folder.
struct Workspace {
    dir: tempfile::TempDir,
    map: PathBuf,
}

impl Workspace {
    fn new(map: &str) -> Workspace {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("maps")).unwrap();
        std::fs::create_dir(dir.path().join("event")).unwrap();
        let target = dir
            .path()
            .join("maps")
            .join(Path::new(map).file_name().unwrap());
        std::fs::copy(map, &target).unwrap();
        Workspace { dir, map: target }
    }

    fn event(&self) -> PathBuf {
        self.dir.path().join("event")
    }

    fn project_file(&self) -> PathBuf {
        self.event().join(FILE_NAME)
    }

    /// Writes the project file: the head with the map and `kind`, then `rest`.
    fn write_project(&self, kind: &str, extra_map: &str, rest: &str) -> PathBuf {
        let name = self.map.file_name().unwrap().to_str().unwrap();
        let text = format!(
            "format = 1\n[event]\ntitle = \"Test\"\n[sources]\nmap = \"../maps/{name}\"\n\
             [map]\nkind = \"{kind}\"\n{extra_map}\n{rest}"
        );
        std::fs::write(self.project_file(), text).unwrap();
        self.project_file()
    }
}

/// A shared scale check bar in the bottom-right corner of the map frame.
const BAR: &str = "[[shared]]\nid = \"bar\"\nkind = \"scale_check_bar\"\n\
                   [shared.anchor]\nto = \"map_frame\"\ncorner = \"bottom_right\"\n";

fn layouts(ids: &[(&str, &str, &str)]) -> String {
    ids.iter()
        .map(|(id, paper, orientation)| {
            format!(
                "[[layouts]]\nid = \"{id}\"\npaper = \"{paper}\"\norientation = \"{orientation}\"\n"
            )
        })
        .collect()
}

/// The MediaBox of a one-page PDF in points.
fn media_box(pdf: &[u8]) -> [f64; 4] {
    let find = |hay: &[u8], needle: &[u8]| hay.windows(needle.len()).position(|w| w == needle);
    let start = find(pdf, b"/MediaBox [").expect("MediaBox") + 11;
    let end = start + find(&pdf[start..], b"]").expect("end of MediaBox");
    let text = std::str::from_utf8(&pdf[start..end]).unwrap();
    let v: Vec<f64> = text
        .split_whitespace()
        .map(|n| n.parse().unwrap())
        .collect();
    [v[0], v[1], v[2], v[3]]
}

fn assert_page_mm(pdf_path: &Path, w_mm: f64, h_mm: f64) {
    let pdf = std::fs::read(pdf_path).unwrap();
    let b = media_box(&pdf);
    let pt = |mm: f64| mm * 72.0 / 25.4;
    assert!(
        (b[2] - b[0] - pt(w_mm)).abs() < 0.01 && (b[3] - b[1] - pt(h_mm)).abs() < 0.01,
        "{}: {b:?}",
        pdf_path.display()
    );
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

// ---- init ----

#[test]
fn init_writes_project() {
    let ws = Workspace::new(LUEBECK);
    let o = run(
        "en",
        &[
            "init",
            ws.event().to_str().unwrap(),
            "--map",
            ws.map.to_str().unwrap(),
            "--kind",
            "sprint",
            "--title",
            "Stadtlauf",
        ],
    );
    let err = stderr(&o);
    assert!(o.status.success(), "{err}");
    let text = std::fs::read_to_string(ws.project_file()).unwrap();
    let loaded = project::load(&ws.project_file()).expect("the new file loads");
    let p = &loaded.project;
    assert_eq!(p.sources.map, Path::new("../maps/luebeck.omap"), "{text}");
    assert_eq!(p.event.title, "Stadtlauf");
    assert_eq!(p.map.kind, MapKind::Sprint);
    // ISSprOM 2019 and freemapper both use 2 m.
    assert_eq!(p.map.contour_interval_m, Some(2.0));
    assert_eq!(p.layouts.len(), 1);
    // Lübeck does not fit A4 at 1:4000; A3 with room for the footer does.
    assert_eq!(p.layouts[0].id, "a3");
    assert_eq!(p.layouts[0].paper, freemapper_print::print::Paper::A3);
    assert_eq!(p.layouts[0].print_scale, Some(4000));
    let title = p.shared.iter().find(|e| e.id == "title").unwrap();
    assert_eq!(
        title.lines,
        ["{event}", "1:{print_scale} · {contour_interval}"]
    );
    assert!(p.shared.iter().any(|e| e.id == "scale_check_bar"));
    // The proposal is marked in the file, right above the value, and on stderr.
    let above = text
        .lines()
        .take_while(|l| !l.starts_with("contour_interval_m"))
        .last()
        .unwrap();
    assert!(
        above.starts_with('#') && above.to_lowercase().contains("confirm"),
        "{text}"
    );
    assert!(
        err.contains("2 m") && err.contains("confirm") && err.contains("sprint"),
        "{err}"
    );
    assert!(
        err.contains(&ws.project_file().display().to_string()),
        "{err}"
    );
    // Where the kind came from, a line before the fit search, and the plain next step.
    assert!(
        err.contains("Map kind: sprint maps, as --kind says."),
        "{err}"
    );
    assert!(err.contains("Looking for an A4 or A3 sheet"), "{err}");
    assert!(err.contains("check") && !err.contains("Warning"), "{err}");
}

#[test]
fn init_takes_kind_from_freemapper_toml_in_german() {
    let ws = Workspace::new(FOREST);
    std::fs::write(
        ws.dir.path().join("maps/freemapper.toml"),
        "map_kind = \"forest\"\n",
    )
    .unwrap();
    let o = run(
        "de",
        &[
            "init",
            ws.event().to_str().unwrap(),
            "--map",
            ws.map.to_str().unwrap(),
        ],
    );
    let err = stderr(&o);
    assert!(o.status.success(), "{err}");
    let p = project::load(&ws.project_file()).unwrap().project;
    assert_eq!(p.map.kind, MapKind::Forest);
    assert_eq!(p.map.contour_interval_m, Some(5.0));
    assert_eq!(p.event.lang, project::SheetLang::De);
    assert_eq!(p.event.title, "forest-sample");
    assert!(err.contains("Äquidistanz") && err.contains("5 m"), "{err}");
    assert!(
        err.contains("Kartenart: Waldkarten, wie in der freemapper.toml"),
        "{err}"
    );
    // The generated project passes the check: the forest sample fits on A4.
    let o = run("de", &["check", ws.project_file().to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
}

#[test]
fn init_schoolyard_proposes_no_contour_interval() {
    let ws = Workspace::new(LUEBECK);
    let o = run(
        "en",
        &[
            "init",
            ws.event().to_str().unwrap(),
            "--map",
            ws.map.to_str().unwrap(),
            "--kind",
            "schoolyard",
        ],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    let text = std::fs::read_to_string(ws.project_file()).unwrap();
    let p = project::load(&ws.project_file()).unwrap().project;
    assert_eq!(p.map.contour_interval_m, None);
    assert!(
        text.lines()
            .any(|l| l.starts_with('#') && l.contains("contour_interval_m")),
        "{text}"
    );
    assert!(stderr(&o).contains("contour_interval_m"), "{}", stderr(&o));
}

/// A copy of Lübeck at 1:25000, whose kind the program cannot infer.
fn uninferable_map(ws: &Workspace) -> PathBuf {
    let text = std::fs::read_to_string(LUEBECK).unwrap();
    let copy = ws.dir.path().join("maps/odd.omap");
    std::fs::write(
        &copy,
        text.replace(
            "<georeferencing scale=\"4000\"",
            "<georeferencing scale=\"25000\"",
        ),
    )
    .unwrap();
    copy
}

#[test]
fn init_on_luebeck_passes_check() {
    let ws = Workspace::new(LUEBECK);
    // No --kind and no freemapper.toml: the kind comes from the map file, as for render.
    let o = run(
        "en",
        &[
            "init",
            ws.event().to_str().unwrap(),
            "--map",
            ws.map.to_str().unwrap(),
        ],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    let p = project::load(&ws.project_file()).unwrap().project;
    assert_eq!(p.map.kind, MapKind::Sprint);
    assert!(stderr(&o).contains("A3"), "{}", stderr(&o));
    let o = run("en", &["check", ws.event().to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
}

#[test]
fn init_refuses_control_characters_in_the_title() {
    let ws = Workspace::new(LUEBECK);
    for (lang, word) in [("en", "line breaks"), ("de", "Zeilenumbrüche")] {
        let o = run(
            lang,
            &[
                "init",
                ws.event().to_str().unwrap(),
                "--map",
                ws.map.to_str().unwrap(),
                "--kind",
                "sprint",
                "--title",
                "Lauf\n[map]\ncontour_interval_m = 9",
            ],
        );
        assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
        assert!(stderr(&o).contains(word), "{lang}: {}", stderr(&o));
        assert!(!ws.project_file().exists());
    }
}

#[test]
fn init_names_a_broken_freemapper_toml() {
    let ws = Workspace::new(LUEBECK);
    let map = uninferable_map(&ws);
    std::fs::write(ws.dir.path().join("maps/freemapper.toml"), "map_kind = \n").unwrap();
    let o = run(
        "en",
        &[
            "init",
            ws.event().to_str().unwrap(),
            "--map",
            map.to_str().unwrap(),
        ],
    );
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(
        err.contains("freemapper.toml is not valid") && err.contains("--kind"),
        "{err}"
    );
    assert!(!ws.project_file().exists());
}

#[test]
fn init_asks_for_kind() {
    let ws = Workspace::new(LUEBECK);
    let map = uninferable_map(&ws);
    for (lang, word) in [("en", "cannot tell the map kind"), ("de", "Kartenart")] {
        let o = run(
            lang,
            &[
                "init",
                ws.event().to_str().unwrap(),
                "--map",
                map.to_str().unwrap(),
            ],
        );
        assert!(stderr(&o).contains("--kind"), "{}", stderr(&o));
        assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
        assert!(stderr(&o).contains(word), "{}", stderr(&o));
        assert!(!ws.project_file().exists());
    }
}

#[test]
fn init_refuses_overwrite() {
    let ws = Workspace::new(LUEBECK);
    std::fs::write(ws.project_file(), "keep").unwrap();
    for (lang, word) in [("en", "exists already"), ("de", "gibt es schon")] {
        let o = run(
            lang,
            &[
                "init",
                ws.event().to_str().unwrap(),
                "--map",
                ws.map.to_str().unwrap(),
                "--kind",
                "sprint",
            ],
        );
        assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
        assert!(stderr(&o).contains(word), "{lang}: {}", stderr(&o));
        assert_eq!(std::fs::read_to_string(ws.project_file()).unwrap(), "keep");
    }
}

// ---- check ----

#[test]
fn check_reports_notes() {
    let ws = Workspace::new(LUEBECK);
    std::fs::copy(CLUB_PNG, ws.event().join("club.png")).unwrap();
    let path = ws.write_project(
        "sprint",
        "",
        &format!(
            "{}[[layouts.elements]]\nid = \"club\"\nkind = \"logo\"\nfile = \"club.png\"\n\
             width_mm = 400.0\n[layouts.elements.anchor]\nto = \"page\"\ncorner = \"top_left\"\n",
            layouts(&[("a4", "A4", "landscape")])
        ),
    );
    let o = run("en", &["check", path.to_str().unwrap()]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(
        err.contains("club") && err.contains("past the page edge"),
        "{err}"
    );
    assert!(
        err.contains("map.contour_interval_m") && err.contains("{contour_interval}"),
        "{err}"
    );
    assert!(err.contains("a4"), "{err}");
    let o = run("de", &["check", path.to_str().unwrap()]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(
        err.contains("club") && err.contains("über den Blattrand"),
        "{err}"
    );
    assert!(err.contains("Äquidistanz"), "{err}");
    // check writes nothing.
    assert_eq!(files_in(&ws.event()), ["club.png", FILE_NAME]);
}

#[test]
fn hiding_the_base_part_is_refused_in_both_languages() {
    // The base area of a sprint map is always printed (ADR 0044): line 11, column 15 is "base".
    let ws = Workspace::new(LUEBECK);
    let path = ws.write_project(
        "sprint",
        "",
        "[[layouts]]\nid = \"a\"\nhide_parts = [\"base\"]\n",
    );
    let location = format!("{}:11:15", path.display());
    for (lang, words) in [
        (
            "en",
            "is the base area of a sprint map (walkable area) and is always printed",
        ),
        (
            "de",
            "ist die Grundfläche der Sprintkarte (belaufbare Fläche) und wird immer gedruckt",
        ),
    ] {
        let o = run(lang, &["check", path.to_str().unwrap()]);
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(1), "{err}");
        assert!(err.contains(&location), "{lang}: {err}");
        assert!(err.contains("layouts[0].hide_parts[0]"), "{lang}: {err}");
        assert!(err.contains(words), "{lang}: {err}");
    }
}

#[test]
fn a_wrong_row_of_a_part_is_refused_in_both_languages() {
    let ws = Workspace::new(LUEBECK);
    let part = "[[assignments]]\ncourse = \"X\"\npart = 2\nlayout = \"a\"\n";
    let number = "[[numbers]]\ncontrol = \"31\"\nlayout = \"a\"\npart = 2\ndirection = 1.0\n";
    for (rows, field, en, de) in [
        (
            part.replace("= 2", "= 0"),
            "assignments[0].part",
            "count from 1",
            "zählen ab 1",
        ),
        (
            format!("{part}{part}"),
            "assignments[1].part",
            "part 2 of course \"X\" has a row already",
            "Teil 2 der Bahn „X“ hat schon eine Zeile",
        ),
        (
            format!("{part}split = false\n"),
            "assignments[0].split",
            "split is for the whole course",
            "split gilt für die ganze Bahn",
        ),
        (
            format!("{part}variations = [\"A\"]\n"),
            "assignments[0].variations",
            "variations is for the whole course",
            "variations gilt für die ganze Bahn",
        ),
        (
            part.replace("part = 2", "no_mask = true"),
            "assignments[0].no_mask",
            "no_mask needs part",
            "no_mask braucht part",
        ),
        (
            format!("{part}no_mask = true\nmask = \"whiteout-1\"\n"),
            "assignments[0].no_mask",
            "contradicts mask",
            "widerspricht mask",
        ),
        (
            number.to_string(),
            "numbers[0].part",
            "part needs course",
            "part braucht course",
        ),
    ] {
        let path = ws.write_project("sprint", "", &format!("[[layouts]]\nid = \"a\"\n{rows}"));
        for (lang, words) in [("en", en), ("de", de)] {
            let o = run(lang, &["check", path.to_str().unwrap()]);
            let err = stderr(&o);
            assert_eq!(o.status.code(), Some(1), "{err}");
            assert!(err.contains(&format!("`{field}`")), "{lang}: {err}");
            assert!(err.contains(words), "{lang}: {err}");
        }
    }
}

#[test]
fn check_fails_on_a_broken_project() {
    let ws = Workspace::new(LUEBECK);
    let path = ws.write_project("sprint", "", "[[layouts]]\nid = \"a\"\npaperr = \"A4\"\n");
    let o = run("en", &["check", path.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("paperr"), "{}", stderr(&o));
}

#[test]
fn check_goes_on_after_a_layout_that_cannot_be_drawn() {
    let ws = Workspace::new(LUEBECK);
    let rest = "[[layouts]]\nid = \"bad\"\nprint_scale = 10000\n[[layouts]]\nid = \"good\"\n";
    let path = ws.write_project("sprint", "contour_interval_m = 2.5", rest);
    let o = run("en", &["check", path.to_str().unwrap()]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{err}");
    let bad = err
        .find("could not draw layout bad")
        .expect("error for bad");
    let good = err.find("Layout good:").expect("good is checked too");
    assert!(bad < good, "{err}");
    assert!(err.contains("Layouts with notes: 2 of 2."), "{err}");
}

#[test]
fn check_passes_with_added_north_lines_only() {
    let ws = Workspace::new(FOREST);
    let rest = format!(
        "{}[[shared]]\nid = \"t\"\nkind = \"title_block\"\nlines = [\"1:{{print_scale}} {{contour_interval}}\"]\n\
         [shared.anchor]\nto = \"map_frame\"\ncorner = \"top_left\"\n{BAR}",
        layouts(&[("a4", "A4", "auto")])
    );
    let path = ws.write_project("forest", "contour_interval_m = 5.0", &rest);
    let o = run("en", &["check", path.to_str().unwrap()]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(err.contains("north lines"), "{err}");
    assert!(err.contains("mapper's job in the mapping program"), "{err}");
}

// ---- export ----

#[test]
fn export_all_layouts() {
    let ws = Workspace::new(LUEBECK);
    let path = ws.write_project(
        "sprint",
        "contour_interval_m = 2.5",
        &layouts(&[("a4", "A4", "portrait"), ("big", "A3", "landscape")]),
    );
    let o = run("en", &["export", path.to_str().unwrap()]);
    let err = stderr(&o);
    assert!(o.status.success(), "{err}");
    let out = ws.event().join("out");
    assert_eq!(files_in(&out), ["a4.pdf", "big.pdf"]);
    assert_page_mm(&out.join("a4.pdf"), 210.0, 297.0);
    assert_page_mm(&out.join("big.pdf"), 420.0, 297.0);
    // Notes per layout, the reminder once at the end.
    let a4 = err.find("a4.pdf").expect("a4 summary");
    let big = err.find("big.pdf").expect("big summary");
    assert!(a4 < big, "{err}");
    assert_eq!(err.matches("actual size").count(), 1, "{err}");
    assert!(err.trim_end().ends_with("breaks the scale."), "{err}");
    // The MissingScaleOrContour note of each layout.
    assert_eq!(err.matches("{print_scale}").count(), 2, "{err}");
}

#[test]
fn export_twenty_layouts() {
    let ws = Workspace::new(FOREST);
    let ids: Vec<String> = (0..20).map(|i| format!("l{i:02}")).collect();
    let specs: Vec<(&str, &str, &str)> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), if i % 2 == 0 { "A4" } else { "A3" }, "auto"))
        .collect();
    let path = ws.write_project("forest", "contour_interval_m = 5.0", &layouts(&specs));
    let out_dir = ws.dir.path().join("pdfs");
    std::fs::create_dir(&out_dir).unwrap();
    let o = run(
        "en",
        &[
            "export",
            path.to_str().unwrap(),
            "--out-dir",
            out_dir.to_str().unwrap(),
        ],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    let expected: Vec<String> = ids.iter().map(|id| format!("{id}.pdf")).collect();
    assert_eq!(files_in(&out_dir), expected);

    // The CLI runs this loop. In-process, the live-page counter shows one page at a time.
    let loaded = project::load(&path).unwrap();
    let map = read_map_file(&loaded.map_path()).unwrap();
    let biggest = loaded
        .project
        .layouts
        .iter()
        .map(|l| {
            let (page, _) = render_sheet(&loaded, &map, l, &LogoCache::new()).unwrap();
            page.primitives.len() + page.sheet.len()
        })
        .max()
        .unwrap();
    let selected = select_layouts(&loaded, &[]).unwrap();
    let lib_dir = tempfile::tempdir().unwrap();
    live_pages::reset();
    let mut seen = 0;
    export_layouts(&loaded, &map, &selected, lib_dir.path(), |done| {
        assert_eq!(
            live_pages::stats().live,
            0,
            "page of {} still alive",
            done.layout.id
        );
        assert!(done.path.is_file());
        seen += 1;
    })
    .unwrap();
    let stats = live_pages::stats();
    assert_eq!(seen, 20);
    assert_eq!(stats.peak_live, 1, "{stats:?}");
    assert_eq!(stats.peak_items, biggest, "{stats:?}");
    assert_eq!(stats.live, 0, "{stats:?}");
}

#[test]
fn export_one_layout() {
    let ws = Workspace::new(FOREST);
    let path = ws.write_project(
        "forest",
        "contour_interval_m = 5.0",
        &layouts(&[("a", "A4", "auto"), ("b", "A3", "portrait")]),
    );
    let o = run("de", &["export", path.to_str().unwrap(), "--layout", "b"]);
    let err = stderr(&o);
    assert!(o.status.success(), "{err}");
    assert!(
        err.contains("b.pdf geschrieben") && err.contains("„Tatsächliche Größe“"),
        "{err}"
    );
    let out = ws.event().join("out");
    assert_eq!(files_in(&out), ["b.pdf"]);
    assert_page_mm(&out.join("b.pdf"), 297.0, 420.0);

    for (lang, word) in [("en", "no layout"), ("de", "kein Layout")] {
        let o = run(lang, &["export", path.to_str().unwrap(), "--layout", "zz"]);
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(2), "{err}");
        assert!(
            err.contains(word) && err.contains("zz") && err.contains("a, b"),
            "{lang}: {err}"
        );
    }
    assert_eq!(files_in(&out), ["b.pdf"]);
}

#[test]
fn export_with_a_view_goes_to_its_own_folder() {
    let ws = Workspace::new(FOREST);
    let path = ws.write_project(
        "forest",
        "contour_interval_m = 5.0",
        &layouts(&[("a", "A4", "auto")]),
    );
    let o = run(
        "en",
        &["export", path.to_str().unwrap(), "--view", "no-paths"],
    );
    let err = stderr(&o);
    assert!(o.status.success(), "{err}");
    let out = ws.event().join("out");
    // The views never replace the full sheets: they sit in a folder named after the canonical view.
    assert_eq!(files_in(&out), ["no-paths"]);
    assert_eq!(files_in(&out.join("no-paths")), ["a.pdf"]);
    let o = run(
        "en",
        &[
            "export",
            path.to_str().unwrap(),
            "--view",
            "no:505,506",
            "--view",
            "brown-only",
        ],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(files_in(&out.join("brown-only+no-505_506")), ["a.pdf"]);

    for (lang, word) in [("en", "is no view"), ("de", "ist keine Ansicht")] {
        let o = run(lang, &["export", path.to_str().unwrap(), "--view", "nope"]);
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(2), "{lang}: {err}");
        assert!(err.contains(word) && err.contains("nope"), "{lang}: {err}");
    }
}

#[test]
fn runs_from_other_cwd() {
    let ws = Workspace::new(FOREST);
    let rest = format!(
        "{}[[shared]]\nid = \"t\"\nkind = \"title_block\"\nlines = [\"1:{{print_scale}} {{contour_interval}}\"]\n\
         [shared.anchor]\nto = \"map_frame\"\ncorner = \"top_left\"\n{BAR}",
        layouts(&[("a4", "A4", "auto")])
    );
    let path = ws.write_project("forest", "contour_interval_m = 5.0", &rest);
    let elsewhere = tempfile::tempdir().unwrap();
    // An absolute project path from an unrelated folder.
    let o = command("en")
        .current_dir(elsewhere.path())
        .args(["export", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(files_in(&ws.event().join("out")), ["a4.pdf"]);
    assert!(files_in(elsewhere.path()).is_empty());
    // A relative project folder and a relative out dir from the workspace root.
    let o = command("en")
        .current_dir(ws.dir.path())
        .args(["export", "event", "--out-dir", "maps"])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(ws.dir.path().join("maps/a4.pdf").is_file());
    let o = command("en")
        .current_dir(ws.dir.path())
        .args(["check", "event"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
}

#[test]
fn export_disk_full() {
    let ws = Workspace::new(FOREST);
    let path = ws.write_project(
        "forest",
        "contour_interval_m = 5.0",
        &layouts(&[("a4", "A4", "auto")]),
    );
    for (lang, word) in [
        ("en", "not enough disk space"),
        ("de", "nicht genug Speicherplatz"),
    ] {
        let o = command(lang)
            .env(freemapper_print::output::FAKE_FREE_SPACE_ENV, "1000")
            .args(["export", path.to_str().unwrap()])
            .output()
            .unwrap();
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(1), "{err}");
        assert!(
            err.contains(word) && err.contains("a4.pdf"),
            "{lang}: {err}"
        );
        assert!(
            files_in(&ws.event().join("out")).is_empty(),
            "no PDF, no .part"
        );
    }
}

/// Names in `dir` that end in `.part`.
fn part_files_in(dir: &Path) -> Vec<String> {
    files_in(dir)
        .into_iter()
        .filter(|n| n.ends_with(".part"))
        .collect()
}

/// A link at the PDF's name is replaced by the new PDF; the file it pointed to stays as it was
/// (core ADR 0009, ADR 0041).
#[cfg(unix)]
#[test]
fn export_does_not_follow_a_link_at_the_target() {
    let ws = Workspace::new(FOREST);
    let path = ws.write_project(
        "forest",
        "contour_interval_m = 5.0",
        &layouts(&[("a4", "A4", "auto")]),
    );
    let outside = tempfile::tempdir().unwrap();
    let victim = outside.path().join("victim.txt");
    std::fs::write(&victim, "precious").unwrap();
    let out = ws.event().join("out");
    std::fs::create_dir(&out).unwrap();
    std::os::unix::fs::symlink(&victim, out.join("a4.pdf")).unwrap();
    // The name the partial file had up to 0.3.0, planted as a link too.
    std::os::unix::fs::symlink(&victim, out.join("a4.pdf.part")).unwrap();
    let o = run("en", &["export", path.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
    let written = std::fs::symlink_metadata(out.join("a4.pdf")).unwrap();
    assert!(written.file_type().is_file(), "{written:?}");
    assert!(
        std::fs::read(out.join("a4.pdf"))
            .unwrap()
            .starts_with(b"%PDF")
    );
}

/// Two exports in a row: no partial file is left, and a file at the old fixed partial-file name
/// (`a4.pdf.part`) is neither used nor removed.
#[test]
fn part_file_name_is_not_predictable() {
    let ws = Workspace::new(FOREST);
    let path = ws.write_project(
        "forest",
        "contour_interval_m = 5.0",
        &layouts(&[("a4", "A4", "auto")]),
    );
    let out = ws.event().join("out");
    std::fs::create_dir(&out).unwrap();
    let old_name = out.join("a4.pdf.part");
    std::fs::write(&old_name, "another run").unwrap();
    for _ in 0..2 {
        let o = run("en", &["export", path.to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
        assert_eq!(std::fs::read_to_string(&old_name).unwrap(), "another run");
        assert_eq!(part_files_in(&out), ["a4.pdf.part"]);
        assert!(
            std::fs::read(out.join("a4.pdf"))
                .unwrap()
                .starts_with(b"%PDF")
        );
    }
}

/// An `out` folder that is a link leading out of the project folder stops `init` and `export`
/// before anything is written, with a message that names the folder.
#[cfg(unix)]
#[test]
fn init_refuses_a_linked_out_folder() {
    let ws = Workspace::new(LUEBECK);
    let outside = tempfile::tempdir().unwrap();
    let out = ws.event().join("out");
    std::os::unix::fs::symlink(outside.path(), &out).unwrap();
    for (lang, word) in [
        ("en", "a link leads out of the project folder"),
        ("de", "Ein Link führt aus dem Projektordner hinaus"),
    ] {
        let o = run(
            lang,
            &[
                "init",
                ws.event().to_str().unwrap(),
                "--map",
                ws.map.to_str().unwrap(),
                "--kind",
                "sprint",
            ],
        );
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(1), "{lang}: {err}");
        assert!(
            err.contains(word) && err.contains(&out.display().to_string()),
            "{lang}: {err}"
        );
        assert!(!ws.project_file().exists(), "{lang}: no project file");
    }
    let path = ws.write_project(
        "sprint",
        "contour_interval_m = 2.0",
        &layouts(&[("a4", "A4", "auto")]),
    );
    for (lang, word) in [
        ("en", "a link leads out of the project folder"),
        ("de", "Ein Link führt aus dem Projektordner hinaus"),
    ] {
        let o = run(lang, &["export", path.to_str().unwrap()]);
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(1), "{lang}: {err}");
        assert!(
            err.contains(word) && err.contains(&out.display().to_string()),
            "{lang}: {err}"
        );
        assert!(
            files_in(outside.path()).is_empty(),
            "{lang}: nothing written"
        );
    }
}

/// The project folder reached under a second name (a link to it): an `--out-dir` given under the
/// other name is still the project's `out`, and a link there that leads out of the project stops
/// `export` like the default `out` does.
#[cfg(unix)]
#[test]
fn an_out_dir_under_another_name_of_the_project_is_checked() {
    let ws = Workspace::new(FOREST);
    ws.write_project(
        "forest",
        "contour_interval_m = 5.0",
        &layouts(&[("a4", "A4", "auto")]),
    );
    let outside = tempfile::tempdir().unwrap();
    let real = ws.event();
    let alias = ws.dir.path().join("alias");
    std::os::unix::fs::symlink(&real, &alias).unwrap();
    std::os::unix::fs::symlink(outside.path(), real.join("out")).unwrap();
    for (project, out_dir) in [
        (alias.join(FILE_NAME), real.join("out")),
        (real.join(FILE_NAME), alias.join("out")),
    ] {
        let o = run(
            "en",
            &[
                "export",
                project.to_str().unwrap(),
                "--out-dir",
                out_dir.to_str().unwrap(),
            ],
        );
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(1), "{project:?}: {err}");
        assert!(
            err.contains("a link leads out of the project folder"),
            "{project:?}: {err}"
        );
        assert!(files_in(outside.path()).is_empty(), "{project:?}");
    }
}

#[test]
fn export_needs_an_existing_out_dir() {
    let ws = Workspace::new(FOREST);
    let path = ws.write_project(
        "forest",
        "contour_interval_m = 5.0",
        &layouts(&[("a4", "A4", "auto")]),
    );
    let missing = ws.dir.path().join("nope");
    let o = run(
        "en",
        &[
            "export",
            path.to_str().unwrap(),
            "--out-dir",
            missing.to_str().unwrap(),
        ],
    );
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert!(stderr(&o).contains("does not exist"), "{}", stderr(&o));
    assert!(!missing.exists());
}

#[test]
fn missing_project_file_names_the_os_error_once() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("nothere.toml");
    for lang in ["en", "de"] {
        let o = run(lang, &["check", missing.to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(1));
        let err = stderr(&o);
        assert!(err.contains("nothere.toml"), "{err}");
        assert_eq!(err.matches("os error 2").count(), 1, "{err}");
    }
}

#[test]
fn unwritable_output_names_the_os_error_once() {
    let ws = Workspace::new(LUEBECK);
    let o = run(
        "en",
        &[
            "init",
            ws.event().to_str().unwrap(),
            "--map",
            ws.map.to_str().unwrap(),
        ],
    );
    assert!(o.status.success(), "{}", stderr(&o));
    // A folder where the PDF should go: renaming the finished file onto it fails.
    for id in ["a4", "a3"] {
        let blocked = ws.event().join("out").join(format!("{id}.pdf"));
        std::fs::create_dir_all(&blocked).unwrap();
        std::fs::write(blocked.join("x"), "x").unwrap();
    }
    let o = run("en", &["export", ws.event().to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains(".pdf"), "{err}");
    assert_eq!(err.matches("os error").count(), 1, "{err}");
}

#[test]
fn render_into_a_folder_names_the_os_error_once() {
    let ws = Workspace::new(LUEBECK);
    let blocked = ws.event().join("map.pdf");
    std::fs::create_dir_all(&blocked).unwrap();
    std::fs::write(blocked.join("x"), "x").unwrap();
    let args = [
        "render",
        ws.map.to_str().unwrap(),
        "--out",
        blocked.to_str().unwrap(),
    ];
    let o = run("en", &args);
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains("map.pdf"), "{err}");
    assert_eq!(err.matches("os error").count(), 1, "{err}");
}

#[test]
fn init_without_fit_warns_and_says_check_will_complain() {
    let ws = Workspace::new(LUEBECK);
    // Lübeck at 1:5000, no standard sprint scale: every sheet has a note.
    let text = std::fs::read_to_string(&ws.map).unwrap();
    let text = text.replacen(
        "<georeferencing scale=\"4000\"",
        "<georeferencing scale=\"5000\"",
        1,
    );
    std::fs::write(&ws.map, text).unwrap();
    for (lang, warning, next) in [
        (
            "en",
            "Warning: no A4 or A3 sheet",
            "until the layout changes",
        ),
        ("de", "Warnung: Weder auf A4", "bis das Layout geändert ist"),
    ] {
        let folder = ws.event().join(lang);
        let o = run(
            lang,
            &[
                "init",
                folder.to_str().unwrap(),
                "--map",
                ws.map.to_str().unwrap(),
                "--kind",
                "sprint",
            ],
        );
        let err = stderr(&o);
        assert!(o.status.success(), "{err}");
        assert!(err.contains(warning) && err.contains(next), "{lang}: {err}");
    }
}

// ---- courses ----

const LUEBECK_COURSES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../freemapper-print/tests/fixtures/courses/luebeck-sheets.xml"
);

/// A project on the Lübeck map with the two courses of `luebeck-sheets.xml`: `Kurz` on the first layout (no
/// assignment), `D/H 12` assigned to an A3 layout.
fn course_workspace() -> (Workspace, PathBuf) {
    let ws = Workspace::new(LUEBECK);
    std::fs::copy(LUEBECK_COURSES, ws.event().join("c.xml")).unwrap();
    let text = format!(
        "format = 1\n[event]\ntitle = \"Lübeck: Training\"\n[sources]\nmap = \"../maps/luebeck.omap\"\n\
         courses = \"c.xml\"\ncourse_y_axis = \"up\"\n[map]\nkind = \"sprint\"\ncontour_interval_m = 2.0\n{}\
         {}[[assignments]]\ncourse = \"D/H 12\"\nlayout = \"a3\"\n",
        BAR,
        layouts(&[("a4", "A4", "portrait"), ("a3", "A3", "landscape")])
    );
    std::fs::write(ws.project_file(), text).unwrap();
    let path = ws.project_file();
    (ws, path)
}

#[test]
fn export_course_filter_and_single_file() {
    let (ws, path) = course_workspace();
    let p = path.to_str().unwrap();
    let o = run("en", &["export", p]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(0), "{err}");
    let out = ws.event().join("out");
    assert_eq!(files_in(&out), ["D-H 12.pdf", "Kurz.pdf"]);
    assert_page_mm(&out.join("Kurz.pdf"), 210.0, 297.0);
    assert_page_mm(&out.join("D-H 12.pdf"), 420.0, 297.0);
    assert!(err.contains("for course \"Kurz\" on layout a4"), "{err}");
    assert!(err.contains("course \"Kurz\" has no assignment"), "{err}");
    // The notes of the course file come once, before the courses.
    assert_eq!(err.matches("not checked").count(), 1, "{err}");
    // --course picks courses; the rest stays as written.
    std::fs::remove_dir_all(&out).unwrap();
    let o = run("de", &["export", p, "--course", "D/H 12"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(files_in(&out), ["D-H 12.pdf"]);
    assert!(
        stderr(&o).contains("für Bahn „D/H 12“ auf Layout a3"),
        "{}",
        stderr(&o)
    );
    // One PDF with a page per course, named after the event title.
    let o = run("en", &["export", p, "--single-file"]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(0), "{err}");
    let single = "Lübeck- Training - alle Bahnen.pdf";
    assert_eq!(files_in(&out), ["D-H 12.pdf", single]);
    let pdf = std::fs::read(out.join(single)).unwrap();
    assert_eq!(pdf.windows(9).filter(|w| w == b"/MediaBox").count(), 2);
    assert!(pdf.windows(8).any(|w| w == b"/Count 2"));
    assert!(
        err.contains("Page 2, course \"D/H 12\"") && err.contains("with 2 pages"),
        "{err}"
    );
    // An unknown course is a usage error that lists the known ones.
    let o = run("en", &["export", p, "--course", "Lang"]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(2), "{err}");
    assert!(
        err.contains("\"Lang\"") && err.contains("\"Kurz\", \"D/H 12\""),
        "{err}"
    );
    // --layout exports the layout sheets without courses and cannot be combined with --course.
    std::fs::remove_dir_all(&out).unwrap();
    let o = run("en", &["export", p, "--layout", "a3"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(files_in(&out), ["a3.pdf"]);
    let o = run("en", &["export", p, "--layout", "a3", "--course", "Kurz"]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
}

#[test]
fn check_runs_per_course() {
    let (ws, path) = course_workspace();
    let o = run("en", &["check", path.to_str().unwrap()]);
    let err = stderr(&o);
    // No description box yet: every course has a note.
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(err.contains("Course \"Kurz\" on layout a4"), "{err}");
    assert!(err.contains("Course \"D/H 12\" on layout a3"), "{err}");
    assert!(err.contains("With notes: 2 of 2 courses, "), "{err}");
    assert!(err.contains("of 2 layout sheets."), "{err}");
    // Then the layout sheets without a course, as `export --layout` writes them (ruling R40).
    let course = err.find("Course \"D/H 12\" on layout a3").unwrap();
    let a4 = err.find("Layout a4:").expect("the layout sheet a4");
    let a3 = err.find("Layout a3:").expect("the layout sheet a3");
    assert!(course < a4 && a4 < a3, "{err}");
    let o = run("de", &["check", path.to_str().unwrap()]);
    assert!(
        stderr(&o).contains("Mit Hinweisen: 2 von 2 Bahnen, "),
        "{}",
        stderr(&o)
    );
    assert_eq!(files_in(&ws.event()), ["c.xml", FILE_NAME]);
}

#[test]
fn course_flags_need_a_course_file() {
    let ws = Workspace::new(LUEBECK);
    let path = ws.write_project("sprint", "", &layouts(&[("a4", "A4", "portrait")]));
    let o = run("en", &["export", path.to_str().unwrap(), "--single-file"]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(2), "{err}");
    assert!(err.contains("[sources] courses"), "{err}");
}

#[test]
fn nothing_to_export_writes_no_pdf() {
    // The only course offers alternative controls, so the reader leaves it out.
    let (ws, path) = course_workspace();
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<CourseData xmlns="http://www.orienteering.org/datastandard/3.0" iofVersion="3.0">
  <RaceCourseData>
    <Map><Scale>4000</Scale></Map>
    <Control type="Start"><Id>S1</Id><MapPosition x="-50" y="60" unit="mm"/></Control>
    <Control type="Control"><Id>31</Id><MapPosition x="20" y="-30" unit="mm"/></Control>
    <Control type="Control"><Id>32</Id><MapPosition x="100" y="-120" unit="mm"/></Control>
    <Control type="Finish"><Id>F1</Id><MapPosition x="60" y="20" unit="mm"/></Control>
    <Course>
      <Name>Wahl</Name>
      <CourseControl type="Start"><Control>S1</Control></CourseControl>
      <CourseControl type="Control"><Control>31</Control><Control>32</Control></CourseControl>
      <CourseControl type="Finish"><Control>F1</Control></CourseControl>
    </Course>
  </RaceCourseData>
</CourseData>
"#;
    std::fs::write(ws.event().join("c.xml"), xml).unwrap();
    for single in [false, true] {
        let mut args = vec!["export", path.to_str().unwrap()];
        if single {
            args.push("--single-file");
        }
        let o = run("en", &args);
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(0), "{err}");
        assert!(
            err.contains("\"Wahl\"") && err.contains("no PDF was written"),
            "{err}"
        );
        assert_eq!(files_in(&ws.event().join("out")), Vec::<String>::new());
    }
    // --json: the same case as one document with the message and no files.
    let o = run("en", &["export", path.to_str().unwrap(), "--json"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let doc = json_of(&o);
    assert_eq!(doc["version"], 1, "{doc}");
    assert_eq!(doc["files"].as_array().unwrap().len(), 0, "{doc}");
    assert!(
        doc["message"]
            .as_str()
            .unwrap()
            .contains("no PDF was written"),
        "{doc}"
    );
    assert!(doc.get("reminder").is_none(), "{doc}");
    assert_eq!(stderr(&o), "", "{}", stderr(&o));
}

// ---- courses in init, numbers accept ----

const LUEBECK_PPEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../freemapper-print/tests/fixtures/courses/luebeck-sheets.ppen"
);
const LUEBECK_NUMBERS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../freemapper-print/tests/fixtures/courses/luebeck-numbers.xml"
);

fn init_args(ws: &Workspace, courses: &str) -> Vec<String> {
    [
        "init",
        ws.event().to_str().unwrap(),
        "--map",
        ws.map.to_str().unwrap(),
        "--kind",
        "sprint",
        "--courses",
        courses,
    ]
    .map(String::from)
    .to_vec()
}

#[test]
fn init_with_ppen_proposes_layouts_and_assignments() {
    use freemapper_print::project::ElementKind;
    for (lang, scale_line, layout_word) in [
        ("en", "Print scales come from the course file", "Layout"),
        (
            "de",
            "Die Druckmaßstäbe stammen aus der Bahndatei",
            "Layout",
        ),
    ] {
        let ws = Workspace::new(LUEBECK);
        let ppen = ws.dir.path().join("luebeck.ppen");
        std::fs::copy(LUEBECK_PPEN, &ppen).unwrap();
        let o = run_owned(lang, &init_args(&ws, ppen.to_str().unwrap()));
        let err = stderr(&o);
        assert!(o.status.success(), "{err}");
        let loaded = project::load(&ws.project_file()).expect("the new file loads");
        let p = &loaded.project;
        assert_eq!(
            p.sources.courses.as_deref(),
            Some(Path::new("../luebeck.ppen"))
        );
        // Print scales 4000 (Kurz, and the course without an option) and 5000 (Lang).
        assert_eq!(p.layouts.len(), 2, "{err}");
        let at = |s: u32| p.layouts.iter().find(|l| l.print_scale == Some(s)).unwrap();
        let assigned = |c: &str| {
            p.assignments
                .iter()
                .find(|a| a.course == c)
                .map(|a| a.layout.as_str())
        };
        assert_eq!(assigned("Kurz"), Some(at(4000).id.as_str()));
        assert_eq!(assigned("Ohne Maßstab"), Some(at(4000).id.as_str()));
        assert_eq!(assigned("Lang"), Some(at(5000).id.as_str()));
        assert_ne!(at(4000).id, at(5000).id);
        assert_eq!(p.shared[0].lines[0], "{event} \u{b7} {course}");
        for l in &p.layouts {
            assert!(l.map_frame.crop, "{}", l.id);
            let boxes: Vec<_> = l
                .elements
                .iter()
                .filter(|e| e.kind == ElementKind::ControlDescriptions)
                .collect();
            assert_eq!(boxes.len(), 1, "{}", l.id);
            assert_eq!(boxes[0].cell_mm, None);
        }
        assert!(err.contains(scale_line), "{lang}: {err}");
        assert!(
            err.contains(layout_word) && err.contains(&at(5000).id),
            "{err}"
        );
        assert!(err.contains("\"Lang\"") || err.contains("„Lang“"), "{err}");
    }
}

#[test]
fn init_with_iof_xml_makes_one_layout_without_description_box() {
    let ws = Workspace::new(LUEBECK);
    let xml = ws.event().join("c.xml");
    std::fs::copy(LUEBECK_COURSES, &xml).unwrap();
    let o = run_owned("en", &init_args(&ws, xml.to_str().unwrap()));
    let err = stderr(&o);
    assert!(o.status.success(), "{err}");
    let p = project::load(&ws.project_file()).unwrap().project;
    assert_eq!(p.sources.courses.as_deref(), Some(Path::new("c.xml")));
    assert_eq!(p.layouts.len(), 1);
    assert_eq!(p.layouts[0].print_scale, Some(4000));
    // With a course file the id names the scale, also when there is only one.
    assert!(p.layouts[0].id.ends_with("-4000"), "{}", p.layouts[0].id);
    assert!(p.layouts[0].elements.is_empty());
    // Without a description box, only the title block names the course on the sheet.
    assert_eq!(p.shared[0].lines[0], "{event} \u{b7} {course}");
    assert!(err.contains("IOF XML"), "{err}");
    // The course file as the project names it, not its absolute path.
    assert!(err.contains("Read the course file c.xml:"), "{err}");
}

#[test]
fn init_takes_the_event_date_and_organiser_from_the_iof_xml() {
    let ws = Workspace::new(LUEBECK);
    let xml = ws.event().join("c.xml");
    let text = std::fs::read_to_string(LUEBECK_COURSES).unwrap().replace(
        "</Event>",
        "<StartTime><Date>2027-05-15</Date></StartTime><Organiser><Name>OC Beispiel</Name></Organiser></Event>",
    );
    std::fs::write(&xml, text).unwrap();
    let o = run_owned("en", &init_args(&ws, xml.to_str().unwrap()));
    assert!(o.status.success(), "{}", stderr(&o));
    let p = project::load(&ws.project_file()).unwrap().project;
    let date = p.event.date.expect("the date comes from the course file");
    assert_eq!((date.year, date.month, date.day), (2027, 5, 15));
    assert_eq!(p.event.organiser.as_deref(), Some("OC Beispiel"));
    // A course file without both leaves them unset.
    let ws = Workspace::new(LUEBECK);
    let xml = ws.event().join("c.xml");
    std::fs::copy(LUEBECK_COURSES, &xml).unwrap();
    let o = run_owned("en", &init_args(&ws, xml.to_str().unwrap()));
    assert!(o.status.success(), "{}", stderr(&o));
    let p = project::load(&ws.project_file()).unwrap().project;
    assert_eq!((p.event.date, p.event.organiser), (None, None));
}

#[test]
fn init_with_a_course_file_that_does_not_fit_writes_nothing() {
    let ws = Workspace::new(LUEBECK);
    let xml = ws.event().join("c.xml");
    let text = std::fs::read_to_string(LUEBECK_COURSES)
        .unwrap()
        .replace("<Scale>4000</Scale>", "<Scale>5000</Scale>");
    std::fs::write(&xml, text).unwrap();
    let folder = ws.dir.path().join("new-event");
    let o = run(
        "en",
        &[
            "init",
            folder.to_str().unwrap(),
            "--map",
            ws.map.to_str().unwrap(),
            "--kind",
            "sprint",
            "--courses",
            xml.to_str().unwrap(),
        ],
    );
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(
        err.contains("1:5000") && err.contains("course file"),
        "{err}"
    );
    assert!(!folder.exists(), "{err}");
}

/// A project with the conflicting course of `luebeck-numbers.xml`, comments around the tables, and a
/// layout of the same name nowhere else.
fn numbers_workspace() -> (Workspace, PathBuf, String) {
    let ws = Workspace::new(LUEBECK);
    std::fs::copy(LUEBECK_NUMBERS, ws.event().join("c.xml")).unwrap();
    let text = "# My event, kept by hand\nformat = 1\n[event]\ntitle = \"Eng\" # the title\n\
                [sources]\nmap = \"../maps/luebeck.omap\"\ncourses = \"c.xml\"\ncourse_y_axis = \"up\"\n\
                [map]\nkind = \"sprint\"\ncontour_interval_m = 2.0\n\n# The only layout\n\
                [[layouts]]\nid = \"a3\"\npaper = \"A3\"\n# end of file comment\n"
        .to_string();
    std::fs::write(ws.project_file(), &text).unwrap();
    let path = ws.project_file();
    (ws, path, text)
}

/// The correction remembers the position of the file measured from the standard, so `check` finds it unchanged
/// although the file has larger circles and numbers.
#[test]
fn a_correction_accepted_under_appearance_settings_is_not_stale() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/examples/luebeck-competition-courses");
    let ws = tempfile::tempdir().unwrap();
    for name in ["luebeck.omap", "freemapper-print.toml"] {
        std::fs::copy(dir.join(name), ws.path().join(name)).unwrap();
    }
    let plain = "<course-appearance />";
    let own = "<course-appearance control-circle-size-ratio=\"1.2\" number-size-ratio=\"1.5\" />";
    let text = std::fs::read_to_string(dir.join("courses.ppen")).unwrap();
    assert!(text.contains(plain));
    std::fs::write(ws.path().join("courses.ppen"), text.replace(plain, own)).unwrap();
    let p = ws.path().to_str().unwrap();
    let accept = [
        "numbers",
        "accept",
        p,
        "--course",
        "A",
        "--control",
        "32",
        "--sheet",
    ];
    let o = run(
        "en",
        &[&accept[..], &["--direction", "90", "--gap", "2"]].concat(),
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let loaded = project::load(&ws.path().join("freemapper-print.toml")).unwrap();
    assert!(loaded.project.numbers.last().unwrap().base_seen.is_some());
    let o = run("en", &["check", p, "--json"]);
    let json = String::from_utf8(o.stdout).unwrap();
    assert!(json.contains("\"course_appearance\""), "{json}");
    assert!(!json.contains("stale_changed_base"), "{json}");
}

/// The kinds of the notes in `check --json` for the Lübeck courses with `edits` applied to the course file.
fn description_notes(edits: &[(&str, &str)], columns: Option<&str>) -> (Option<i32>, String) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/examples/luebeck-competition-courses");
    let ws = tempfile::tempdir().unwrap();
    for name in ["luebeck.omap", "freemapper-print.toml"] {
        std::fs::copy(dir.join(name), ws.path().join(name)).unwrap();
    }
    let mut text = std::fs::read_to_string(dir.join("courses.ppen"))
        .unwrap()
        .replace("\r\n", "\n");
    for (from, to) in edits {
        assert!(text.contains(from), "{from}");
        text = text.replacen(from, to, 1);
    }
    std::fs::write(ws.path().join("courses.ppen"), text).unwrap();
    let p = ws.path().to_str().unwrap();
    if let Some(n) = columns {
        let set = ["descriptions", "set", p, "--course", "C", "--columns", n];
        let o = run("en", &set);
        if o.status.code() != Some(0) {
            return (o.status.code(), stderr(&o));
        }
        let file = std::fs::read_to_string(ws.path().join("freemapper-print.toml")).unwrap();
        assert!(file.contains(&format!("columns = {n}")), "{file}");
        assert!(
            stderr(&o).contains(&format!("{n} columns")),
            "{}",
            stderr(&o)
        );
    }
    let o = run("en", &["check", p, "--json"]);
    let json = String::from_utf8(o.stdout).unwrap();
    (o.status.code(), json)
}

#[test]
fn check_names_description_texts_it_cannot_use() {
    let event = "<descriptions lang=\"de\" />";
    let own = |lang: &str| {
        format!(
            "{event}\n    <custom-symbol-text iof-2004-ref=\"5.11\" show-key=\"true\">\n      \
             <text lang=\"{lang}\">Speicher</text>\n    </custom-symbol-text>"
        )
    };
    let (_, plain) = description_notes(&[], None);
    assert!(!plain.contains("description_text"), "{plain}");
    let (_, german) = description_notes(&[(event, &own("de"))], None);
    assert!(!german.contains("description_text"), "{german}");
    // An info: the exit code is the one of the file without own texts.
    let (code, _) = description_notes(&[], None);
    let (with, english) = description_notes(&[(event, &own("en"))], None);
    assert!(
        english.contains("\"description_text_language\""),
        "{english}"
    );
    assert!(english.contains("5.11"), "{english}");
    assert_eq!(with, code);
    // A text over the reader's limit costs the texts only; the courses still print.
    let code = "<code>51</code>";
    let long = format!(
        "{code}\n    <description-text>{}</description-text>",
        "x".repeat(10_001)
    );
    let (exit, unread) = description_notes(&[(code, &long)], None);
    assert_eq!(exit, Some(1));
    assert!(unread.contains("\"description_texts_unread\""), "{unread}");
    assert!(unread.contains("\"needs_attention\":true"), "{unread}");
}

/// Width of the box of course C in cells, with `element` lines in every description element, the `kind` of course C
/// in the course file and `set` as arguments of `descriptions set`.
fn box_width(element: &str, kind: &str, set: &[&str]) -> f64 {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/examples/luebeck-competition-courses");
    let ws = tempfile::tempdir().unwrap();
    std::fs::copy(dir.join("luebeck.omap"), ws.path().join("luebeck.omap")).unwrap();
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    let head = "kind = \"control_descriptions\"";
    let toml = read("freemapper-print.toml");
    assert!(toml.contains(head));
    std::fs::write(
        ws.path().join("freemapper-print.toml"),
        toml.replace(head, &format!("{head}\n{element}")),
    )
    .unwrap();
    let ppen = read("courses.ppen");
    let from = "<options print-scale=\"3000\" description-kind=\"symbols\"";
    assert!(ppen.contains(from));
    let to = from.replace("symbols", kind);
    std::fs::write(ws.path().join("courses.ppen"), ppen.replace(from, &to)).unwrap();
    let p = ws.path().to_str().unwrap();
    let o = run(
        "en",
        &[&["descriptions", "set", p, "--course", "C"], set].concat(),
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let o = run("en", &["check", p, "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let courses = v["courses"].as_array().unwrap();
    let c = courses.iter().find(|c| c["course"] == "C").unwrap();
    let d = &c["description"];
    d["rect_mm"]["width"].as_f64().unwrap() / d["cell_mm"].as_f64().unwrap()
}

#[test]
fn the_form_of_the_box_comes_from_row_element_and_course_file() {
    let small = ["--cell-mm", "4"];
    let two = ["--cell-mm", "4", "--columns", "2"];
    for (element, kind, set, cells) in [
        ("", "symbols", &small[..], 8.05),
        ("", "text", &small, 8.05),
        ("", "symbols-and-text", &small, 13.05),
        ("content = \"symbols\"", "symbols-and-text", &small, 8.05),
        ("content = \"symbols_and_text\"", "symbols", &small, 13.05),
        ("columns = 3", "symbols", &small, 25.25),
        ("columns = 3", "symbols", &two, 16.65),
    ] {
        let width = box_width(element, kind, set);
        assert!(
            (width - cells).abs() < 0.01,
            "{element} {kind} {set:?}: {width}"
        );
    }
}

#[test]
fn a_file_with_texts_alone_has_descriptions() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/examples/luebeck-competition-courses");
    let ppen = std::fs::read_to_string(dir.join("courses.ppen")).unwrap();
    let ppen: String = ppen
        .lines()
        .filter(|l| !l.trim_start().starts_with("<description "))
        .map(|l| format!("{l}\n"))
        .collect();
    let check = |text: &str| -> String {
        let ws = tempfile::tempdir().unwrap();
        for name in ["luebeck.omap", "freemapper-print.toml"] {
            std::fs::copy(dir.join(name), ws.path().join(name)).unwrap();
        }
        let code = "<code>51</code>";
        assert!(ppen.contains(code));
        let own = format!("{code}<description-text>{text}</description-text>");
        std::fs::write(ws.path().join("courses.ppen"), ppen.replace(code, &own)).unwrap();
        let o = run("en", &["check", ws.path().to_str().unwrap(), "--json"]);
        String::from_utf8(o.stdout).unwrap()
    };
    // Purple Pen may write an empty text; it says nothing, so the sheet has no box and says why.
    let empty = check("");
    assert!(empty.contains("\"course_no_descriptions\""), "{empty}");
    assert!(empty.contains("\"no_description_box\""), "{empty}");
    let text = check("Am Tor");
    assert!(!text.contains("\"course_no_descriptions\""), "{text}");
}

#[test]
fn descriptions_set_takes_columns() {
    let width = |columns: Option<&str>| -> f64 {
        let (_, json) = description_notes(&[], columns);
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let courses = v["courses"].as_array().unwrap();
        let c = courses.iter().find(|c| c["course"] == "C").unwrap();
        let d = &c["description"];
        d["rect_mm"]["width"].as_f64().unwrap() / d["cell_mm"].as_f64().unwrap()
    };
    assert!((width(Some("2")) - 16.65).abs() < 0.01);
    assert!((width(Some("3")) - 25.25).abs() < 0.01);
    for bad in ["0", "5"] {
        let (code, err) = description_notes(&[], Some(bad));
        assert_eq!(code, Some(2), "{err}");
        assert!(err.contains("--columns") && err.contains("1 to 4"), "{err}");
    }
}

#[test]
fn check_lists_number_conflicts_with_proposals() {
    let (_ws, path, _) = numbers_workspace();
    let p = path.to_str().unwrap();
    let o = run("en", &["check", p]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(
        err.contains("the number of control 31 covers the symbol of control 32"),
        "{err}"
    );
    assert!(
        err.contains("A free position is direction 307.9° with a gap of 0.5 mm"),
        "{err}"
    );
    assert!(err.contains("numbers accept"), "{err}");
    let o = run("de", &["check", p]);
    let err = stderr(&o);
    assert!(
        err.contains("Die Nummer von Posten 31 überdeckt das Symbol von Posten 32")
            || err.contains("überdeckt die Nummer von Posten 31 das Symbol von Posten 32"),
        "{err}"
    );
    assert!(
        err.contains("Richtung 307,9° mit 0,5 mm Abstand") && err.contains("numbers accept"),
        "{err}"
    );
}

#[test]
fn numbers_accept_appends_and_keeps_comments() {
    let (_ws, path, old) = numbers_workspace();
    let p = path.to_str().unwrap();
    // The proposal of `check`, for the sheet.
    let o = run(
        "en",
        &[
            "numbers",
            "accept",
            p,
            "--course",
            "Eng",
            "--control",
            "31",
            "--sheet",
        ],
    );
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(0), "{err}");
    let new = std::fs::read_to_string(&path).unwrap();
    assert!(
        new.starts_with(&old),
        "everything before is unchanged:\n{new}"
    );
    let loaded = project::load(&path).unwrap();
    let n = &loaded.project.numbers;
    assert_eq!(n.len(), 1, "{new}");
    assert_eq!(n[0].control, "31");
    assert_eq!(n[0].course.as_deref(), Some("Eng"));
    assert_eq!(n[0].layout, None);
    assert_eq!(n[0].direction, 307.9);
    assert_eq!(n[0].gap_mm, Some(0.5));
    // Control 31 has a position in the course file, so the correction remembers it.
    assert!(n[0].base_seen.is_some(), "{new}");
    assert!(err.contains("\"Eng\"") && err.contains("31"), "{err}");
    // The conflict is gone.
    let o = run("en", &["check", p]);
    assert!(!stderr(&o).contains("covers the symbol"), "{}", stderr(&o));
    // A layout-wide correction with values of its own is rounded: 0.1° and 0.01 mm. Control 32 has no
    // position in the file, so there is no base to remember.
    let before = std::fs::read_to_string(&path).unwrap();
    let o = run(
        "de",
        &[
            "numbers",
            "accept",
            p,
            "--course",
            "Eng",
            "--control",
            "32",
            "--layout-wide",
            "--direction",
            "90.04",
            "--gap",
            "1.236",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let new = std::fs::read_to_string(&path).unwrap();
    assert!(new.starts_with(&before));
    let loaded = project::load(&path).unwrap();
    let n = &loaded.project.numbers[1];
    assert_eq!(n.control, "32");
    assert_eq!(n.layout.as_deref(), Some("a3"));
    assert_eq!(n.course, None);
    assert_eq!(n.direction, 90.0);
    assert_eq!(n.gap_mm, Some(1.24));
    assert_eq!(n.base_seen, None);
    assert!(stderr(&o).contains("Layout a3"), "{}", stderr(&o));
}

/// The project file is a link to a file elsewhere: `numbers accept` writes a regular file at the
/// project path, with the permissions of the file the link pointed to, and leaves that file as
/// it was (ruling R1, ADR 0041).
#[cfg(unix)]
#[test]
fn numbers_accept_replaces_a_link_instead_of_writing_through_it() {
    use std::os::unix::fs::PermissionsExt as _;
    let (_ws, path, old) = numbers_workspace();
    let elsewhere = tempfile::tempdir().unwrap();
    let real = elsewhere.path().join("real.toml");
    std::fs::rename(&path, &real).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o640)).unwrap();
    std::os::unix::fs::symlink(&real, &path).unwrap();
    let o = run(
        "en",
        &[
            "numbers",
            "accept",
            path.to_str().unwrap(),
            "--course",
            "Eng",
            "--control",
            "31",
            "--sheet",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(std::fs::read_to_string(&real).unwrap(), old);
    let meta = std::fs::symlink_metadata(&path).unwrap();
    assert!(meta.file_type().is_file(), "{meta:?}");
    assert_eq!(meta.permissions().mode() & 0o777, 0o640);
    let new = std::fs::read_to_string(&path).unwrap();
    assert!(
        new.starts_with(&old) && new.contains("[[numbers]]"),
        "{new}"
    );
    assert!(part_files_in(path.parent().unwrap()).is_empty());
    assert!(part_files_in(elsewhere.path()).is_empty());
}

#[test]
fn numbers_accept_refuses_duplicate() {
    let (_ws, path, _) = numbers_workspace();
    let p = path.to_str().unwrap();
    let args = [
        "numbers",
        "accept",
        p,
        "--course",
        "Eng",
        "--control",
        "31",
        "--sheet",
    ];
    assert_eq!(run("en", &args).status.code(), Some(0));
    let done = std::fs::read_to_string(&path).unwrap();
    for (lang, hint) in [
        ("en", "Edit the file"),
        ("de", "Ändern Sie sie in der Datei"),
    ] {
        let o = run(lang, &args);
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(2), "{err}");
        assert!(err.contains(hint) && err.contains("31"), "{lang}: {err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), done);
    }
    // No conflict at control 32, so no proposal to take.
    let o = run(
        "en",
        &[
            "numbers",
            "accept",
            p,
            "--course",
            "Eng",
            "--control",
            "32",
            "--sheet",
        ],
    );
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(2), "{err}");
    assert!(err.contains("no proposal"), "{err}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), done);
    // An unknown course and a gap outside the limit are usage errors too.
    let o = run(
        "en",
        &[
            "numbers",
            "accept",
            p,
            "--course",
            "Nope",
            "--control",
            "31",
            "--sheet",
        ],
    );
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    let o = run(
        "en",
        &[
            "numbers",
            "accept",
            p,
            "--course",
            "Eng",
            "--control",
            "32",
            "--sheet",
            "--direction",
            "10",
            "--gap",
            "11",
        ],
    );
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), done);
}

#[test]
fn numbers_accept_restores_the_file_when_it_no_longer_loads() {
    let (_ws, path, old) = numbers_workspace();
    // An inline `numbers` array makes the appended table a duplicate key.
    let broken = format!("numbers = []\n{old}");
    // `numbers = []` must sit in the top-level table, which the head already is.
    std::fs::write(&path, &broken).unwrap();
    let o = run(
        "en",
        &[
            "numbers",
            "accept",
            path.to_str().unwrap(),
            "--course",
            "Eng",
            "--control",
            "31",
            "--sheet",
        ],
    );
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
}

#[test]
fn check_reports_y_up_and_stale() {
    let ws = Workspace::new(LUEBECK);
    std::fs::copy(LUEBECK_COURSES, ws.event().join("c.xml")).unwrap();
    let text = format!(
        "format = 1\n[event]\ntitle = \"T\"\n[sources]\nmap = \"../maps/luebeck.omap\"\ncourses = \"c.xml\"\n\
         [map]\nkind = \"sprint\"\ncontour_interval_m = 2.0\n{BAR}{}\
         [[assignments]]\ncourse = \"Weg\"\nlayout = \"a4\"\n\
         [[numbers]]\ncontrol = \"99\"\ncourse = \"Kurz\"\ndirection = 10.0\n",
        layouts(&[("a4", "A4", "portrait")])
    );
    std::fs::write(ws.project_file(), text).unwrap();
    let p = ws.project_file();
    let p = p.to_str().unwrap();
    let o = run("en", &["check", p]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(err.contains("y axis points up"), "{err}");
    assert!(err.contains("assigns course \"Weg\""), "{err}");
    assert!(
        err.contains("number of control 99 for course \"Kurz\""),
        "{err}"
    );
    let o = run("de", &["check", p]);
    let err = stderr(&o);
    assert!(
        err.contains("y-Achse der Bahndatei zeigt nach oben"),
        "{err}"
    );
    assert!(err.contains("Bahn „Weg“"), "{err}");
    assert!(err.contains("Posten 99 für Bahn „Kurz“"), "{err}");
}

#[test]
fn numbers_accept_layout_wide_needs_a_proposal_free_for_every_course() {
    // Ruling R39. Eng2 visits 31 too, with control 33 where Eng's proposal for 31 (direction 307.9°) puts the
    // number: layout-wide, the proposal would move a conflict onto Eng2's sheet.
    let (ws, path, old) = numbers_workspace();
    let xml = std::fs::read_to_string(LUEBECK_NUMBERS).unwrap().replace(
        "    </Course>\n",
        "    </Course>\n    <Course>\n      <Name>Eng2</Name>\n      \
         <CourseControl type=\"Start\"><Control>S1</Control></CourseControl>\n      \
         <CourseControl type=\"Control\"><Control>31</Control></CourseControl>\n      \
         <CourseControl type=\"Control\"><Control>33</Control></CourseControl>\n      \
         <CourseControl type=\"Finish\"><Control>F1</Control></CourseControl>\n    </Course>\n",
    );
    let xml = xml.replace(
        "    <Control type=\"Finish\">",
        "    <Control type=\"Control\"><Id>33</Id><MapPosition x=\"23.5\" y=\"-35\" unit=\"mm\"/></Control>\n    \
         <Control type=\"Finish\">",
    );
    std::fs::write(ws.event().join("c.xml"), xml).unwrap();
    let p = path.to_str().unwrap();
    let accept = |lang: &str, scope: &str| {
        run(
            lang,
            &[
                "numbers",
                "accept",
                p,
                "--course",
                "Eng",
                "--control",
                "31",
                scope,
            ],
        )
    };
    for lang in ["en", "de"] {
        let o = accept(lang, "--layout-wide");
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(2), "{err}");
        assert!(err.contains("Eng2") && err.contains("--sheet"), "{err}");
        assert!(err.contains("--direction"), "{err}");
        // The row that --sheet writes also counts for other variations and for courses of the same name.
        let (alone, others) = match lang {
            "de" => ("allein", "andere Bahnen gleichen Namens"),
            _ => ("alone", "other courses of the same name"),
        };
        assert!(!err.contains(alone) && err.contains(others), "{err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), old);
    }
    // For the course it is taken.
    let o = accept("en", "--sheet");
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    // With values of its own, layout-wide is the user's call.
    let o = run(
        "en",
        &[
            "numbers",
            "accept",
            p,
            "--course",
            "Eng2",
            "--control",
            "31",
            "--layout-wide",
            "--direction",
            "120",
            "--gap",
            "0.5",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
}

#[test]
fn numbers_accept_layout_wide_takes_a_proposal_free_everywhere() {
    let (_ws, path, _) = numbers_workspace();
    let p = path.to_str().unwrap();
    let o = run(
        "en",
        &[
            "numbers",
            "accept",
            p,
            "--course",
            "Eng",
            "--control",
            "31",
            "--layout-wide",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let loaded = project::load(&path).unwrap();
    assert_eq!(loaded.project.numbers[0].layout.as_deref(), Some("a3"));
    let o = run("en", &["check", p]);
    assert!(!stderr(&o).contains("covers the symbol"), "{}", stderr(&o));
}

/// The Viktoriapark example in a temp dir: its project, map and `.ppen`, with `extra` appended to the project
/// file (which ends in the assignment of the course "Training").
fn viktoriapark_with(extra: &str) -> (tempfile::TempDir, PathBuf) {
    let example = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/examples/berlin-viktoriapark-training");
    let dir = tempfile::tempdir().unwrap();
    for name in [
        FILE_NAME,
        "berlin-viktoriapark.omap",
        "freemapper.toml",
        "training.ppen",
    ] {
        std::fs::copy(example.join(name), dir.path().join(name)).unwrap();
    }
    let path = dir.path().join(FILE_NAME);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.trim_end().ends_with("layout = \"a4-4000\""), "{text}");
    std::fs::write(&path, format!("{text}{extra}")).unwrap();
    (dir, path)
}

#[test]
fn check_counts_mask_warnings_but_not_mask_infos() {
    let square = |r: i64| format!("[[[[-{r}, -{r}], [{r}, -{r}], [{r}, {r}], [-{r}, {r}]]]]");
    let far = "[[[[900000, 900000], [900100, 900000], [900100, 900100], [900000, 900100]]]]";
    // The example passes; a mask far from the course and a mask no course uses only inform.
    let (_dir, path) = viktoriapark_with("");
    let o = run("en", &["check", path.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let extra = format!(
        "mask = \"far\"\n[[masks]]\nid = \"far\"\npolygons = {far}\n[[masks]]\nid = \"spare\"\npolygons = {}\n",
        square(10)
    );
    let (_dir, path) = viktoriapark_with(&extra);
    for (lang, covers, unused) in [
        (
            "en",
            "Info: the mask \"far\" hides nothing",
            "Info: no course uses the mask \"spare\"",
        ),
        (
            "de",
            "Zur Information: Die Abdeckung „far“ verbirgt",
            "Zur Information: Keine Bahn nutzt die Abdeckung „spare“",
        ),
    ] {
        let o = run(lang, &["check", path.to_str().unwrap()]);
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(0), "{err}");
        assert!(err.contains(covers), "{err}");
        assert_eq!(err.matches(unused).count(), 1, "once per run: {err}");
    }
    // A mask over the whole map is a warning, for the frame and for every control.
    let extra = format!(
        "mask = \"all\"\n[[masks]]\nid = \"all\"\npolygons = {}\n",
        square(1_000_000)
    );
    let (_dir, path) = viktoriapark_with(&extra);
    let o = run("en", &["check", path.to_str().unwrap()]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(
        err.contains("Note: the mask \"all\" hides the whole map frame of course \"Training\""),
        "{err}"
    );
    // The start and the finish by kind, the controls by code, with "and" as masks window lists them.
    assert!(
        err.contains(
            "Note: on the sheet of course \"Training\", the start, controls 34, 52, 45, 58, 36, 56, 61, 43, 39, 35 \
             and 49 and the finish lie where the mask hides the map, so runners find no map there."
        ),
        "{err}"
    );
    assert!(!err.contains("STA1") && !err.contains("FIN1"), "{err}");
    let o = run("de", &["check", path.to_str().unwrap()]);
    let err = stderr(&o);
    assert!(
        err.contains(
            "Hinweis: Auf dem Blatt der Bahn „Training“ liegen der Start, die Posten 34, 52, 45, 58, 36, 56, 61, 43, \
             39, 35 und 49 und das Ziel dort, wo die Abdeckung die Karte verbirgt."
        ) && err.contains("Mit Hinweisen: 1 von 1 Bahn, 0 von 1 Layoutblatt."),
        "{err}"
    );
    // The PDF is written all the same.
    let o = run("en", &["export", path.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
}

#[test]
fn check_folds_idle_white_outs_and_names_white_outs_by_number() {
    // Three white-outs of the course file far outside the frame, for all courses.
    let (dir, path) = viktoriapark_with("");
    let ppen = dir.path().join("training.ppen");
    let text = std::fs::read_to_string(&ppen).unwrap();
    let specials: String = (0..3)
        .map(|i| {
            let x = 900 + 100 * i;
            format!(
                "<special-object id=\"{}\" kind=\"white-out\"><location x=\"{x}\" y=\"900\" />\
                 <location x=\"{}\" y=\"900\" /><location x=\"{}\" y=\"950\" />\
                 <courses all=\"true\" /></special-object>\n",
                100 + i,
                x + 50,
                x + 50
            )
        })
        .collect();
    std::fs::write(
        &ppen,
        text.replace(
            "</course-scribe-event>",
            &format!("{specials}</course-scribe-event>"),
        ),
    )
    .unwrap();
    let p = path.to_str().unwrap();
    let o = run("en", &["check", p]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(0), "{err}");
    let line = "Info: in the map frame of course \"Training\", the 3 white-out areas whiteout-100, whiteout-101 \
                and whiteout-102 of the course file hide nothing.";
    assert_eq!(err.matches(line).count(), 1, "{err}");
    assert!(
        !err.contains("by number") && !err.contains("takes the place"),
        "{err}"
    );
    // A [[masks]] table standing in for the second white-out: its own line, and the line that names the area.
    let mut project = std::fs::read_to_string(&path).unwrap();
    project.push_str(
        "\n[[masks]]\nid = \"whiteout-101\"\npolygons = [[[[800, 800], [850, 800], [850, 850]]]]\n",
    );
    std::fs::write(&path, &project).unwrap();
    let o = run("de", &["check", p]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(
        err.contains(
            "Zur Information: Auf dem Blatt der Bahn „Training“ tritt die Tabelle [[masks]] mit der ID whiteout-101 \
             an die Stelle der Abdeckfläche aus der Bahndatei, die um 1025, 925 liegt (Karten-mm, y nach oben)."
        ),
        "{err}"
    );
    assert!(
        err.contains("Zur Information: Die Abdeckung „whiteout-101“ verbirgt im Kartenausschnitt der Bahn „Training“ nichts.")
            && err.contains(
                "Im Kartenausschnitt der Bahn „Training“ verbergen die 2 Abdeckflächen whiteout-100 und whiteout-102 \
                 aus der Bahndatei nichts."
            ),
        "{err}"
    );
}

// ---- masks window, masks corridor (ADR 0047) ----

#[test]
fn masks_window_appends_and_keeps_comments() {
    // Viktoriapark ends in the assignment of "Training", which gets the mask in its own table.
    let (_dir, path) = viktoriapark_with("");
    let old = std::fs::read_to_string(&path).unwrap();
    let p = path.to_str().unwrap();
    let o = run(
        "en",
        &[
            "masks",
            "window",
            p,
            "--course",
            "Training",
            "--radius-for",
            "45=20",
            "--assign",
        ],
    );
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(0), "{err}");
    let new = std::fs::read_to_string(&path).unwrap();
    // The line goes right after the header of the assignment; the rest stays as it was.
    let expected = old.replacen(
        "[[assignments]]\ncourse = \"Training\"",
        "[[assignments]]\nmask = \"window-Training\"\ncourse = \"Training\"",
        1,
    );
    assert_ne!(expected, old);
    assert!(new.starts_with(&expected), "{new}");
    // The comment names the gap and the windows it made smaller (ADR 0063): 45 and 58 lie 16.75 mm apart, so the
    // 20 mm asked for 45 and the 15 mm of 58 shrink in proportion, and the line about 45's own radius gives way.
    assert!(
        new.contains("# Windows of 15 mm radius on paper at 1:4000 around ")
            && new.contains("at least 3 mm")
            && new.contains(
                "# Control 45 has a window of 7.86 mm radius instead of 20 mm, to keep the gap.\n"
            )
            && new.contains(
                "# The finish has a window of 13.31 mm radius instead of 15 mm, to keep the gap.\n[[masks]]\n"
            )
            && !new.contains("Control 45 has a window of 20 mm radius."),
        "{new}"
    );
    let loaded = project::load(&path).unwrap();
    let mask = &loaded.project.masks[0];
    assert_eq!(mask.id, "window-Training");
    let a = &loaded.project.assignments[0];
    assert_eq!(a.mask.as_deref(), Some("window-Training"));
    // The start and the finish get their windows by default, named by kind (ruling R13).
    assert!(
        err.contains("Added the mask \"window-Training\"")
            && err.contains(
                "13 windows of 15 mm radius on paper at 1:4000 around the start, controls 34, 52, 45, 58, 36, 56, \
                 61, 43, 39, 35 and 49 and the finish of course \"Training\", at least 3 mm apart."
            )
            && err.contains(
                "Control 45 has a window of 7.86 mm radius instead of 20 mm, to keep the gap.\n\
                 Control 58 has a window of 5.89 mm radius instead of 15 mm, to keep the gap."
            )
            && err.contains("The start has a window of 13.83 mm radius instead of 15 mm")
            && !err.contains("Control 45 has a window of 20 mm radius.")
            && !err.contains("no window")
            && err.contains("Course \"Training\" prints with it now, on layout a4-4000.")
            && err.contains("Run check"),
        "{err}"
    );
    assert!(
        new.contains("around the start, controls 34, 52,") && !new.contains("STA1"),
        "{new}"
    );
    // check finds every stop in a window.
    let o = run("en", &["check", p]);
    let err = stderr(&o);
    assert!(!err.contains("where the mask hides the map"), "{err}");
    // In German, without start and finish, a second mask by its own id: the controls 1 and 2 by number.
    let (_dir, path) = viktoriapark_with("");
    let p = path.to_str().unwrap();
    let o = run(
        "de",
        &[
            "masks",
            "window",
            p,
            "--course",
            "Training",
            "--controls",
            "1-2",
            "--radius",
            "12.5",
            "--no-start",
            "--no-finish",
            "--id",
            "fenster",
        ],
    );
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(
        err.contains("Abdeckung „fenster“ in")
            && err.contains("2 Fenster mit 12,5 mm Radius auf dem Papier bei 1:4000")
            && err.contains("um die Posten 34 und 52 der Bahn „Training“, mindestens 3 mm auseinander.")
            && !err.contains("statt")
            && err.contains(
                "Start und Ziel haben kein Fenster, deshalb nennt check sie. Ohne --no-start und --no-finish \
                 bekommen sie eins."
            )
            && err.contains("Noch nutzt keine Bahn sie."),
        "{err}"
    );
    let loaded = project::load(&path).unwrap();
    assert_eq!(loaded.project.masks[0].polygons[0].holes.len(), 2);
    assert_eq!(loaded.project.assignments[0].mask, None);
}

#[test]
fn masks_window_keeps_a_gap_or_names_the_controls_too_close() {
    // Eng: 31 and 32 are 5.83 mm apart. Two windows of 5 mm with 3 mm between them need 13 mm, and no gap from
    // 1 mm up helps, so the message only says what to leave out (ADR 0063). Nothing is written.
    let (_ws, path, old) = numbers_workspace();
    let p = path.to_str().unwrap();
    for (lang, text) in [
        (
            "en",
            "controls 31 and 32 are 5.83 mm apart on paper, too close for two windows of at least 5 mm radius with \
             3 mm between them. Leave out one of them by listing the others with --controls.",
        ),
        (
            "de",
            "die Posten 31 und 32 liegen auf dem Papier nur 5,83 mm auseinander, zu nah für zwei Fenster mit \
             mindestens 5 mm Radius und 3 mm Abstand dazwischen. Lassen Sie einen der beiden weg, indem Sie mit \
             --controls nur die anderen nennen.",
        ),
    ] {
        let o = run(lang, &["masks", "window", p, "--course", "Eng"]);
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(2), "{err}");
        assert!(err.contains(text), "{lang}: {err}");
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), old);
    // Viktoriapark: 45 and 58 are 16.75 mm apart, so a gap of 7 mm is too much and 6.7 mm the most that fits.
    let (_dir, path) = viktoriapark_with("");
    let p = path.to_str().unwrap();
    let old = std::fs::read_to_string(&path).unwrap();
    for (lang, text) in [
        (
            "en",
            "Leave out one of them by listing the others with --controls, or give --gap 6.7 or less.",
        ),
        (
            "de",
            "nur die anderen nennen, oder geben Sie --gap 6,7 oder weniger an.",
        ),
    ] {
        let o = run(
            lang,
            &["masks", "window", p, "--course", "Training", "--gap", "7"],
        );
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(2), "{err}");
        assert!(
            err.contains(text) && err.contains("45") && err.contains("58"),
            "{lang}: {err}"
        );
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), old);
    // A gap of 5 mm: the start and 34, 30.65 mm apart, get 12.83 mm each.
    let o = run(
        "en",
        &[
            "masks",
            "window",
            p,
            "--course",
            "Training",
            "--controls",
            "34",
            "--no-finish",
            "--gap",
            "5",
        ],
    );
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(
        err.contains(
            "2 windows of 15 mm radius on paper at 1:4000 around the start and control 34"
        ) && err.contains("at least 5 mm apart.")
            && err.contains(
                "The start has a window of 12.83 mm radius instead of 15 mm, to keep the gap.\n\
                 Control 34 has a window of 12.83 mm radius instead of 15 mm, to keep the gap."
            ),
        "{err}"
    );
    let new = std::fs::read_to_string(&path).unwrap();
    assert!(new.contains("at least 5 mm"), "{new}");
}

#[test]
fn masks_corridor_appends_and_assigns() {
    let (_ws, path, old) = numbers_workspace();
    let p = path.to_str().unwrap();
    let o = run(
        "en",
        &[
            "masks",
            "corridor",
            p,
            "--points",
            "-60,70; 20,-30;70,30",
            "--assign",
            "--course",
            "Eng",
        ],
    );
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(0), "{err}");
    let new = std::fs::read_to_string(&path).unwrap();
    assert!(new.starts_with(&old), "{new}");
    assert!(
        new.contains(
            "# Corridor 10 mm wide on paper at 1:4000, made by masks corridor from these points:\n\
             # --points \"-60,70;20,-30;70,30\"\n[[masks]]\n"
        ),
        "{new}"
    );
    let loaded = project::load(&path).unwrap();
    assert_eq!(loaded.project.masks[0].id, "corridor-1");
    let a = &loaded.project.assignments[0];
    assert_eq!(
        (a.course.as_str(), a.layout.as_str(), a.mask.as_deref()),
        ("Eng", "a3", Some("corridor-1"))
    );
    assert!(
        err.contains("Added the mask \"corridor-1\"")
            && err.contains("a corridor 10 mm wide on paper at 1:4000 along 3 points")
            && err.contains("Course \"Eng\" prints with it now, on layout a3."),
        "{err}"
    );
    // The corridor runs over the controls, so check finds nothing in the masked area there.
    let o = run("en", &["check", p]);
    let err = stderr(&o);
    assert!(!err.contains("where the mask hides the map"), "{err}");
    // A second one without --course takes the scale all layouts share and the next number; German texts.
    let o = run(
        "de",
        &[
            "masks", "corridor", p, "--points", "0,0;10,0", "--width", "6",
        ],
    );
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(
        err.contains("Abdeckung „corridor-2“")
            && err.contains("ein Korridor 6 mm breit auf dem Papier bei 1:4000 entlang 2 Punkten"),
        "{err}"
    );
    assert_eq!(project::load(&path).unwrap().project.masks.len(), 2);
}

#[test]
fn masks_refuses_a_duplicate_id() {
    let (_ws, path, _) = numbers_workspace();
    let p = path.to_str().unwrap();
    // 31 and 32 lie 5.8 mm apart, too close for two windows (ADR 0063): each command gives 31 alone a window.
    let args = [
        "masks",
        "window",
        p,
        "--course",
        "Eng",
        "--controls",
        "31",
        "--id",
        "m",
    ];
    assert_eq!(run("en", &args).status.code(), Some(0));
    let done = std::fs::read_to_string(&path).unwrap();
    for (lang, hint) in [
        ("en", "has a mask \"m\" already"),
        ("de", "hat schon eine Abdeckung „m“"),
    ] {
        let o = run(lang, &args);
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(2), "{err}");
        assert!(err.contains(hint), "{lang}: {err}");
        let o = run(
            lang,
            &["masks", "corridor", p, "--points", "0,0;10,0", "--id", "m"],
        );
        assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), done);
    }
    // Without --id the default is made unique.
    let args = ["masks", "window", p, "--course", "Eng", "--controls", "31"];
    let o = run("en", &args);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let o = run("en", &args);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let ids: Vec<String> = project::load(&path)
        .unwrap()
        .project
        .masks
        .into_iter()
        .map(|m| m.id)
        .collect();
    assert_eq!(ids, ["m", "window-Eng", "window-Eng-2"]);
}

#[test]
fn masks_refuses_a_second_mask_for_a_course() {
    let (_ws, path, _) = numbers_workspace();
    let p = path.to_str().unwrap();
    // 31 alone: 31 and 32 are too close for two windows.
    let o = run(
        "en",
        &[
            "masks",
            "window",
            p,
            "--course",
            "Eng",
            "--controls",
            "31",
            "--assign",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let done = std::fs::read_to_string(&path).unwrap();
    for (lang, hint) in [
        ("en", "prints with the mask \"window-Eng\" already"),
        ("de", "wird schon mit der Abdeckung „window-Eng“ gedruckt"),
    ] {
        let o = run(
            lang,
            &[
                "masks", "corridor", p, "--points", "0,0;10,0", "--course", "Eng", "--assign",
            ],
        );
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(2), "{err}");
        assert!(err.contains(hint), "{lang}: {err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), done);
    }
}

#[test]
fn masks_usage_errors_in_both_languages() {
    let (_ws, path, old) = numbers_workspace();
    let p = path.to_str().unwrap();
    let cases: [(&[&str], &str, &str); 8] = [
        (
            &["masks", "corridor", p, "--points", "0,0;100,0;90,8"],
            "turns too sharply at 100, 0",
            "knickt bei 100, 0 für seine Breite zu scharf ab",
        ),
        (
            &[
                "masks",
                "corridor",
                p,
                "--points",
                "0,0;100,0;100,50;50,50;50,-50",
            ],
            "crosses itself near",
            "kreuzt sich selbst bei",
        ),
        (
            &["masks", "corridor", p, "--points", "0,0 10,0"],
            "--points takes points as x,y;x,y",
            "--points nimmt Punkte als x,y;x,y",
        ),
        (
            &["masks", "window", p, "--course", "Eng", "--radius", "0.5"],
            "0.5 mm is outside 1 to 100 mm",
            "0,5 mm liegt außerhalb von 1 bis 100 mm",
        ),
        (
            &["masks", "window", p, "--course", "Eng", "--gap", "101"],
            "101 mm is outside 1 to 100 mm; radius, width and gap are print mm",
            "101 mm liegt außerhalb von 1 bis 100 mm; Radius, Breite und Abstand sind Druck-mm",
        ),
        (
            &["masks", "window", p, "--course", "Eng", "--controls", "2-5"],
            "the control numbers 1 to 2, so the range 2-5 does not fit",
            "die Postennummern 1 bis 2, deshalb passt der Bereich 2-5 nicht",
        ),
        (
            &[
                "masks",
                "window",
                p,
                "--course",
                "Eng",
                "--controls",
                "31,99",
            ],
            // The list names the start and the finish by kind, with the code to type.
            "has no control 99; its controls are start (",
            "hat keinen Posten 99; ihre Posten sind Start (",
        ),
        (
            &[
                "masks",
                "window",
                p,
                "--course",
                "Eng",
                "--radius-for",
                "35",
            ],
            "--radius-for takes CODE=MM",
            "--radius-for nimmt CODE=MM",
        ),
    ];
    for (args, en, de) in cases {
        for (lang, text) in [("en", en), ("de", de)] {
            let o = run(lang, args);
            let err = stderr(&o);
            assert_eq!(o.status.code(), Some(2), "{lang} {args:?}: {err}");
            assert!(err.contains(text), "{lang}: {err}");
        }
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), old);
    // --assign needs --course for a corridor (clap), an unknown course is a usage error too.
    let o = run(
        "en",
        &["masks", "corridor", p, "--points", "0,0;1,0", "--assign"],
    );
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    let o = run("en", &["masks", "window", p, "--course", "Nope"]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    // The help says that sizes are print mm and that no corridor is drawn by itself.
    let o = run("de", &["masks", "window", "--help"]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("Druck-mm")
            && out.contains("--no-start")
            && out.contains("--gap")
            && out.contains("Die Fenster überlappen nicht")
            && out.contains("löschen Sie die Abdeckung und rufen Sie den Befehl noch einmal auf"),
        "{out}"
    );
    let o = run("en", &["masks", "corridor", "--help"]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("does not draw one by itself")
            && out.contains(
                "After changing the print scale, delete the mask and run the command again."
            ),
        "{out}"
    );
}

#[test]
fn masks_refuse_a_new_assignment_next_to_inline_assignments() {
    let (_ws, path, old) = numbers_workspace();
    // Assignments as an inline array: a new [[assignments]] table would not load, so --assign is refused.
    let inline = format!("assignments = []\n{old}");
    std::fs::write(&path, &inline).unwrap();
    let p = path.to_str().unwrap();
    for (lang, hint) in [
        ("en", "cannot add one for course \"Eng\""),
        ("de", "für die Bahn „Eng“ keine neue anhängen"),
    ] {
        // 31 alone: 31 and 32 are too close for two windows.
        let o = run(
            lang,
            &[
                "masks",
                "window",
                p,
                "--course",
                "Eng",
                "--controls",
                "31",
                "--assign",
            ],
        );
        let err = stderr(&o);
        assert_eq!(o.status.code(), Some(2), "{err}");
        assert!(err.contains(hint), "{lang}: {err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), inline);
    }
}

#[test]
fn masks_restore_the_file_when_it_no_longer_loads() {
    let (_ws, path, old) = numbers_workspace();
    // An inline `masks` array makes the appended table a duplicate key.
    let broken = format!("masks = []\n{old}");
    std::fs::write(&path, &broken).unwrap();
    // 31 alone: 31 and 32 are too close for two windows.
    let o = run(
        "en",
        &[
            "masks",
            "window",
            path.to_str().unwrap(),
            "--course",
            "Eng",
            "--controls",
            "31",
        ],
    );
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(err.contains("does not load with the new mask"), "{err}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
}

// ---- descriptions ----

const VIKTORIAPARK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/examples/berlin-viktoriapark-training"
);

/// A copy of the Viktoriapark example (project, map, `freemapper.toml`, course file) in a temporary folder.
fn viktoriapark_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for name in [
        "freemapper-print.toml",
        "berlin-viktoriapark.omap",
        "freemapper.toml",
        "training.ppen",
    ] {
        std::fs::copy(Path::new(VIKTORIAPARK).join(name), dir.path().join(name)).unwrap();
    }
    dir
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn descriptions_set_list_and_accept() {
    let dir = viktoriapark_dir();
    let p = dir.path().to_str().unwrap();
    let file = dir.path().join("freemapper-print.toml");
    let old = std::fs::read_to_string(&file).unwrap();
    // A dry run and wrong input write nothing.
    let o = run(
        "en",
        &[
            "descriptions",
            "set",
            p,
            "--course",
            "Training",
            "--dry-run",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(stderr(&o).contains("Dry run"), "{}", stderr(&o));
    let o = run("en", &["descriptions", "set", p, "--course", "Nope"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("Nope"), "{}", stderr(&o));
    let o = run(
        "en",
        &[
            "descriptions",
            "set",
            p,
            "--course",
            "Training",
            "--cell-mm",
            "11",
        ],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("4 to 10"), "{}", stderr(&o));
    let o = run(
        "en",
        &[
            "descriptions",
            "set",
            p,
            "--course",
            "Training",
            "--at",
            "middle:1,1",
        ],
    );
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), old);
    // Nothing to accept without a row: exit 2, as for numbers accept without a proposal.
    let o = run("en", &["descriptions", "accept", p, "--course", "Training"]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    // Set a row and list it.
    let o = run(
        "en",
        &[
            "descriptions",
            "set",
            p,
            "--course",
            "Training",
            "--at",
            "auto",
            "--fallback",
            "back",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let loaded = project::load(&file).unwrap();
    let row = loaded
        .project
        .description_placement(project::RowKey::whole("Training"))
        .unwrap();
    assert_eq!(row.fallback, project::DescriptionFallback::Back);
    let auto = stdout(&run("en", &["descriptions", p]));
    assert!(
        auto.contains("Course \"Training\" (position automatic, fallback back): box"),
        "{auto}"
    );
    let same = stdout(&run(
        "en",
        &["descriptions", "list", p, "--course", "Training"],
    ));
    assert_eq!(auto, same);
    // Accept freezes the spot: same box in the list, now fixed.
    let o = run("en", &["descriptions", "accept", p, "--course", "Training"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let fixed = stdout(&run("en", &["descriptions", p]));
    assert!(
        fixed.contains("(position at the bottom right corner of the page, "),
        "{fixed}"
    );
    let boxed = |s: &str| s.split("): ").nth(1).unwrap().to_string();
    assert_eq!(boxed(&auto), boxed(&fixed));
    let o = run("en", &["descriptions", "accept", p, "--course", "Training"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("fixed already"), "{}", stderr(&o));
    // German texts.
    let de = stdout(&run("de", &["descriptions", p]));
    assert!(
        de.contains("Bahn „Training“ (Lage an der rechten unteren Ecke der Seite, "),
        "{de}"
    );
    assert!(de.contains("): Kasten "), "{de}");
}

// ---- init --update ----

/// The committed project `tests/fixtures/projects/update-luebeck` in the event folder of a workspace, with the
/// Luebeck map and its Purple Pen file next to it. It has the layout `a3-4000` and the assignments of "Kurz" and
/// "Ohne Maßstab"; the layout `a4-5000` and the assignment of "Lang" are missing, so an update has something to
/// add, and no test has to run `init` and fit a layout first.
fn cut_back_project() -> (Workspace, PathBuf) {
    let ws = Workspace::new(LUEBECK);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let ppen = ws.event().join("luebeck.ppen");
    std::fs::copy(LUEBECK_PPEN, &ppen).unwrap();
    std::fs::copy(LUEBECK, ws.event().join("luebeck.omap")).unwrap();
    std::fs::copy(
        root.join("../../tests/fixtures/projects/update-luebeck/freemapper-print.toml"),
        ws.project_file(),
    )
    .unwrap();
    (ws, ppen)
}

fn update_args(ws: &Workspace, extra: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = ["init", ws.event().to_str().unwrap(), "--update"]
        .map(String::from)
        .to_vec();
    args.extend(extra.iter().map(|s| (*s).to_string()));
    args
}

#[test]
fn init_update_adds_and_reports() {
    for (lang, layout_line, assign_line, present_line) in [
        (
            "en",
            "Added layout a4-5000: A4, passe-partout 8 mm, print scale 1:5000.",
            "Assigned \"Lang\" to a4-5000.",
            "2 courses were assigned already.",
        ),
        (
            "de",
            "Layout a4-5000 hinzugefügt: A4, Passepartout 8 mm, Druckmaßstab 1:5000.",
            "„Lang“ ist a4-5000 zugewiesen.",
            "2 Bahnen waren schon zugewiesen.",
        ),
    ] {
        let (ws, _ppen) = cut_back_project();
        let o = run_owned(lang, &update_args(&ws, &[]));
        assert!(o.status.success(), "{}", stderr(&o));
        let out = stdout(&o);
        assert!(out.contains(layout_line), "{lang}: {out}");
        assert!(out.contains(assign_line), "{lang}: {out}");
        assert!(out.contains(present_line), "{lang}: {out}");
        let loaded = project::load(&ws.project_file()).expect("the updated file loads");
        let p = &loaded.project;
        assert_eq!(p.layouts.len(), 2);
        assert!(p.layouts.iter().any(|l| l.id == "a4-5000"));
        let lang_assignment = p.assignments.iter().find(|a| a.course == "Lang").unwrap();
        assert_eq!(lang_assignment.layout, "a4-5000");
    }
}

#[test]
fn init_update_nothing_new_exit_0() {
    for (lang, line) in [
        ("en", "Nothing is new: every course has an assignment."),
        ("de", "Nichts ist neu: Jede Bahn hat eine Zuordnung."),
    ] {
        let (ws, _ppen) = cut_back_project();
        assert!(run_owned("en", &update_args(&ws, &[])).status.success());
        let before = std::fs::read(ws.project_file()).unwrap();
        let o = run_owned(lang, &update_args(&ws, &[]));
        assert!(o.status.success(), "{}", stderr(&o));
        assert!(stdout(&o).contains(line), "{lang}: {}", stdout(&o));
        assert_eq!(std::fs::read(ws.project_file()).unwrap(), before);
    }
}

#[test]
fn init_update_dry_run_writes_nothing() {
    for (lang, line, written) in [
        ("en", "Dry run, nothing written.", "Added layout"),
        ("de", "Probelauf, nichts geschrieben.", "hinzugefügt"),
    ] {
        let (ws, _ppen) = cut_back_project();
        let before = std::fs::read(ws.project_file()).unwrap();
        let o = run_owned(lang, &update_args(&ws, &["--dry-run"]));
        assert!(o.status.success(), "{}", stderr(&o));
        let out = stdout(&o);
        assert!(out.contains(line), "{lang}: {out}");
        assert!(!out.contains(written), "{lang}: {out}");
        assert!(out.contains("a4-5000"), "{lang}: {out}");
        assert_eq!(std::fs::read(ws.project_file()).unwrap(), before);
    }
}

#[test]
fn init_update_with_map_is_exit_2() {
    let (ws, _ppen) = cut_back_project();
    let before = std::fs::read(ws.project_file()).unwrap();
    for flag in [
        ["--map", ws.map.to_str().unwrap()],
        ["--title", "Other"],
        ["--kind", "forest"],
    ] {
        let o = run_owned("en", &update_args(&ws, &flag));
        assert_eq!(o.status.code(), Some(2), "{flag:?}: {}", stderr(&o));
    }
    assert_eq!(std::fs::read(ws.project_file()).unwrap(), before);
}

#[test]
fn init_update_reports_the_course_file_it_enters() {
    // English with `--dry-run`, German for real: one fit each.
    for (lang, dry_run, line) in [
        (
            "en",
            true,
            "Would enter the course file under [sources] courses: luebeck.ppen.",
        ),
        (
            "de",
            false,
            "Bahndatei unter [sources] courses eingetragen: luebeck.ppen.",
        ),
    ] {
        let (ws, ppen) = cut_back_project();
        let text = std::fs::read_to_string(ws.project_file()).unwrap();
        let without = text.replace("courses = \"luebeck.ppen\"\n", "");
        assert_ne!(text, without);
        std::fs::write(ws.project_file(), &without).unwrap();
        let mut extra = vec!["--courses", ppen.to_str().unwrap()];
        if dry_run {
            extra.push("--dry-run");
        }
        let o = run_owned(lang, &update_args(&ws, &extra));
        assert!(o.status.success(), "{}", stderr(&o));
        assert!(stdout(&o).contains(line), "{lang}: {}", stdout(&o));
        assert!(!stdout(&o).contains("Nichts ist neu"));
        let after = std::fs::read_to_string(ws.project_file()).unwrap();
        assert_eq!(after.contains("courses = \"luebeck.ppen\""), !dry_run);
        if dry_run {
            assert_eq!(after, without);
        }
    }
}

#[test]
fn init_without_map_and_without_update_is_exit_2() {
    let ws = Workspace::new(LUEBECK);
    let o = run_owned("en", &["init".into(), ws.event().to_str().unwrap().into()]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
}

#[test]
fn init_update_different_courses_exit_2() {
    let (ws, _ppen) = cut_back_project();
    let other = ws.dir.path().join("other.ppen");
    std::fs::copy(LUEBECK_PPEN, &other).unwrap();
    let before = std::fs::read(ws.project_file()).unwrap();
    let o = run_owned(
        "en",
        &update_args(&ws, &["--courses", other.to_str().unwrap()]),
    );
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert!(stderr(&o).contains("[sources] courses"), "{}", stderr(&o));
    assert_eq!(std::fs::read(ws.project_file()).unwrap(), before);
}

#[test]
fn init_dry_run_without_update_is_exit_2_and_writes_nothing() {
    let ws = Workspace::new(LUEBECK);
    let mut args = init_args(&ws, LUEBECK_PPEN);
    args.push("--dry-run".into());
    let o = run_owned("en", &args);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert!(!ws.project_file().exists());
}

// ---- --json ----

/// The one JSON document on stdout; fails when stdout holds anything else.
fn json_of(o: &Output) -> serde_json::Value {
    serde_json::from_slice(&o.stdout)
        .unwrap_or_else(|e| panic!("stdout is not one JSON document ({e}): {}", stdout(o)))
}

/// A project that `check` finds clean: the forest map with a title block and a scale check bar.
fn clean_forest() -> (Workspace, PathBuf) {
    let ws = Workspace::new(FOREST);
    let rest = format!(
        "{}[[shared]]\nid = \"t\"\nkind = \"title_block\"\nlines = [\"1:{{print_scale}} {{contour_interval}}\"]\n\
         [shared.anchor]\nto = \"map_frame\"\ncorner = \"top_left\"\n{BAR}",
        layouts(&[("a4", "A4", "auto")])
    );
    let path = ws.write_project("forest", "contour_interval_m = 5.0", &rest);
    (ws, path)
}

#[test]
fn check_json_has_version_notes_and_exit_code_1() {
    let (_ws, path) = course_workspace();
    let o = run("en", &["check", path.to_str().unwrap(), "--json"]);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    let doc = json_of(&o);
    assert_eq!(doc["version"], 1, "{doc}");
    assert_eq!(doc["needs_attention"], true, "{doc}");
    let courses = doc["courses"].as_array().unwrap();
    assert_eq!(courses.len(), 2, "{doc}");
    assert_eq!(courses[0]["course"], "Kurz", "{doc}");
    assert_eq!(courses[0]["outcome"], "drawn", "{doc}");
    let note = &courses[0]["notes"][0];
    assert!(
        note["kind"].is_string() && note["severity"].is_string(),
        "{doc}"
    );
    assert!(
        doc.get("more").is_none() && doc.get("more_sheets").is_none(),
        "{doc}"
    );
    // No human report line, no summary.
    assert_eq!(stderr(&o), "", "{}", stderr(&o));
}

#[test]
fn check_json_clean_project_exit_0() {
    let (_ws, path) = clean_forest();
    let o = run("en", &["check", path.to_str().unwrap(), "--json"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let doc = json_of(&o);
    assert_eq!(doc["version"], 1, "{doc}");
    assert_eq!(doc["needs_attention"], false, "{doc}");
    assert_eq!(doc["layouts"].as_array().unwrap().len(), 1, "{doc}");
    assert_eq!(stderr(&o), "", "{}", stderr(&o));
}

#[test]
fn check_json_failed_sheet_outcome() {
    let ws = Workspace::new(LUEBECK);
    let rest = "[[layouts]]\nid = \"bad\"\nprint_scale = 10000\n[[layouts]]\nid = \"good\"\n";
    let path = ws.write_project("sprint", "contour_interval_m = 2.5", rest);
    let o = run("en", &["check", path.to_str().unwrap(), "--json"]);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    let doc = json_of(&o);
    let layouts = doc["layouts"].as_array().unwrap();
    assert_eq!(layouts[0]["layout"], "bad", "{doc}");
    assert_eq!(layouts[0]["outcome"], "failed", "{doc}");
    assert_eq!(layouts[0]["notes"][0]["severity"], "error", "{doc}");
    assert_eq!(layouts[1]["outcome"], "drawn", "{doc}");
    assert_eq!(doc["needs_attention"], true, "{doc}");
}

#[test]
fn export_json_lists_files_with_bytes_and_reminder() {
    let (ws, path) = course_workspace();
    let o = run("en", &["export", path.to_str().unwrap(), "--json"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let doc = json_of(&o);
    assert_eq!(doc["version"], 1, "{doc}");
    let files = doc["files"].as_array().unwrap();
    assert_eq!(files.len(), 2, "{doc}");
    for file in files {
        let path = Path::new(file["path"].as_str().unwrap());
        assert!(path.exists(), "{doc}");
        assert_eq!(
            file["bytes"].as_u64().unwrap(),
            path.metadata().unwrap().len()
        );
        assert!(
            file["course"].is_string() && file["layout"].is_string(),
            "{doc}"
        );
    }
    assert!(
        doc["reminder"].as_str().unwrap().contains("actual size"),
        "{doc}"
    );
    assert!(doc["notes"].is_array(), "{doc}");
    assert!(doc.get("more_files").is_none(), "{doc}");
    // No per-page progress and no reminder as text.
    assert_eq!(stderr(&o), "", "{}", stderr(&o));
    assert_eq!(
        files_in(&ws.event().join("out")),
        ["D-H 12.pdf", "Kurz.pdf"]
    );
    // A single file lists one file with its pages.
    let o = run(
        "en",
        &["export", path.to_str().unwrap(), "--single-file", "--json"],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let doc = json_of(&o);
    assert_eq!(doc["files"].as_array().unwrap().len(), 1, "{doc}");
    assert_eq!(doc["files"][0]["pages"], 2, "{doc}");
}

#[test]
fn export_json_error_leaves_stdout_empty() {
    let ws = Workspace::new(FOREST);
    let path = ws.write_project(
        "forest",
        "contour_interval_m = 5.0",
        &layouts(&[("a4", "A4", "auto")]),
    );
    let missing = ws.dir.path().join("nope");
    let o = run(
        "en",
        &[
            "export",
            path.to_str().unwrap(),
            "--out-dir",
            missing.to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert_eq!(stdout(&o), "");
    assert!(stderr(&o).contains("does not exist"), "{}", stderr(&o));
    // A broken project: the same.
    std::fs::write(&path, "format = 1\n[[[").unwrap();
    for args in [["check", "--json"], ["export", "--json"]] {
        let o = run("en", &[args[0], path.to_str().unwrap(), args[1]]);
        assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
        assert_eq!(stdout(&o), "");
    }
}

#[test]
fn json_texts_follow_lang_but_codes_do_not() {
    let (_ws, path) = course_workspace();
    let p = path.to_str().unwrap();
    let en = json_of(&run("en", &["check", p, "--json"]));
    let de = json_of(&run("de", &["check", p, "--json"]));
    let notes = |doc: &serde_json::Value| doc["courses"][0]["notes"].as_array().unwrap().clone();
    let (en_notes, de_notes) = (notes(&en), notes(&de));
    assert_eq!(en_notes.len(), de_notes.len());
    for (e, d) in en_notes.iter().zip(&de_notes) {
        assert_eq!(e["kind"], d["kind"]);
        assert_eq!(e["severity"], d["severity"]);
    }
    assert_ne!(en_notes[0]["message"], de_notes[0]["message"]);
    assert_eq!(en["version"], de["version"]);
    assert_eq!(en["needs_attention"], de["needs_attention"]);
}

#[test]
fn json_escapes_odd_course_names() {
    let (ws, path) = course_workspace();
    let xml = std::fs::read_to_string(LUEBECK_COURSES)
        .unwrap()
        .replace("<Name>Kurz</Name>", "<Name>K \"Q\" \\ Ärger ✓</Name>");
    std::fs::write(ws.event().join("c.xml"), xml).unwrap();
    let p = path.to_str().unwrap();
    let o = run("en", &["check", p, "--json"]);
    let doc = json_of(&o);
    assert!(
        doc["courses"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["course"] == "K \"Q\" \\ Ärger ✓"),
        "{doc}"
    );
    let o = run("en", &["export", p, "--json"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let doc = json_of(&o);
    assert!(
        doc["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["course"] == "K \"Q\" \\ Ärger ✓"),
        "{doc}"
    );
}

/// A layout with its own `page_mm` has no `paper` key (a nominal paper would name the wrong size); a layout with
/// a paper has one. `print.page_mm` has the real size in both. Layout sheets carry `course: null` notes.
#[test]
fn json_leaves_out_paper_for_a_custom_page_size() {
    let ws = Workspace::new(FOREST);
    let rest = format!(
        "{}[[layouts]]\nid = \"custom\"\npage_mm = [250.0, 300.0]\norientation = \"portrait\"\n",
        layouts(&[("a4", "A4", "auto")])
    );
    let path = ws.write_project("forest", "contour_interval_m = 5.0", &rest);
    let p = path.to_str().unwrap();
    let doc = json_of(&run("en", &["check", p, "--json"]));
    let sheets = doc["layouts"].as_array().unwrap();
    assert_eq!(sheets[0]["paper"], "A4", "{doc}");
    assert!(sheets[1].get("paper").is_none(), "{doc}");
    assert_eq!(
        sheets[1]["print"]["page_mm"],
        serde_json::json!([250.0, 300.0])
    );
    let out = ws.dir.path().join("pdfs");
    std::fs::create_dir(&out).unwrap();
    let o = run(
        "en",
        &["export", p, "--out-dir", out.to_str().unwrap(), "--json"],
    );
    let doc = json_of(&o);
    let files = doc["files"].as_array().unwrap();
    assert_eq!(files[0]["paper"], "A4", "{doc}");
    assert!(files[1].get("paper").is_none(), "{doc}");
    assert_eq!(
        files[1]["print"]["page_mm"],
        serde_json::json!([250.0, 300.0])
    );
    for note in doc["notes"].as_array().unwrap() {
        assert!(note["course"].is_null(), "{doc}");
    }
}

/// `out_dir` and the file paths are absolute, also for a relative `--out-dir`.
#[test]
fn export_json_paths_are_absolute() {
    let ws = Workspace::new(FOREST);
    let path = ws.write_project(
        "forest",
        "contour_interval_m = 5.0",
        &layouts(&[("a4", "A4", "auto")]),
    );
    std::fs::create_dir(ws.dir.path().join("rel")).unwrap();
    let o = command("en")
        .current_dir(ws.dir.path())
        .args([
            "export",
            path.to_str().unwrap(),
            "--out-dir",
            "rel",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let doc = json_of(&o);
    let out_dir = Path::new(doc["out_dir"].as_str().unwrap());
    assert!(out_dir.is_absolute() && out_dir.ends_with("rel"), "{doc}");
    let file = Path::new(doc["files"][0]["path"].as_str().unwrap());
    assert!(file.is_absolute() && file.exists(), "{doc}");
}

// ---- course variations ----

const VARIATION_FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../freemapper-print/tests/fixtures/courses"
);

/// A project on the Lübeck map with the library's course file `ppen` (`luebeck-variations.ppen`: `Kurz`, `Gabel`
/// with codes A and B, `Schleife` with six), the team table `luebeck-teams.xml` when `teams`, one layout `a4`, and
/// `rows` after it. Returns the folder; the project file is in it.
fn variation_project(ppen: &str, teams: bool, rows: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(LUEBECK, dir.path().join("luebeck.omap")).unwrap();
    std::fs::copy(
        Path::new(VARIATION_FIXTURES).join(ppen),
        dir.path().join("courses.ppen"),
    )
    .unwrap();
    let mut sources = "map = \"luebeck.omap\"\ncourses = \"courses.ppen\"\n".to_string();
    if teams {
        std::fs::copy(
            Path::new(VARIATION_FIXTURES).join("luebeck-teams.xml"),
            dir.path().join("teams.xml"),
        )
        .unwrap();
        sources.push_str("assignments = \"teams.xml\"\n");
    }
    std::fs::write(
        dir.path().join(FILE_NAME),
        format!(
            "format = 1\n[event]\ntitle = \"Staffel\"\n[sources]\n{sources}[map]\nkind = \"sprint\"\n\
             [[layouts]]\nid = \"a4\"\n{rows}"
        ),
    )
    .unwrap();
    dir
}

/// The assignment of `course` to layout `a4` with the variation codes `codes`.
fn variation_row(course: &str, codes: &[&str]) -> String {
    let list: Vec<String> = codes.iter().map(|c| format!("\"{c}\"")).collect();
    format!(
        "[[assignments]]\ncourse = \"{course}\"\nlayout = \"a4\"\nvariations = [{}]\n",
        list.join(", ")
    )
}

/// `export` of the project in `dir` with `extra` arguments into `dir/out`, which it creates first.
fn export_variations(lang: &str, dir: &Path, extra: &[&str]) -> Output {
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let mut args = vec![
        "export",
        dir.to_str().unwrap(),
        "--out-dir",
        out.to_str().unwrap(),
    ];
    args.extend_from_slice(extra);
    run(lang, &args)
}

#[test]
fn export_variant_writes_one_pdf_per_code() {
    let dir = variation_project("luebeck-variations.ppen", false, "");
    let o = export_variations(
        "en",
        dir.path(),
        &["--course", "Gabel", "--variant", "B", "--variant", "A"],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        files_in(&dir.path().join("out")),
        ["Gabel A.pdf", "Gabel B.pdf"]
    );
    // Written in the order asked for.
    let err = stderr(&o);
    assert!(
        err.find("Gabel B.pdf").unwrap() < err.find("Gabel A.pdf").unwrap(),
        "{err}"
    );
}

/// Changes the course file of the project in `dir`: `from`, which it holds once, becomes `to`.
fn change_courses(dir: &Path, from: &str, to: &str) {
    let file = dir.join("courses.ppen");
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.matches(from).count(), 1, "{from}");
    std::fs::write(&file, text.replace(from, to)).unwrap();
}

const VARIANT_A: [&str; 4] = ["--course", "Gabel", "--variant", "A"];

#[test]
fn export_variant_means_the_course_given_whatever_else_has_the_name() {
    let plain = variation_project("luebeck-variations.ppen", false, "");
    let o = export_variations("en", plain.path(), &VARIANT_A);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let expected = std::fs::read(plain.path().join("out/Gabel A.pdf")).unwrap();
    // Another course with forks is called `Gabel A`, without a choice and with one.
    for rows in [String::new(), variation_row("Gabel A", &["CAB"])] {
        let dir = variation_project("luebeck-variations.ppen", false, &rows);
        change_courses(dir.path(), "<name>Schleife<", "<name>Gabel A<");
        let o = export_variations("en", dir.path(), &VARIANT_A);
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
        assert!(!stderr(&o).contains("ignores this row"), "{}", stderr(&o));
        let out = dir.path().join("out");
        assert_eq!(files_in(&out), ["Gabel A.pdf"]);
        assert!(std::fs::read(out.join("Gabel A.pdf")).unwrap() == expected);
    }
    // A plain course has the name of the course with forks.
    let dir = variation_project("luebeck-variations.ppen", false, "");
    change_courses(dir.path(), "<name>Kurz<", "<name>Gabel<");
    let o = export_variations("en", dir.path(), &VARIANT_A);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(files_in(&dir.path().join("out")), ["Gabel A.pdf"]);
    // A plain course has the name of the variation: that is an error, and nothing is written.
    let dir = variation_project("luebeck-variations.ppen", false, "");
    change_courses(dir.path(), "<name>Kurz<", "<name>Gabel A<");
    let o = export_variations("en", dir.path(), &VARIANT_A);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert!(files_in(&dir.path().join("out")).is_empty());
}

#[test]
fn export_variant_writes_all_parts_of_the_variation() {
    let dir = variation_project("luebeck-parts.ppen", false, "");
    let o = export_variations("en", dir.path(), &VARIANT_A);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        files_in(&dir.path().join("out")),
        ["Gabel A-1.pdf", "Gabel A-2.pdf"]
    );
}

#[test]
fn export_course_shorthand_writes_that_variation() {
    let dir = variation_project("luebeck-variations.ppen", false, "");
    let o = export_variations("en", dir.path(), &["--course", "Schleife CAB"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(files_in(&dir.path().join("out")), ["Schleife CAB.pdf"]);
}

#[test]
fn export_plain_name_wins_over_shorthand() {
    // No choice for `Gabel`: `Gabel A` is the plain course. Had the shorthand added code A to `Gabel`, the
    // variation would clash with the plain course and the export would stop.
    let dir = variation_project("luebeck-variations-clash.ppen", false, "");
    let o = export_variations("en", dir.path(), &["--course", "Gabel A"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(files_in(&dir.path().join("out")), ["Gabel A.pdf"]);
    // Its stops are the plain course's (S1, 31, F1), not those of path A (S1, 31, 32, 34, F1).
    let o = run(
        "en",
        &[
            "numbers",
            "accept",
            dir.path().to_str().unwrap(),
            "--course",
            "Gabel A",
            "--control",
            "34",
            "--sheet",
            "--direction",
            "0",
            "--gap",
            "1",
        ],
    );
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert!(stderr(&o).contains("has no control 34"), "{}", stderr(&o));
    // Choosing A for `Gabel` as well would print two sheets of one name: an error, nothing written.
    let dir = variation_project(
        "luebeck-variations-clash.ppen",
        false,
        &variation_row("Gabel", &["A"]),
    );
    let o = export_variations("en", dir.path(), &[]);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    let err = stderr(&o);
    assert!(
        err.contains(
            "variation \"Gabel A\" of course \"Gabel\" has the same name as another course"
        ),
        "{err}"
    );
    assert!(files_in(&dir.path().join("out")).is_empty());
    let o = run("en", &["check", dir.path().to_str().unwrap(), "--json"]);
    let doc = json_of(&o);
    let kinds: Vec<&str> = doc["course_file"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"variation_name_taken"), "{doc}");
}

#[test]
fn export_variant_without_exactly_one_course_exits_2() {
    let dir = variation_project("luebeck-variations.ppen", false, "");
    let o = export_variations("en", dir.path(), &["--variant", "A"]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    let o = export_variations(
        "en",
        dir.path(),
        &["--course", "Gabel", "--course", "Kurz", "--variant", "A"],
    );
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert!(
        stderr(&o).contains("--variant needs exactly one --course"),
        "{}",
        stderr(&o)
    );
    assert!(files_in(&dir.path().join("out")).is_empty());
}

#[test]
fn export_variant_on_plain_course_exits_2() {
    let dir = variation_project("luebeck-variations.ppen", false, "");
    let o = export_variations("en", dir.path(), &["--course", "Kurz", "--variant", "A"]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert!(
        stderr(&o).contains("course \"Kurz\" has no forks or loops"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn export_unknown_variant_exits_2_and_lists_codes() {
    let dir = variation_project("luebeck-variations.ppen", false, "");
    for (lang, says) in [
        ("en", "course \"Schleife\" has no variation abc"),
        ("de", "die Bahn „Schleife“ hat keine Variante abc"),
    ] {
        let o = export_variations(
            lang,
            dir.path(),
            &["--course", "Schleife", "--variant", "abc"],
        );
        assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
        let err = stderr(&o);
        assert!(err.contains(says), "{err}");
        assert!(err.contains("ABC, ACB, BAC, BCA, CAB, CBA"), "{err}");
    }
    assert!(files_in(&dir.path().join("out")).is_empty());
}

#[test]
fn export_stops_on_an_unknown_project_code() {
    let dir = variation_project(
        "luebeck-variations.ppen",
        false,
        &variation_row("Gabel", &["C"]),
    );
    for (lang, prefix, says, valid, nothing) in [
        (
            "en",
            "Error: ",
            "the project file chooses variation C of course \"Gabel\"",
            "include A, B",
            "Nothing was exported.",
        ),
        (
            "de",
            "Fehler: ",
            "Die Projektdatei wählt die Variante C der Bahn „Gabel“",
            "unter anderem A, B",
            "Es wurde nichts exportiert.",
        ),
    ] {
        let o = export_variations(lang, dir.path(), &[]);
        assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
        let err = stderr(&o);
        assert!(
            err.contains(says) && err.contains(valid) && err.contains(nothing),
            "{err}"
        );
        // The error line says its prefix once, not again before the note.
        assert_eq!(err.matches(prefix).count(), 1, "{err}");
        assert!(err.starts_with(&format!("{prefix}{}", &says[..3])), "{err}");
    }
    assert!(files_in(&dir.path().join("out")).is_empty());
}

#[test]
fn export_variant_with_single_file_writes_the_pages_in_chosen_order() {
    let dir = variation_project("luebeck-variations.ppen", false, "");
    let o = export_variations(
        "en",
        dir.path(),
        &[
            "--course",
            "Gabel",
            "--variant",
            "B",
            "--variant",
            "A",
            "--single-file",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    // One file, named after the event title.
    let files = files_in(&dir.path().join("out"));
    assert!(
        files.len() == 1 && files[0].starts_with("Staffel"),
        "{files:?}"
    );
    let err = stderr(&o);
    let (b, a) = (
        err.find("course \"Gabel B\"").unwrap(),
        err.find("course \"Gabel A\"").unwrap(),
    );
    assert!(b < a, "{err}");
    let pdf = std::fs::read(dir.path().join("out").join(&files[0])).unwrap();
    let text = String::from_utf8_lossy(&pdf);
    let i = text.find("/Count ").unwrap() + 7;
    assert!(text[i..].starts_with("2"), "two pages");
}

#[test]
fn export_base_without_choice_exits_2_naming_the_count() {
    let dir = variation_project("luebeck-variations.ppen", false, "");
    let o = export_variations("en", dir.path(), &["--course", "Schleife"]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    let err = stderr(&o);
    assert!(
        err.contains("course \"Schleife\" has 6 variations and none is chosen")
            && err.contains("ABC, ACB"),
        "{err}"
    );
}

#[test]
fn check_shows_counts_first_codes_and_unchosen_note() {
    let dir = variation_project("luebeck-variations.ppen", false, "");
    for (lang, note, line) in [
        (
            "en",
            "course \"Schleife\" has 6 variations (forks or loops in Purple Pen) and none is chosen",
            "Schleife: 6 variations; printed: none; first codes: ABC, ACB, BAC, BCA, CAB, CBA",
        ),
        (
            "de",
            "Die Bahn „Schleife“ hat 6 Varianten",
            "Schleife: 6 Varianten; gedruckt: keine; erste Codes: ABC, ACB, BAC, BCA, CAB, CBA",
        ),
    ] {
        let o = run(lang, &["check", dir.path().to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
        let err = stderr(&o);
        assert!(err.contains(note), "{err}");
        assert!(err.contains("ABC, ACB, BAC, BCA, CAB, CBA. "), "{err}");
        assert!(err.contains(line), "{err}");
        assert!(!err.contains("Unchosen"), "{err}");
    }
}

#[test]
fn stale_team_table_warns_and_export_goes_on() {
    let dir = variation_project("luebeck-variations.ppen", true, "");
    let o = run("en", &["check", dir.path().to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    let err = stderr(&o);
    assert!(err.contains("the team table assigns \"Gabel C\""), "{err}");
    assert!(
        err.contains("Info: the team table names \"Staffel\" as courses with forks or loops"),
        "{err}"
    );
    let o = export_variations("en", dir.path(), &[]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(
        files_in(&dir.path().join("out")),
        ["Gabel A.pdf", "Gabel B.pdf", "Kurz.pdf", "Schleife ABC.pdf"]
    );
}

/// The text of the project file from the first line `header` on.
fn tail_from(dir: &Path, header: &str) -> String {
    let text = std::fs::read_to_string(dir.join(FILE_NAME)).unwrap();
    let at = text
        .find(header)
        .unwrap_or_else(|| panic!("no {header} in\n{text}"));
    text[at..].to_string()
}

#[test]
fn numbers_accept_on_a_variation_writes_the_base_row() {
    let dir = variation_project(
        "luebeck-variations.ppen",
        false,
        &variation_row("Gabel", &["A", "B"]),
    );
    let o = run(
        "en",
        &[
            "numbers",
            "accept",
            dir.path().to_str().unwrap(),
            "--course",
            "Gabel B",
            "--control",
            "31",
            "--sheet",
            "--direction",
            "90",
            "--gap",
            "1",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let numbers = tail_from(dir.path(), "[[numbers]]");
    assert!(numbers.contains("course = \"Gabel\"\n"), "{numbers}");
    assert!(!numbers.contains("Gabel B"), "{numbers}");
}

#[test]
fn descriptions_set_on_a_variation_writes_the_base_row() {
    let dir = variation_project(
        "luebeck-variations.ppen",
        false,
        &variation_row("Gabel", &["A", "B"]),
    );
    let o = run(
        "en",
        &[
            "descriptions",
            "set",
            dir.path().to_str().unwrap(),
            "--course",
            "Gabel A",
            "--at",
            "auto",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let rows = tail_from(dir.path(), "[[description_placements]]");
    assert!(rows.contains("course = \"Gabel\"\n"), "{rows}");
    assert!(!rows.contains("Gabel A"), "{rows}");
}

#[test]
fn masks_assign_on_a_variation_writes_the_base_row() {
    let dir = variation_project(
        "luebeck-variations.ppen",
        false,
        &variation_row("Gabel", &["A", "B"]),
    );
    let o = run(
        "en",
        &[
            "masks",
            "window",
            dir.path().to_str().unwrap(),
            "--course",
            "Gabel A",
            "--assign",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let loaded = project::load(&dir.path().join(FILE_NAME)).unwrap();
    let rows: Vec<_> = loaded
        .project
        .assignments
        .iter()
        .map(|a| (a.course.as_str(), a.mask.is_some(), a.variations.len()))
        .collect();
    assert_eq!(rows, [("Gabel", true, 2)]);
}

#[test]
fn check_json_has_variations_and_note_kinds() {
    let dir = variation_project(
        "luebeck-variations.ppen",
        false,
        &variation_row("Gabel", &["C"]),
    );
    let o = run("en", &["check", dir.path().to_str().unwrap(), "--json"]);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    let doc = json_of(&o);
    assert_eq!(doc["version"], 1);
    let gabel = &doc["variations"][0];
    assert_eq!(gabel["course"], "Gabel");
    assert_eq!(gabel["count"], 2);
    assert_eq!(gabel["first_codes"], serde_json::json!(["A", "B"]));
    assert_eq!(gabel["chosen"], serde_json::json!([]));
    assert!(gabel.get("controls").is_none(), "{gabel}");
    assert_eq!(doc["variations"][1]["course"], "Schleife");
    let notes = doc["course_file"].as_array().unwrap();
    let find = |kind: &str| {
        notes
            .iter()
            .find(|n| n["kind"] == kind)
            .unwrap_or_else(|| panic!("no {kind} in {doc}"))
    };
    assert_eq!(find("variation_unknown")["severity"], "error");
    assert_eq!(find("variation_unknown")["course"], "Gabel");
    assert_eq!(find("course_variations")["severity"], "warning");
}

#[test]
fn sheet_commands_reach_a_variation_the_project_does_not_choose() {
    let dir = variation_project("luebeck-variations.ppen", false, "");
    let project = dir.path().to_str().unwrap();
    let o = run(
        "en",
        &[
            "numbers",
            "accept",
            project,
            "--course",
            "Gabel A",
            "--control",
            "32",
            "--sheet",
            "--direction",
            "90",
            "--gap",
            "1",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let o = run("en", &["descriptions", project, "--course", "Gabel B"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(stdout(&o).contains("Gabel B"), "{}", stdout(&o));
    let o = run(
        "en",
        &[
            "masks",
            "window",
            project,
            "--course",
            "Schleife CAB",
            "--assign",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let o = run(
        "en",
        &[
            "descriptions",
            "set",
            project,
            "--course",
            "Gabel B",
            "--at",
            "auto",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let loaded = project::load(&dir.path().join(FILE_NAME)).unwrap();
    // The rows are the base courses'; no command chose a variation in the file.
    assert_eq!(loaded.project.numbers[0].course.as_deref(), Some("Gabel"));
    let rows: Vec<_> = loaded
        .project
        .assignments
        .iter()
        .map(|a| (a.course.as_str(), a.variations.len()))
        .collect();
    assert_eq!(rows, [("Schleife", 0)]);
    assert_eq!(loaded.project.description_placements[0].course, "Gabel");
}

#[test]
fn sheet_commands_refuse_the_name_of_a_course_with_forks_or_loops() {
    let dir = variation_project("luebeck-variations.ppen", false, "");
    let project = dir.path().to_str().unwrap();
    let cases: [&[&str]; 3] = [
        &[
            "numbers",
            "accept",
            project,
            "--course",
            "Gabel",
            "--control",
            "32",
            "--sheet",
        ],
        &["masks", "window", project, "--course", "Gabel"],
        &["descriptions", "accept", project, "--course", "Gabel"],
    ];
    for args in cases {
        let o = run("en", args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", stderr(&o));
        let err = stderr(&o);
        assert!(
            err.contains("course \"Gabel\" has forks or loops")
                && err.contains("\"Gabel A\"")
                && err.contains("A, B"),
            "{err}"
        );
        assert!(!err.contains("its courses are"), "{err}");
    }
    let o = run("de", cases[0]);
    assert!(
        stderr(&o).contains("„Gabel“ hat Gabelungen oder Schleifen"),
        "{}",
        stderr(&o)
    );
    // A code the course lacks names the valid ones.
    let o = run("en", &["masks", "window", project, "--course", "Gabel C"]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert!(
        stderr(&o).contains("course \"Gabel\" has no variation C"),
        "{}",
        stderr(&o)
    );
    // `descriptions` lists the printed variations of the course for its name, and refuses it without a choice.
    let o = run("en", &["descriptions", project, "--course", "Gabel"]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    let chosen = variation_project(
        "luebeck-variations.ppen",
        false,
        &variation_row("Gabel", &["B", "A"]),
    );
    let o = run(
        "en",
        &[
            "descriptions",
            chosen.path().to_str().unwrap(),
            "--course",
            "Gabel",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let out = stdout(&o);
    assert!(
        out.find("Gabel B").unwrap() < out.find("Gabel A").unwrap(),
        "{out}"
    );
    assert!(!out.contains("Kurz"), "{out}");
}

#[test]
fn check_warns_about_rows_of_a_variation() {
    let rows = format!(
        "{}[[assignments]]\ncourse = \"Gabel A\"\nlayout = \"a4\"\n{}",
        variation_row("Gabel", &["A"]),
        variation_row("Kurz", &["A"]),
    );
    let dir = variation_project("luebeck-variations.ppen", false, &rows);
    let o = run("en", &["check", dir.path().to_str().unwrap(), "--json"]);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    let doc = json_of(&o);
    let notes = doc["course_file"].as_array().unwrap();
    let find = |kind: &str| {
        notes
            .iter()
            .find(|n| n["kind"] == kind)
            .unwrap_or_else(|| panic!("no {kind} in {doc}"))
    };
    let row = find("stale_variation_row");
    assert_eq!(row["severity"], "warning");
    assert_eq!(row["course"], "Gabel A");
    let message = row["message"].as_str().unwrap();
    assert!(
        message.contains("[[assignments]]") && message.contains("course \"Gabel\""),
        "{message}"
    );
    assert_eq!(find("stale_variations")["course"], "Kurz");
    assert_eq!(doc["variations"][0]["count_saturated"], false);
}

/// A project from `init` with the course `Wende` alone, whose two parts a map flip joins: `check` finds no fault.
fn flip_project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(LUEBECK, dir.path().join("luebeck.omap")).unwrap();
    let fixture = Path::new(VARIATION_FIXTURES).join("luebeck-parts.ppen");
    let mut text = std::fs::read_to_string(fixture).unwrap();
    let mut cut = |from: &str, end: &str| {
        let start = text.find(from).unwrap();
        let len = text[start..].find(end).unwrap() + end.len();
        text.replace_range(start..start + len, "");
    };
    for id in [1, 3, 4, 5, 6] {
        cut(&format!("<course id=\"{id}\""), "</course>");
    }
    for _ in 0..3 {
        cut("<special-object", "</special-object>");
    }
    std::fs::write(dir.path().join("courses.ppen"), text).unwrap();
    let path = |name: &str| dir.path().join(name).to_str().unwrap().to_string();
    let event = path("event");
    let (map, courses) = (path("luebeck.omap"), path("courses.ppen"));
    let o = run(
        "en",
        &["init", &event, "--map", &map, "--courses", &courses],
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    dir
}

/// Exit code and messages of `check` in both languages: English, German.
fn checked(event: &Path) -> [(Option<i32>, String); 2] {
    ["en", "de"].map(|lang| {
        let o = run(lang, &["check", event.to_str().unwrap()]);
        (o.status.code(), stderr(&o))
    })
}

#[test]
fn check_passes_with_the_info_about_parts_and_fails_on_a_warning() {
    let dir = flip_project();
    let event = dir.path().join("event");
    let file = event.join(FILE_NAME);
    let clean = std::fs::read_to_string(&file).unwrap();
    let [(en, en_text), (de, de_text)] = checked(&event);
    assert_eq!((en, de), (Some(0), Some(0)), "{en_text}{de_text}");
    let info = "Info: course \"Wende\" has map exchanges or map flips and prints in 2 parts. Files: Wende.pdf. For one \
                sheet with the whole course, set split = false in the [[assignments]] row of course \"Wende\".";
    assert!(en_text.contains(info), "{en_text}");
    let info = "Zur Information: Die Bahn „Wende“ hat Kartenwechsel oder Kartenwenden und wird in 2 Teilen gedruckt. \
                Dateien: Wende.pdf. Für ein einziges Blatt mit der ganzen Bahn setzen Sie split = false in der Zeile \
                [[assignments]] der Bahn „Wende“.";
    assert!(de_text.contains(info), "{de_text}");

    // A row for a part that the course does not have.
    let row = "\n[[assignments]]\ncourse = \"Wende\"\npart = 3\nlayout = \"a3-4000\"\n";
    std::fs::write(&file, format!("{clean}{row}")).unwrap();
    let [(en, en_text), (de, de_text)] = checked(&event);
    assert_eq!((en, de), (Some(1), Some(1)), "{en_text}{de_text}");
    let stale = "row for part 3 of course \"Wende\", but the course has only 2 parts.";
    assert!(en_text.contains(stale), "{en_text}");
    let stale = "für Teil 3 der Bahn „Wende“, die Bahn hat aber nur 2 Teile.";
    assert!(de_text.contains(stale), "{de_text}");
}

#[test]
fn a_window_mask_of_the_whole_course_warns_on_its_parts() {
    let dir = flip_project();
    let event = dir.path().join("event");
    let args = |course: &str, more: &[&str]| {
        let mut args = vec!["masks", "window", "--course", course];
        args.extend_from_slice(more);
        args.push(event.to_str().unwrap());
        args.into_iter().map(String::from).collect::<Vec<_>>()
    };
    // Windows for the whole course, made while it prints on one sheet.
    let file = event.join(FILE_NAME);
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("{}\nsplit = false\n", text.trim_end())).unwrap();
    let o = run_owned("en", &args("Wende", &["--assign", "--radius", "8"]));
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let [(en, text), _] = checked(&event);
    assert_eq!(en, Some(0), "{text}");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("split = false\n", "")).unwrap();

    let [(en, en_text), (de, de_text)] = checked(&event);
    assert_eq!((en, de), (Some(1), Some(1)), "{en_text}{de_text}");
    for (part, there, dort) in [
        (
            1,
            "visit: control 33 and the finish.",
            "anlaufen: Posten 33 und das Ziel.",
        ),
        (
            2,
            "visit: the start and control 31.",
            "anlaufen: der Start und Posten 31.",
        ),
    ] {
        let command = format!("masks window --course \"Wende-{part}\" --assign");
        let line = |text: &str, start: String| {
            let mut lines = text.lines().filter(|l| l.starts_with(&start));
            lines
                .next()
                .unwrap_or_else(|| panic!("{start}: {text}"))
                .to_string()
        };
        let en = line(
            &en_text,
            format!("Note: on the sheet of part \"Wende-{part}\""),
        );
        assert!(en.contains(there) && en.contains(&command), "{en}");
        let de = line(
            &de_text,
            format!("Hinweis: Auf dem Blatt des Teils „Wende-{part}“"),
        );
        assert!(de.contains(dort) && de.contains(&command), "{de}");
    }
    let o = run("en", &["check", event.to_str().unwrap(), "--json"]);
    let doc = json_of(&o);
    let text = doc.to_string();
    assert_eq!(text.matches("\"part_mask_uncovers\"").count(), 2, "{text}");
    // The command takes the name the note gives.
    let o = run_owned("en", &args("Wende-1", &[]));
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
}

// ---- commands and JSON for the parts of a course ----

/// A project on `luebeck-parts.ppen` with the layouts `a4` and `a3` and `rows`. The plain course named like part 2 of
/// `Wechsel` is called `Andere` here, so that `Wechsel-2` means the part.
fn parts_project(rows: &str) -> tempfile::TempDir {
    let rows = format!("[[layouts]]\nid = \"a3\"\npaper = \"A3\"\n{rows}");
    let dir = variation_project("luebeck-parts.ppen", false, &rows);
    change_courses(dir.path(), "<name>Wechsel-2<", "<name>Andere<");
    dir
}

fn project_text(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(FILE_NAME)).unwrap()
}

/// Runs `args` with the project folder `dir` at the end: exit code and messages.
fn on_project(lang: &str, dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let mut args = args.to_vec();
    args.push(dir.to_str().unwrap());
    let o = run(lang, &args);
    (o.status.code(), stderr(&o))
}

const ACCEPT_31: [&str; 9] = [
    "numbers",
    "accept",
    "--control",
    "31",
    "--sheet",
    "--direction",
    "90",
    "--gap",
    "1",
];

#[test]
fn commands_that_draw_a_sheet_ask_for_a_part() {
    let row = "[[description_placements]]\ncourse = \"Wechsel\"\nat = \"auto\"\n";
    let dir = parts_project(row);
    let before = project_text(dir.path());
    let commands: [&[&str]; 3] = [
        &ACCEPT_31,
        &["masks", "window", "--assign"],
        &["descriptions", "accept"],
    ];
    for command in commands {
        let mut args = command.to_vec();
        args.extend(["--course", "Wechsel"]);
        let (code, text) = on_project("en", dir.path(), &args);
        assert_eq!(code, Some(2), "{text}");
        let wanted = "course \"Wechsel\" prints in parts, so name one of them: \"Wechsel-1\" and \"Wechsel-2\".";
        assert!(text.contains(wanted), "{text}");
        assert!(!text.contains("another course"), "{text}");
        let (code, text) = on_project("de", dir.path(), &args);
        assert_eq!(code, Some(2), "{text}");
        let wanted = "die Bahn „Wechsel“ wird in Teilen gedruckt, deshalb einen davon nennen: „Wechsel-1“ und „Wechsel-2“.";
        assert!(text.contains(wanted), "{text}");
        assert_eq!(project_text(dir.path()), before);
    }
    // In the fixture as it is `Wechsel-2` is a course of its own, and the list says so.
    let dir = variation_project("luebeck-parts.ppen", false, "");
    let mut args = ACCEPT_31.to_vec();
    args.extend(["--course", "Wechsel"]);
    let (_, text) = on_project("en", dir.path(), &args);
    assert!(
        text.contains("In commands, \"Wechsel-2\" means another course."),
        "{text}"
    );
}

#[test]
fn commands_given_a_part_write_the_row_of_the_part() {
    let rows = "[[assignments]] # by hand\ncourse = \"Wechsel\"\nlayout = \"a3\"\n\
                [[description_placements]]\ncourse = \"Wechsel\"\nat = \"auto\"\ncolumns = 2\n";
    let dir = parts_project(rows);
    let before = project_text(dir.path());
    let ran = |lang: &str, args: &[&str]| {
        let mut args = args.to_vec();
        args.extend(["--course", "Wechsel-2"]);
        let (code, text) = on_project(lang, dir.path(), &args);
        assert_eq!(code, Some(0), "{text}");
        text
    };
    let text = ran("en", &ACCEPT_31);
    assert!(
        text.contains("control 31 for part 2 of course \"Wechsel\" to"),
        "{text}"
    );
    let mut args = ACCEPT_31.to_vec();
    args.extend(["--course", "Wechsel-2"]);
    let (code, text) = on_project("de", dir.path(), &args);
    assert_eq!(code, Some(2), "{text}");
    assert!(
        text.contains("schon eine Korrektur für Teil 2 der Bahn „Wechsel“"),
        "{text}"
    );

    let text = ran("en", &["masks", "window", "--assign", "--radius", "8"]);
    assert!(
        text.contains("Part 2 of course \"Wechsel\" prints with it now, on layout a3."),
        "{text}"
    );
    let text = ran("de", &["descriptions", "accept"]);
    assert!(
        text.contains("Beschreibung von Teil 2 der Bahn „Wechsel“ in"),
        "{text}"
    );

    let text = project_text(dir.path());
    assert!(text.starts_with(&before), "{text}");
    let added = &text[before.len()..];
    assert_eq!(added.matches("course = \"Wechsel\"\npart = 2\n").count(), 3);
    // The part keeps the layout and the columns of the course.
    let row = "[[assignments]]\ncourse = \"Wechsel\"\npart = 2\nlayout = \"a3\"\nmask = \"window-Wechsel-2\"\n";
    assert!(added.contains(row), "{added}");
    let (_, placement) = added.split_once("[[description_placements]]").unwrap();
    assert!(placement.contains("columns = 2"), "{added}");
}

#[test]
fn a_command_given_a_part_of_a_variation_writes_the_row_of_its_course() {
    let dir = parts_project("");
    let args = ["masks", "window", "--assign", "--course", "Gabel A-2"];
    let (code, text) = on_project("en", dir.path(), &args);
    assert_eq!(code, Some(0), "{text}");
    let text = project_text(dir.path());
    assert!(
        text.contains(
            "course = \"Gabel\"\npart = 2\nlayout = \"a4\"\nmask = \"window-Gabel A-2\"\n"
        ),
        "{text}"
    );
}

#[test]
fn descriptions_set_writes_the_row_it_is_given() {
    let dir = parts_project("");
    let set = |lang: &str, course: &str, more: &[&str]| {
        let mut args = vec!["descriptions", "set", "--course", course];
        args.extend_from_slice(more);
        let (code, text) = on_project(lang, dir.path(), &args);
        assert_eq!(code, Some(0), "{text}");
        text
    };
    let text = set("en", "Wechsel", &["--cell-mm", "6"]);
    assert!(
        text.contains("Added the placement of course \"Wechsel\" to"),
        "{text}"
    );
    let whole = "[[description_placements]]\ncourse = \"Wechsel\"\nat = \"auto\"\ncell_mm = 6.0\n";
    assert!(project_text(dir.path()).ends_with(whole));
    let text = set("en", "Wechsel-2", &["--columns", "2", "--dry-run"]);
    assert!(
        text.contains("Part 2 of course \"Wechsel\" would get a placement row"),
        "{text}"
    );
    let text = set("de", "Wechsel-2", &["--columns", "2"]);
    assert!(
        text.contains("Platzierung von Teil 2 der Bahn „Wechsel“ in"),
        "{text}"
    );
    // The keys not given are those that applied to the part before; the course's row stays.
    let text = project_text(dir.path());
    let part = "[[description_placements]]\ncourse = \"Wechsel\"\npart = 2\nat = \"auto\"\ncell_mm = 6.0\ncolumns = 2\n";
    assert!(text.contains(whole) && text.ends_with(part), "{text}");
    let text = set("de", "Wechsel-2", &["--columns", "2"]);
    assert!(text.contains("Teil 2 der Bahn „Wechsel“ hat in"), "{text}");
}

#[test]
fn descriptions_accept_names_the_part_it_refuses() {
    let dir = parts_project("");
    let args = ["descriptions", "accept", "--course", "Wende-2"];
    let (code, text) = on_project("en", dir.path(), &args);
    assert_eq!(code, Some(2), "{text}");
    assert!(
        text.contains("no placement row for part 2 of course \"Wende\""),
        "{text}"
    );
    let (_, text) = on_project("de", dir.path(), &args);
    assert!(
        text.contains("keine Platzierungszeile für Teil 2 der Bahn „Wende“"),
        "{text}"
    );
}

#[test]
fn descriptions_lists_the_parts_of_a_course() {
    let dir = parts_project("");
    let project = dir.path().to_str().unwrap();
    let o = run("en", &["descriptions", project, "--course", "Wechsel"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let text = stdout(&o);
    let lines: Vec<&str> = text.lines().filter(|l| l.starts_with("Course ")).collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines[0].starts_with("Course \"Wechsel-1\""), "{text}");
    assert!(lines[1].starts_with("Course \"Wechsel-2\""), "{text}");
}

#[test]
fn a_corridor_takes_a_course_in_parts_and_a_part() {
    let dir = parts_project("");
    let corridor = |course: &str| {
        let points = "-40,10;10,20;60,15";
        let args = [
            "masks", "corridor", "--points", points, "--assign", "--course", course,
        ];
        let (code, text) = on_project("en", dir.path(), &args);
        assert_eq!(code, Some(0), "{text}");
        text
    };
    let text = corridor("Wechsel");
    assert!(
        text.contains("Course \"Wechsel\" prints with it now, on layout a4."),
        "{text}"
    );
    let text = corridor("Wechsel-1");
    assert!(
        text.contains("Part 1 of course \"Wechsel\" prints with it now, on layout a4."),
        "{text}"
    );
    let text = project_text(dir.path());
    let whole = "[[assignments]]\ncourse = \"Wechsel\"\nlayout = \"a4\"\nmask = \"corridor-1\"\n";
    let part =
        "[[assignments]]\ncourse = \"Wechsel\"\npart = 1\nlayout = \"a4\"\nmask = \"corridor-2\"\n";
    assert!(text.contains(whole) && text.contains(part), "{text}");
}

#[test]
fn the_advice_about_the_mask_of_a_part_works() {
    let dir = flip_project();
    let event = dir.path().join("event");
    let file = event.join(FILE_NAME);
    let text = std::fs::read_to_string(&file).unwrap();
    // A window mask for the whole course, made while it printed on one sheet.
    std::fs::write(&file, format!("{}\nsplit = false\n", text.trim_end())).unwrap();
    let args = ["masks", "window", "--course", "Wende", "--assign"];
    let (code, text) = on_project("en", &event, &args);
    assert_eq!(code, Some(0), "{text}");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("split = false\n", "")).unwrap();

    let uncovers = |text: &str| text.contains("leaves the map visible");
    let (code, text) = on_project("en", &event, &["check"]);
    assert!(code == Some(1) && uncovers(&text), "{text}");
    let mut advised = Vec::new();
    for line in text.lines().filter(|l| uncovers(l)) {
        let (_, command) = line.split_once("run masks window ").unwrap();
        let (command, _) = command.split_once(" and add the path").unwrap();
        advised.push(command.to_string());
    }
    let expected = [
        "--course \"Wende-1\" --assign",
        "--course \"Wende-2\" --assign",
    ];
    assert_eq!(advised, expected);
    for part in ["Wende-1", "Wende-2"] {
        let args = ["masks", "window", "--course", part, "--assign"];
        let (code, text) = on_project("en", &event, &args);
        assert_eq!(code, Some(0), "{text}");
    }
    let (code, text) = on_project("en", &event, &["check"]);
    assert!(code == Some(0) && !uncovers(&text), "{text}");
}

#[test]
fn a_part_with_a_mask_or_no_mask_of_its_own_is_refused() {
    let rows = "[[masks]]\nid = \"m\"\npolygons = [[[[0, 0], [9, 0], [9, 9], [0, 9]]]]\n\
                [[assignments]]\ncourse = \"Wechsel\"\npart = 1\nlayout = \"a4\"\nmask = \"m\"\n\
                [[assignments]]\ncourse = \"Wechsel\"\npart = 2\nlayout = \"a4\"\nno_mask = true\n";
    let dir = parts_project(rows);
    let before = project_text(dir.path());
    let window = |lang: &str, course: &str| {
        let args = ["masks", "window", "--assign", "--course", course];
        let (code, text) = on_project(lang, dir.path(), &args);
        assert_eq!(code, Some(2), "{text}");
        text
    };
    let text = window("en", "Wechsel-1");
    assert!(
        text.contains("part 1 of course \"Wechsel\" prints with the mask \"m\" already"),
        "{text}"
    );
    let text = window("en", "Wechsel-2");
    assert!(
        text.contains("the assignment of part 2 of course \"Wechsel\" has no_mask = true"),
        "{text}"
    );
    let text = window("de", "Wechsel-2");
    assert!(
        text.contains("die Zuordnung von Teil 2 der Bahn „Wechsel“ hat no_mask = true"),
        "{text}"
    );
    assert_eq!(project_text(dir.path()), before);
}

#[test]
fn two_corrections_of_a_control_for_one_part_are_named() {
    let row = "[[numbers]]\ncontrol = \"31\"\ncourse = \"Wechsel\"\npart = 2\ndirection = 1.0\n";
    let dir = parts_project(&format!("{row}{row}"));
    let (code, text) = on_project("en", dir.path(), &["check"]);
    assert_eq!(code, Some(1), "{text}");
    let wanted = "part 2 of course \"Wechsel\" has a correction for control 31 already";
    assert!(text.contains(wanted), "{text}");
    let (_, text) = on_project("de", dir.path(), &["check"]);
    let wanted = "Teil 2 der Bahn „Wechsel“ hat schon eine Korrektur für Posten 31";
    assert!(text.contains(wanted), "{text}");
}

#[test]
fn an_unknown_course_message_lists_the_courses_in_parts() {
    let dir = parts_project("");
    let project = dir.path().to_str().unwrap();
    let known = "\"Wechsel\", \"Wechsel-1\", \"Wechsel-2\", \"Wende\", \"Wende-1\"";
    for args in [
        &["export", project, "--course", "Nope"][..],
        &["descriptions", "set", project, "--course", "Nope"],
    ] {
        let o = run("en", args);
        assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
        assert!(stderr(&o).contains(known), "{}", stderr(&o));
    }
}

#[test]
fn variant_with_a_part_says_how_to_select_the_part() {
    let dir = parts_project("");
    let variant = |lang: &str, code: &str| {
        let args = ["export", "--course", "Gabel", "--variant", code];
        let (exit, text) = on_project(lang, dir.path(), &args);
        assert_eq!(exit, Some(2), "{text}");
        text
    };
    let text = variant("en", "A-2");
    assert!(text.contains("--course \"Gabel A-2\""), "{text}");
    let text = variant("de", "A-2");
    assert!(text.contains("--course \"Gabel A-2\""), "{text}");
    let text = variant("en", "Z-2");
    assert!(text.contains("has no variation Z-2"), "{text}");
    // Variation A has two parts.
    for code in ["A-7", "A-0", "A-02"] {
        let text = variant("en", code);
        assert!(text.contains(&format!("has no variation {code}")), "{text}");
    }
    let whole =
        parts_project("[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\nsplit = false\n");
    let args = ["export", "--course", "Gabel", "--variant", "A-2"];
    let (_, text) = on_project("en", whole.path(), &args);
    assert!(text.contains("has no variation A-2"), "{text}");
    // The name stands for another course, so the message does not send there.
    change_courses(dir.path(), "<name>Andere<", "<name>Gabel A-2<");
    let text = variant("en", "A-2");
    assert!(text.contains("has no variation A-2"), "{text}");
}

#[test]
fn export_names_the_file_of_a_flip_pair_once() {
    let dir = parts_project("");
    let out = |lang: &str, course: &str| {
        let o = export_variations(lang, dir.path(), &["--course", course]);
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
        stderr(&o)
    };
    let written = |text: &str| -> Vec<String> {
        let lines = text
            .lines()
            .filter(|l| l.contains(".pdf") && !l.starts_with("Info: "));
        lines.map(String::from).collect()
    };
    let text = out("en", "Wende");
    let lines = written(&text);
    assert_eq!(lines.len(), 1, "{text}");
    assert!(
        lines[0].ends_with("Wende.pdf: front \"Wende-1\", back \"Wende-2\"."),
        "{text}"
    );
    // The line about the file stands in front of its first page.
    let places = [
        "Wende.pdf: front",
        "Page 1, course \"Wende-1\" on layout a4: ",
        "Page 2, course \"Wende-2\" on layout a4: ",
    ]
    .map(|part| text.find(part).unwrap_or_else(|| panic!("{part}: {text}")));
    assert!(places.is_sorted(), "{text}");
    let text = out("de", "Wende");
    assert!(
        text.contains("Wende.pdf geschrieben: Vorderseite „Wende-1“, Rückseite „Wende-2“."),
        "{text}"
    );
    // One side alone, and parts that a map exchange separates, have files of their own.
    let text = out("en", "Wende-2");
    assert!(
        text.contains("Wende-2.pdf for course \"Wende-2\""),
        "{text}"
    );
    assert_eq!(written(&out("en", "Wechsel")).len(), 2);
}

#[test]
fn json_names_the_course_the_part_and_the_page() {
    let dir = parts_project("");
    let o = export_variations("en", dir.path(), &["--json"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let doc = json_of(&o);
    assert_eq!(doc["version"], 1);
    let of = |list: &serde_json::Value, course: &str| {
        let list = list.as_array().unwrap();
        let found = list.iter().find(|f| f["course"] == course);
        found.unwrap_or_else(|| panic!("{course}")).clone()
    };
    let files = &doc["files"];
    let (front, back) = (of(files, "Wende-1"), of(files, "Wende-2"));
    assert_eq!(front["path"], back["path"]);
    for (file, n) in [(&front, 1), (&back, 2)] {
        assert_eq!(file["base_course"], "Wende");
        assert_eq!((&file["part"], &file["page"]), (&n.into(), &n.into()));
    }
    let single = of(files, "Wechsel-2");
    assert_eq!(single["base_course"], "Wechsel");
    assert_eq!(single["part"], 2);
    assert!(single.get("page").is_none(), "{single}");
    let plain = |value: &serde_json::Value| {
        for field in ["base_course", "part", "page"] {
            assert!(value.get(field).is_none(), "{field}: {value}");
        }
    };
    plain(&of(files, "Andere"));

    let o = run("en", &["check", dir.path().to_str().unwrap(), "--json"]);
    let doc = json_of(&o);
    assert_eq!(doc["version"], 1);
    let sheet = of(&doc["courses"], "Wende-2");
    assert_eq!(
        (&sheet["base_course"], &sheet["part"]),
        (&"Wende".into(), &2.into())
    );
    plain(&of(&doc["courses"], "Andere"));
    plain(&doc["layouts"][0]);

    // The single file has one entry, as before.
    let o = export_variations("en", dir.path(), &["--json", "--single-file"]);
    let doc = json_of(&o);
    assert_eq!(doc["files"].as_array().unwrap().len(), 1);
    plain(&doc["files"][0]);
}

#[test]
fn init_writes_one_row_for_a_course_in_parts() {
    let dir = flip_project();
    let event = dir.path().join("event");
    let before = project_text(&event);
    assert_eq!(before.matches("[[assignments]]").count(), 1, "{before}");
    assert!(!before.contains("part = "), "{before}");
    let update = || {
        let o = run("en", &["init", event.to_str().unwrap(), "--update"]);
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
        stdout(&o)
    };
    let text = update();
    assert!(!text.contains("Wende-"), "{text}");
    assert_eq!(project_text(&event), before);
    // Without its row the course gets one again.
    let start = before.find("[[assignments]]").unwrap();
    std::fs::write(event.join(FILE_NAME), &before[..start]).unwrap();
    update();
    let after = project_text(&event);
    assert_eq!(after.matches("[[assignments]]").count(), 1, "{after}");
    assert!(!after.contains("part = "), "{after}");
    update();
    assert_eq!(project_text(&event), after);
}

#[test]
fn the_advice_for_a_number_never_names_another_course() {
    // On part 2 of `Wechsel` this puts the number of 31 on the leg to the finish.
    let dir = parts_project(
        "[[numbers]]\ncontrol = \"31\"\nlayout = \"a4\"\ndirection = 51.0\ngap_mm = 1.0\n",
    );
    // A course of its own beside part 2 of `Wechsel`.
    change_courses(dir.path(), "<name>Andere<", "<name>Wechsel-2<");
    let advice = |lang: &str| -> Vec<String> {
        let (_, text) = on_project(lang, dir.path(), &["check"]);
        let row = |l: &&str| l.contains("[[numbers]]") && l.contains("direction = ");
        let lines: Vec<String> = text.lines().filter(row).map(String::from).collect();
        assert!(!lines.is_empty(), "{text}");
        lines
    };
    for (lang, course, control) in [
        ("en", "\"Wechsel\" as course, part = 2", "\"31\" as control"),
        ("de", "„Wechsel“ als course, part = 2", "„31“ als control"),
    ] {
        for line in advice(lang) {
            assert!(line.contains(course) && line.contains(control), "{line}");
            assert!(!line.contains("numbers accept"), "{line}");
        }
    }
    // The row as the note gives it moves the number of the part and leaves the course `Wechsel-2` alone.
    let line = advice("en").remove(0);
    let value = |key: &str| -> f64 {
        let (_, rest) = line.split_once(&format!("{key} = ")).unwrap();
        let end = rest.find([' ', ',']).unwrap();
        rest[..end].trim_end_matches('.').parse().unwrap()
    };
    let (direction, gap) = (value("direction"), value("gap_mm"));
    let file = dir.path().join(FILE_NAME);
    let text = project_text(dir.path());
    let row = format!(
        "{text}\n[[numbers]]\ncontrol = \"31\"\ncourse = \"Wechsel\"\npart = 2\n\
         direction = {direction}\ngap_mm = {gap}\n"
    );
    std::fs::write(&file, row).unwrap();
    let (_, text) = on_project("en", dir.path(), &["check"]);
    assert!(!text.contains("part = 2, direction"), "{text}");
}

#[test]
fn variant_with_the_name_of_a_sheet_is_refused() {
    let dir = parts_project("");
    let export = |lang: &str, course: &str, code: &str| {
        let args = ["export", "--course", course, "--variant", code];
        let (exit, text) = on_project(lang, dir.path(), &args);
        assert_eq!(exit, Some(2), "{course}: {text}");
        text
    };
    for lang in ["en", "de"] {
        let text = export(lang, "Wende-1", "B");
        assert!(text.contains("--course \"Wende-1\""), "{text}");
        for (course, code) in [("Gabel A", "B"), ("Gabel A", "A"), ("Gabel A-2", "A")] {
            let text = export(lang, course, code);
            assert!(text.contains(&format!("--course \"{course}\"")), "{text}");
            assert!(text.contains("--course \"Gabel\" --variant"), "{text}");
        }
    }
    let text = export("en", "Wende-7", "A");
    assert!(text.contains("has no course \"Wende-7\""), "{text}");
    let text = export("en", "Gabel Z", "A");
    assert!(text.contains("has no variation Z"), "{text}");
    assert!(!dir.path().join("out").exists());
    // A real course with forks that has the name of a part keeps its variants.
    change_courses(dir.path(), "<name>Gabel<", "<name>Wende-1<");
    let args = ["export", "--course", "Wende-1", "--variant", "A"];
    let (exit, text) = on_project("en", dir.path(), &args);
    assert_eq!(exit, Some(0), "{text}");
    assert!(dir.path().join("out/Wende-1 A-1.pdf").exists(), "{text}");
}

#[test]
fn an_export_of_some_courses_names_only_their_files() {
    let dir = parts_project("");
    let infos = |args: &[&str]| -> Vec<String> {
        let o = export_variations("en", dir.path(), args);
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
        let text = stderr(&o);
        let about = |l: &&str| l.contains("prints in") || l.contains("map flip comes before");
        text.lines().filter(about).map(String::from).collect()
    };
    let one = infos(&["--course", "Wechsel-1"]);
    assert_eq!(one.len(), 1, "{one:?}");
    assert!(one[0].contains("course \"Wechsel\"") && one[0].contains("Files: Wechsel-1.pdf."));
    let all = infos(&[]);
    assert!(all.len() > 2, "{all:?}");
    assert_eq!(infos(&["--course", "Andere"]), [""; 0]);
}

#[test]
fn a_message_never_offers_a_variation_whose_name_another_course_has() {
    let dir = parts_project("");
    change_courses(dir.path(), "<name>Andere<", "<name>Gabel A<");
    let (exit, text) = on_project("en", dir.path(), &["masks", "window", "--course", "Gabel"]);
    assert_eq!(exit, Some(2), "{text}");
    assert!(text.contains("such as \"Gabel B\""), "{text}");
    assert!(text.contains("\"Gabel A\" means another course"), "{text}");
    let (exit, text) = on_project("en", dir.path(), &["export", "--course", "Gabel"]);
    assert_eq!(exit, Some(2), "{text}");
    assert!(text.contains("--course \"Gabel\" --variant CODE"), "{text}");
    assert!(!text.contains("Gabel CODE"), "{text}");
}
