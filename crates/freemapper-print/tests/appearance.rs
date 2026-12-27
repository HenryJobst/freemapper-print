// SPDX-License-Identifier: AGPL-3.0-or-later

//! The appearance settings of a Purple Pen file on the course sheets (ADR 0096).

use std::path::{Path, PathBuf};

use freemapper_print::appearance::{AppearanceNote, Difference};
use freemapper_print::courses::{LoadedCourses, load_courses};
use freemapper_print::numbers::resolve;
use freemapper_print::omap::read::read_map_file;
use freemapper_print::project::{self, FILE_NAME, LoadedProject};
use freemapper_print::render::page::{RenderedPage, Shape, SheetItem};
use freemapper_print::sheet::{LogoCache, SheetNote, SheetReport, render_course_sheet};

const FULL: &str = "control-circle-size-ratio=\"1.5\" line-width-ratio=\"0.5\" number-size-ratio=\"1.25\" \
    number-bold=\"true\" number-outline-width=\"0.3\" center-dot-diameter=\"0.4\" purple-cyan=\"0.1\" \
    purple-magenta=\"0.9\" purple-yellow=\"0.2\" purple-black=\"0\"";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A sprint project with the Lübeck map and the course file `ppen`, whose empty `course-appearance` gets `settings`.
/// `sources` goes into `[sources]`, `body` after the layout `a4`.
fn dir(ppen: &Path, settings: &str, sources: &str, body: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let map = root().join("../../tests/fixtures/examples/luebeck-competition-courses/luebeck.omap");
    std::fs::copy(map, dir.path().join("m.omap")).unwrap();
    let text = std::fs::read_to_string(ppen).unwrap();
    let plain = "<course-appearance />";
    assert!(text.contains(plain));
    let text = text.replace(plain, &format!("<course-appearance {settings} />"));
    std::fs::write(dir.path().join("c.ppen"), text).unwrap();
    let path = dir.path().join(FILE_NAME);
    let head = format!(
        "format = 1\n[event]\ntitle = \"T\"\n[sources]\nmap = \"m.omap\"\ncourses = \"c.ppen\"\n{sources}\n\
         [map]\nkind = \"sprint\"\n[[layouts]]\nid = \"a4\"\n"
    );
    std::fs::write(&path, format!("{head}{body}")).unwrap();
    (dir, path)
}

fn plain_courses() -> PathBuf {
    root().join("../../tests/fixtures/examples/luebeck-competition-courses/courses.ppen")
}

struct Drawn {
    project: LoadedProject,
    courses: LoadedCourses,
    page: RenderedPage,
    report: SheetReport,
}

/// The sheet of the course `name`.
fn draw(path: &Path, name: &str) -> Drawn {
    let project = project::load(path).unwrap();
    let map = read_map_file(&project.map_path()).unwrap();
    let courses = load_courses(&project, &map).unwrap().unwrap();
    let course = courses
        .event
        .courses
        .iter()
        .find(|c| c.name == name)
        .unwrap();
    let layout = &project.project.layouts[0];
    let (page, report) =
        render_course_sheet(&project, &map, &courses, course, layout, &LogoCache::new()).unwrap();
    Drawn {
        project,
        courses,
        page,
        report,
    }
}

/// Diameter (line centre to line centre) and line width of the closed circles of the lower layer.
fn circles(page: &RenderedPage) -> Vec<(f64, f64)> {
    page.overprint
        .lower
        .iter()
        .filter_map(|s| match s {
            Shape::Stroke {
                path,
                closed: true,
                width,
                ..
            } if path.len() > 10 => {
                let xs = || path.iter().map(|p| p.0);
                let d = xs().fold(f64::MIN, f64::max) - xs().fold(f64::MAX, f64::min);
                Some((d, *width))
            }
            _ => None,
        })
        .collect()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

/// The font size and weight of the control numbers.
fn numbers(page: &RenderedPage) -> Vec<(f64, bool)> {
    page.overprint
        .upper
        .iter()
        .filter_map(|s| match s {
            Shape::Text { size, bold, .. } => Some((*size, *bold)),
            _ => None,
        })
        .collect()
}

fn dots(page: &RenderedPage) -> usize {
    page.overprint
        .upper
        .iter()
        .filter(|s| matches!(s, Shape::Fill { .. }))
        .count()
}

#[test]
fn a_sheet_takes_the_settings_of_the_course_file() {
    let (_d, path) = dir(&plain_courses(), "", "", "");
    let plain = draw(&path, "A");
    let (_d, path) = dir(&plain_courses(), FULL, "", "");
    let own = draw(&path, "A");

    let (before, after) = (circles(&plain.page), circles(&own.page));
    assert_eq!(before.len(), after.len());
    assert!(before.len() > 3);
    for ((d, w), (own_d, own_w)) in before.iter().zip(&after) {
        assert!(
            near(*own_d, d * 1.5) && near(*own_w, w * 0.5),
            "{d} {own_d}"
        );
    }
    let (before, after) = (numbers(&plain.page), numbers(&own.page));
    assert!(!before.is_empty() && before.len() == after.len());
    for ((size, _), (own_size, bold)) in before.iter().zip(&after) {
        assert!(near(*own_size, size * 1.25) && *bold, "{size} {own_size}");
    }
    assert_eq!((dots(&plain.page), dots(&own.page)), (0, after.len()));
    let white = own
        .page
        .overprint
        .own
        .iter()
        .filter(|i| {
            matches!(
                i,
                SheetItem::Shape {
                    shape: Shape::Text { .. },
                    ..
                }
            )
        })
        .count();
    assert_eq!(white, 2 * after.len());
    assert_eq!(own.page.overprint.colour.cmyk, [0.1, 0.9, 0.2, 0.0]);
    let [AppearanceNote::Applied(d)] = &own.courses.appearance_notes[..] else {
        panic!("{:?}", own.courses.appearance_notes);
    };
    assert_eq!(d.len(), 7);
}

#[test]
fn the_standard_key_draws_the_plain_sheet() {
    let (_d, path) = dir(&plain_courses(), "", "", "");
    let plain = draw(&path, "A");
    let (_d, path) = dir(
        &plain_courses(),
        FULL,
        "course_appearance = \"standard\"",
        "",
    );
    let standard = draw(&path, "A");
    assert_eq!(standard.page.overprint, plain.page.overprint);
    assert!(matches!(
        standard.courses.appearance_notes[..],
        [AppearanceNote::Unused(_)]
    ));
    let written = toml::to_string(&standard.project.project).unwrap();
    assert!(written.contains("course_appearance = \"standard\""));
    let written = toml::to_string(&plain.project.project).unwrap();
    assert!(!written.contains("course_appearance"));
}

#[test]
fn an_unknown_key_value_is_refused() {
    let (_d, path) = dir(&plain_courses(), "", "course_appearance = \"purple\"", "");
    assert!(project::load(&path).is_err());
}

/// The gap between each number of course A and its circle, with circles twice as large; `automatic` takes the
/// positions out of the course file.
fn gaps_from_large_circles(automatic: bool) -> (Vec<f64>, Vec<SheetNote>) {
    let settings = "control-circle-size-ratio=\"2\"";
    let (d, path) = dir(&plain_courses(), settings, "", "");
    if automatic {
        let file = d.path().join("c.ppen");
        let text = std::fs::read_to_string(&file).unwrap();
        let kept: Vec<&str> = text
            .lines()
            .filter(|l| !l.contains("<number-location"))
            .collect();
        assert!(kept.len() < text.lines().count());
        std::fs::write(&file, kept.join("\n")).unwrap();
    }
    let own = draw(&path, "A");
    let report = &own.report;
    let gaps = report
        .numbers
        .iter()
        .zip(&report.number_anchors)
        .map(|((_, centre), anchor)| {
            let (w, h) = anchor.size;
            let dx = ((centre.0 - anchor.centre.0).abs() - w / 2.0).max(0.0);
            let dy = ((centre.1 - anchor.centre.1).abs() - h / 2.0).max(0.0);
            dx.hypot(dy) - anchor.outer_r
        })
        .collect();
    (gaps, report.notes.clone())
}

#[test]
fn an_automatic_number_keeps_its_gap_from_a_larger_circle() {
    let (gaps, _) = gaps_from_large_circles(true);
    assert!(!gaps.is_empty());
    assert!(gaps.iter().all(|g| *g > 0.49), "{gaps:?}");
}

/// Its place is the course setter's; the sheet reports it and does not move it.
#[test]
fn a_number_placed_in_the_file_stays_and_is_reported_when_the_circle_reaches_it() {
    let (gaps, notes) = gaps_from_large_circles(false);
    assert!(gaps.iter().any(|g| *g < 0.0), "{gaps:?}");
    assert!(
        notes.iter().any(|n| matches!(
            n,
            SheetNote::NumberGapOutOfRange { .. } | SheetNote::NumberConflict(_)
        )),
        "{notes:?}"
    );
}

/// The correction was made before the file had settings. They move no number, so it is not stale.
#[test]
fn settings_do_not_make_a_number_correction_stale() {
    let (_d, path) = dir(&plain_courses(), "", "", "");
    let plain = draw(&path, "A");
    let course = &plain.courses.event.courses[0];
    let (code, seen) = resolve(
        course,
        &plain.courses.event,
        &plain.project,
        "a4",
        project::RowKey::whole(&course.name),
        &Default::default(),
    )
    .into_iter()
    .find_map(|n| Some((n.control, n.base?)))
    .expect("the fixture places numbers");
    let body = |gap: f64| {
        format!(
            "[[numbers]]\ncontrol = \"{}\"\ncourse = \"{}\"\ndirection = 90.0\ngap_mm = 2.0\n\
             base_seen = {{ direction = {}, gap_mm = {gap} }}\n",
            code, course.name, seen.direction
        )
    };
    for settings in [
        "",
        "control-circle-size-ratio=\"1.2\"",
        "line-width-ratio=\"1.3\"",
        "number-size-ratio=\"2\"",
        "number-outline-width=\"0.3\"",
    ] {
        let (_d, path) = dir(&plain_courses(), settings, "", &body(seen.gap_mm));
        let own = draw(&path, &course.name);
        assert_eq!(own.project.project.numbers.len(), 1);
        assert!(
            own.courses.stale.is_empty(),
            "{settings}: {:?}",
            own.courses.stale
        );
    }
    // A number the file has moved is still reported.
    let (_d, path) = dir(&plain_courses(), "", "", &body(seen.gap_mm + 3.0));
    assert_eq!(draw(&path, &course.name).courses.stale.len(), 1);
}

#[test]
fn a_printed_variation_takes_the_settings() {
    let ppen = root().join("tests/fixtures/courses/luebeck-variations.ppen");
    let body = "[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\nvariations = [\"A\"]\n";
    let (_d, path) = dir(&ppen, FULL, "", body);
    let own = draw(&path, "Gabel A");
    assert!(dots(&own.page) > 0);
    assert!(circles(&own.page).iter().all(|(_, w)| near(*w, 0.175)));
}

/// The rest of the file is good, so it prints after the standard, and the note names the setting.
#[test]
fn a_setting_without_a_usable_value_costs_the_file_its_settings_only() {
    for (bad, name) in [
        (
            "control-circle-size-ratio=\"NaN\"",
            "control-circle-size-ratio",
        ),
        ("number-bold=\"yes\"", "number-bold"),
    ] {
        let settings = format!("{bad} center-dot-diameter=\"0.4\"");
        let (_d, path) = dir(&plain_courses(), &settings, "", "");
        let own = draw(&path, "A");
        assert!(
            matches!(&own.courses.appearance_notes[..], [AppearanceNote::NotRead(why)] if why.contains(name)),
            "{:?}",
            own.courses.appearance_notes
        );
        assert_eq!(dots(&own.page), 0);
    }
}

/// Texts and punch patterns that another reader refuses say nothing about the look.
#[test]
fn many_own_texts_leave_the_settings_alone() {
    let texts: String = (0..5000)
        .map(|i| {
            format!(
                "<custom-symbol-text iof-2004-ref=\"{i}\"><symbol-text lang=\"de\">x</symbol-text>\
                 </custom-symbol-text>"
            )
        })
        .collect();
    let (d, path) = dir(&plain_courses(), FULL, "", "");
    let file = d.path().join("c.ppen");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        text.replacen("</event>", &format!("{texts}</event>"), 1),
    )
    .unwrap();
    let own = draw(&path, "A");
    assert!(matches!(
        own.courses.appearance_notes[..],
        [AppearanceNote::Applied(_)]
    ));
    assert!(dots(&own.page) > 0);
}

#[test]
fn a_value_outside_its_limits_leaves_the_other_settings_alone() {
    let (_d, path) = dir(
        &plain_courses(),
        "control-circle-size-ratio=\"0\" line-width-ratio=\"2\"",
        "",
        "",
    );
    let own = draw(&path, "A");
    let notes = &own.courses.appearance_notes;
    assert_eq!(
        notes[0],
        AppearanceNote::Applied(vec![Difference::Line(2.0)])
    );
    assert!(matches!(notes[1], AppearanceNote::OutOfRange { value, .. } if value == 0.0));
    assert!(circles(&own.page).iter().all(|(_, w)| near(*w, 0.7)));
}
