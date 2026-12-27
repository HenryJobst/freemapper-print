// SPDX-License-Identifier: AGPL-3.0-or-later

//! Courses with map exchanges print as one sheet per part, on the fixture `luebeck-parts.ppen`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use freemapper_print::course::fit::FitOptions;
use freemapper_print::course::{Course, CourseFilter, Special, fit, read_ppen};
use freemapper_print::courses::{
    CorrectionScope, LoadedCourses, MaskNote, RowTable, SheetRows, Stale, StopName,
    fit_course_file, layout_for, load_courses, mask_for, read_course_file,
};
use freemapper_print::describe::{
    BoxShape, BoxSource, Cell, DescriptionHeader, Row, description_box,
};
use freemapper_print::export::{
    SelectError, course_pdf_paths, course_sheet_pdf, course_sheet_report, export_courses,
    export_courses_single_file, name_written_files, select_courses, select_for_run,
};
use freemapper_print::numbers::{Conflict, Level, resolve};
use freemapper_print::omap::read::read_map_file;
use freemapper_print::omap::{MapCoord, MapDocument};
use freemapper_print::parts::{MAX_PARTS_PER_COURSE, Named, PartNote, SplitCourse, part_groups};
use freemapper_print::print::Orientation;
use freemapper_print::project::{self, FILE_NAME, LayoutSpec, LoadedProject, SheetLang};
use freemapper_print::render::bounds::shape_bounds;
use freemapper_print::render::page::{RenderedPage, Shape, SheetItem};
use freemapper_print::sheet::{
    LogoCache, PartMaskRemedy, SheetNote, SheetReport, course_event_notes, map_to_page_mm,
    render_course_sheet, sheet_layout,
};
use freemapper_print::variations::{SelectionError, VariantRequest, resolve_selection};

const GABEL: &str =
    "[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\nvariations = [\"A\", \"B\"]\n";

fn fixture() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/courses/luebeck-parts.ppen"
    );
    std::fs::read_to_string(path).unwrap()
}

/// `text` with `from`, which it holds once, replaced.
fn swap(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from}");
    text.replace(from, to)
}

/// The fixture with `more` before its end.
fn fixture_with(more: &str) -> String {
    let end = "</course-scribe-event>";
    swap(&fixture(), end, &format!("{more}{end}"))
}

/// The fixture where part `part` (Purple Pen counts from 0) of the course named `name` shows the finish.
fn showing_finish(name: &str, part: u32) -> String {
    let from = format!("<name>{name}</name>");
    swap(
        &fixture(),
        &from,
        &format!("{from}\n    <part-options part=\"{part}\" show-finish=\"true\" />"),
    )
}

/// A project on the Lübeck map with the course file `body` and `rows` after the layout `a4`.
struct Printed {
    _dir: tempfile::TempDir,
    project: LoadedProject,
    map: MapDocument,
    courses: LoadedCourses,
}

fn printed(body: &str, rows: &str) -> Printed {
    let dir = tempfile::tempdir().unwrap();
    let map = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/maps/luebeck.omap");
    std::fs::copy(map, dir.path().join("m.omap")).unwrap();
    std::fs::write(dir.path().join("c.ppen"), body).unwrap();
    let path = dir.path().join(FILE_NAME);
    std::fs::write(
        &path,
        format!(
            "format = 1\n[event]\ntitle = \"T\"\nlang = \"en\"\n[sources]\nmap = \"m.omap\"\n\
             courses = \"c.ppen\"\n[map]\nkind = \"sprint\"\n[[layouts]]\nid = \"a4\"\n{rows}"
        ),
    )
    .unwrap();
    let project = project::load(&path).unwrap();
    let map = read_map_file(&project.map_path()).unwrap();
    let courses = load_courses(&project, &map).unwrap().unwrap();
    Printed {
        _dir: dir,
        project,
        map,
        courses,
    }
}

impl Printed {
    fn names(&self) -> Vec<&str> {
        let courses = self.courses.event.courses.iter();
        courses.map(|c| c.name.as_str()).collect()
    }

    fn part(&self, course: &str, number: u32) -> &Course<MapCoord> {
        let is = |c: &&Course<MapCoord>| {
            c.part
                .as_ref()
                .is_some_and(|p| p.course == course && p.number == number)
        };
        let mut found = self.courses.event.courses.iter().filter(is);
        found
            .next()
            .unwrap_or_else(|| panic!("no part {number} of {course} in {:?}", self.names()))
    }

    fn whole(&self, name: &str) -> &Course<MapCoord> {
        let course = self.courses.course(name).unwrap();
        assert!(course.part.is_none(), "{name} is a part");
        course
    }

    fn sheet(&self, course: &Course<MapCoord>) -> (RenderedPage, SheetReport) {
        let (layout, _) = layout_for(&self.project.project, self.courses.row_key(course));
        render_course_sheet(
            &self.project,
            &self.map,
            &self.courses,
            course,
            layout,
            &LogoCache::new(),
        )
        .unwrap()
    }

    fn pdf(&self, course: &Course<MapCoord>) -> Vec<u8> {
        course_sheet_pdf(
            &self.project,
            &self.map,
            &self.courses,
            course,
            &LogoCache::new(),
        )
        .unwrap()
        .0
    }

    /// The rows of the description of `course` as short strings.
    fn rows(&self, course: &Course<MapCoord>) -> Vec<String> {
        let source = BoxSource {
            course,
            event: &self.courses.event,
            descriptions: &self.courses.descriptions,
            header: &DescriptionHeader::default(),
            lang: SheetLang::En,
            map_scale: 4000,
        };
        let cell = |c: &Cell| match c {
            Cell::Text(t) | Cell::Symbol(t) => t.clone(),
            _ => String::new(),
        };
        let shown = description_box(&source, BoxShape::default(), 6.0).rows;
        shown
            .iter()
            .filter_map(|r| match r {
                Row::Control(cells, _) => Some(format!("{} {}", cell(&cells[0]), cell(&cells[1]))),
                Row::Instruction { symbol, text, .. } => {
                    Some(format!("{} {text}", symbol.as_deref().unwrap_or("?")))
                }
                Row::Text(_, text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }
}

/// The page point of the course file's point `at` (mm, y up) on a sheet at the map scale.
fn on_page(page: &RenderedPage, at: (f64, f64)) -> (f64, f64) {
    map_to_page_mm(page.page_mm, page.centre_mm, 1.0, (at.0, -at.1))
}

/// Whether a line of the overprint of `page` comes within `reach` mm of the course file's point `at`.
fn line_near(page: &RenderedPage, at: (f64, f64), reach: f64) -> bool {
    let (x, y) = on_page(page, at);
    let near = |a: (f64, f64), b: (f64, f64)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 {
            (((x - a.0) * dx + (y - a.1) * dy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (a.0 + t * dx - x).hypot(a.1 + t * dy - y) < reach
    };
    let o = &page.overprint;
    o.lower.iter().chain(&o.upper).any(|s| match s {
        Shape::Stroke { path, .. } => path.windows(2).any(|w| near(w[0], w[1])),
        _ => false,
    })
}

/// Whether a symbol of the overprint, smaller than 10 mm, has its middle within 3 mm of `at`.
fn symbol_at(page: &RenderedPage, at: (f64, f64)) -> bool {
    let (x, y) = on_page(page, at);
    let o = &page.overprint;
    let boxes = o.lower.iter().chain(&o.upper).filter_map(shape_bounds);
    let mut small = boxes.filter(|(a, b)| b.0 - a.0 < 10.0 && b.1 - a.1 < 10.0);
    small.any(|(a, b)| ((a.0 + b.0) / 2.0 - x).hypot((a.1 + b.1) / 2.0 - y) < 3.0)
}

/// The texts of the course overprint.
fn overprint_texts(page: &RenderedPage) -> Vec<&str> {
    let upper = page.overprint.upper.iter();
    upper
        .filter_map(|s| match s {
            Shape::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The texts of the sheet elements.
fn sheet_texts(page: &RenderedPage) -> Vec<&str> {
    let items = page.sheet.iter();
    items
        .filter_map(|i| match i {
            SheetItem::Shape {
                shape: Shape::Text { text, .. },
                ..
            } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn numbered(report: &SheetReport) -> Vec<&str> {
    report.numbers.iter().map(|(c, _)| c.as_str()).collect()
}

#[test]
fn the_parts_take_the_place_of_their_course() {
    let p = printed(&fixture(), GABEL);
    assert_eq!(
        p.names(),
        [
            "Wechsel-1",
            "Wechsel-2",
            "Wende-1",
            "Wende-2",
            "Dreifach-1",
            "Dreifach-2",
            "Dreifach-3",
            "Doppelwende-1",
            "Doppelwende-2",
            "Doppelwende-3",
            "Gabel A-1",
            "Gabel A-2",
            "Gabel B-1",
            "Gabel B-2",
            "Wechsel-2",
        ]
    );
    assert_eq!(
        p.courses.split[5],
        SplitCourse {
            course: "Gabel B".into(),
            settings: "Gabel".into(),
            parts: vec!["Gabel B-1".into(), "Gabel B-2".into()],
        }
    );
    // The whole course of a name wins over the part.
    assert!(p.courses.course("Wechsel-2").unwrap().part.is_none());
    assert!(p.courses.course("Wechsel-1").unwrap().part.is_some());
    assert!(p.courses.course("Wechsel").is_none());
    // A part whose name a whole course has gets the number.
    let files = course_pdf_paths(&p.courses, &PathBuf::from("out"));
    let files: Vec<_> = files.iter().map(|f| f.file_name().unwrap()).collect();
    assert_eq!(files[1], "Wechsel-2 (2).pdf");
    assert_eq!(files[11], "Gabel A-2.pdf");
    assert_eq!(files[14], "Wechsel-2.pdf");
    // The name of a course that prints in parts selects them all.
    let select = |name: &str| -> Vec<(String, bool)> {
        let found = select_courses(&p.courses, &[name.to_string()]).unwrap();
        let sheets = found.iter();
        sheets.map(|c| (c.name.clone(), c.part.is_some())).collect()
    };
    let part = |name: &str| (name.to_string(), true);
    assert_eq!(select("Wechsel"), [part("Wechsel-1"), part("Wechsel-2")]);
    assert_eq!(select("Wechsel-2"), [("Wechsel-2".to_string(), false)]);
    assert_eq!(select("Wende-2"), [part("Wende-2")]);
    assert_eq!(
        select("Gabel"),
        ["Gabel A-1", "Gabel A-2", "Gabel B-1", "Gabel B-2"].map(part)
    );
    assert_eq!(select("Gabel B"), [part("Gabel B-1"), part("Gabel B-2")]);
}

/// The fixture with the course `from` renamed to `to`.
fn renamed(from: &str, to: &str) -> String {
    let name = |n: &str| format!("<name>{n}</name>");
    swap(&fixture(), &name(from), &name(to))
}

#[test]
fn a_real_course_wins_over_a_part_of_its_name_however_it_prints() {
    let select = |p: &Printed, name: &str| -> Result<Vec<String>, SelectError> {
        let found = select_courses(&p.courses, &[name.to_string()])?;
        let uncut = |c: &&Course<MapCoord>| c.part.as_ref().unwrap().course.clone();
        Ok(found
            .iter()
            .map(|c| format!("{} of {}", c.name, uncut(c)))
            .collect())
    };
    // The real Wechsel-1 has a fork, beside part 1 of Wechsel.
    let forked = renamed("Gabel", "Wechsel-1");
    let p = printed(&forked, "");
    assert!(p.names().contains(&"Wechsel-1"));
    assert!(p.courses.course("Wechsel-1").is_none());
    assert!(p.courses.sheets_of("Wechsel-1").is_empty());
    let err = select(&p, "Wechsel-1").unwrap_err();
    assert!(
        matches!(&err, SelectError::NothingChosen { course, .. } if course == "Wechsel-1"),
        "{err:?}"
    );
    let p = printed(&forked, &GABEL.replace("Gabel", "Wechsel-1"));
    let of = |code: &str, n: u32| format!("Wechsel-1 {code}-{n} of Wechsel-1 {code}");
    assert_eq!(
        select(&p, "Wechsel-1").unwrap(),
        [of("A", 1), of("A", 2), of("B", 1), of("B", 2)]
    );
    // The real Wende-2 is cut itself, beside part 2 of Wende.
    let p = printed(&renamed("Dreifach", "Wende-2"), "");
    assert_eq!(p.names().iter().filter(|n| **n == "Wende-2").count(), 1);
    assert!(p.courses.course("Wende-2").is_none());
    assert_eq!(
        select(&p, "Wende-2").unwrap(),
        [1, 2, 3].map(|n| format!("Wende-2-{n} of Wende-2"))
    );
    assert_eq!(select(&p, "Wende-1").unwrap(), ["Wende-1 of Wende"]);
}

#[test]
fn a_course_with_forks_wins_over_a_printed_variation_of_its_name() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/courses/luebeck-variations.ppen"
    );
    let body = std::fs::read_to_string(path).unwrap();
    let body = swap(&body, "<name>Schleife</name>", "<name>Gabel A</name>");
    let p = printed(&body, GABEL);
    assert!(p.names().contains(&"Gabel A"));
    let named = |name: &str| p.courses.named(name);
    assert!(matches!(named("Gabel A"), Some(Named::Variations(v)) if v.course == "Gabel A"));
    assert!(matches!(named("Gabel B"), Some(Named::Whole(c)) if c.name == "Gabel B"));
    assert!(matches!(named("Gabel"), Some(Named::Variations(_))));
    assert!(named("Gabel C").is_none());
}

#[test]
fn a_part_shows_only_its_own_stops() {
    let p = printed(&fixture(), "");
    let (one, one_report) = p.sheet(p.part("Wechsel", 1));
    let (two, two_report) = p.sheet(p.part("Wechsel", 2));
    assert_eq!(numbered(&one_report), ["31", "32"]);
    assert_eq!(numbered(&two_report), ["32", "33", "31"]);
    assert_eq!(overprint_texts(&one), ["1", "2"]);
    assert_eq!(overprint_texts(&two), ["2", "3", "4"]);
    // Control 33, the finish, and the middles of the legs 32 to 33, 33 to 31 and 31 to the finish.
    let later = [
        (-80.0, -90.0),
        (60.0, 20.0),
        (10.0, -105.0),
        (-30.0, -60.0),
        (40.0, -5.0),
    ];
    for at in later {
        assert!(!line_near(&one, at, 4.0), "{at:?} on sheet 1");
        assert!(line_near(&two, at, 4.0), "{at:?} on sheet 2");
    }
    // The start and the middle of its leg belong to part 1 only.
    for at in [(-50.0, 60.0), (-15.0, 15.0)] {
        assert!(line_near(&one, at, 4.0) && !line_near(&two, at, 4.0));
    }
}

#[test]
fn split_false_and_plain_courses_print_as_without_parts() {
    let rows = ["Wechsel", "Wende", "Dreifach", "Doppelwende"]
        .map(|c| format!("[[assignments]]\ncourse = \"{c}\"\nlayout = \"a4\"\nsplit = false\n"))
        .concat()
        + "[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\nvariations = [\"A\"]\nsplit = false\n";
    let whole = printed(&fixture(), &rows);
    assert_eq!(
        whole.names(),
        [
            "Wechsel",
            "Wende",
            "Dreifach",
            "Doppelwende",
            "Gabel A",
            "Wechsel-2"
        ]
    );
    assert!(whole.courses.split.is_empty() && whole.courses.part_notes.is_empty());
    // The event without its variation is the one the file gives when nothing cuts it.
    let options = FitOptions {
        y_axis: None,
        check_georef: true,
    };
    let uncut = fit(
        read_ppen(fixture().as_bytes()).unwrap(),
        &whole.map,
        &options,
    )
    .unwrap()
    .event;
    let plain = whole.courses.event.courses.iter();
    let plain: Vec<_> = plain.filter(|c| c.name != "Gabel A").cloned().collect();
    assert_eq!(plain, uncut.courses);
    let mut unsplit = whole.courses.clone();
    unsplit.event.courses = uncut.courses;
    for name in ["Wechsel", "Wechsel-2"] {
        let (pdf, ..) = course_sheet_pdf(
            &whole.project,
            &whole.map,
            &unsplit,
            unsplit.course(name).unwrap(),
            &LogoCache::new(),
        )
        .unwrap();
        assert!(pdf == whole.pdf(whole.whole(name)), "{name}");
    }
    // The plain course prints the same next to courses that are cut.
    let cut = printed(&fixture(), "");
    assert_eq!(cut.whole("Wechsel-2"), whole.whole("Wechsel-2"));
    assert!(cut.pdf(cut.whole("Wechsel-2")) == whole.pdf(whole.whole("Wechsel-2")));
}

#[test]
fn the_sheet_centres_on_the_part() {
    let p = printed(&fixture(), "");
    // Start, 31 and 32; then 32, 33, 31 and the finish (map mm, y down).
    assert_eq!(p.sheet(p.part("Wechsel", 1)).0.centre_mm, (25.0, 30.0));
    assert_eq!(p.sheet(p.part("Wechsel", 2)).0.centre_mm, (10.0, 50.0));
    // Start, 31 and 36; with the finish the box reaches 60 to the east.
    assert_eq!(p.sheet(p.part("Wende", 1)).0.centre_mm, (-20.0, -10.0));
    let shown = printed(&showing_finish("Wende", 0), "");
    let (page, report) = shown.sheet(shown.part("Wende", 1));
    assert_eq!(page.centre_mm, (0.0, -10.0));
    // The finish is drawn, without leg and number.
    assert!(line_near(&page, (60.0, 20.0), 4.0));
    assert!(!line_near(&page, (40.0, -5.0), 4.0));
    assert_eq!(numbered(&report), ["31", "36"]);
}

#[test]
fn the_description_of_a_part() {
    let rows = format!(
        "[[layouts.elements]]\nid = \"d\"\nkind = \"control_descriptions\"\n\
         anchor = {{ to = \"page\", corner = \"top_left\", offset_mm = [10.0, 10.0] }}\n{GABEL}"
    );
    let p = printed(&showing_finish("Wechsel", 0), &rows);
    let wechsel = p.rows(p.part("Wechsel", 1));
    assert_eq!(
        wechsel,
        ["start ", "First visit", "1 31", "2 32", "13.5control 0 m"]
    );
    let last = p.rows(p.part("Wechsel", 2));
    // The leg from 31 to the finish is 64.03 mm at 1:4000.
    assert_eq!(last, ["2 32", "3 33", "Second visit", "4 31", "14.3 260 m"]);
    assert_eq!(
        p.rows(p.part("Wende", 1)),
        ["start ", "1 31", "2 36", "15.6 "]
    );
    // The exchange point of its own: the row for the way to it stands on the part that ends there.
    let gabel = p.rows(p.part("Gabel A", 1));
    assert_eq!(gabel.last().unwrap(), "13.5 250 m");
    assert_eq!(gabel.len(), 5, "{gabel:?}");
    assert_eq!(p.rows(p.part("Gabel A", 2))[..2], ["start ", "4 36"]);

    // The header names the part and has the length and climb of the whole course.
    for number in [1, 2] {
        let (page, _) = p.sheet(p.part("Wechsel", number));
        let texts = sheet_texts(&page);
        for t in [&*format!("Wechsel-{number}"), "2.3 km", "55 m"] {
            assert!(texts.contains(&t), "{t} in {texts:?}");
        }
    }
    let lengths = [1, 2].map(|n| p.part("Wende", n).length_m);
    let whole = printed(
        &fixture(),
        "[[assignments]]\ncourse = \"Wende\"\nlayout = \"a4\"\nsplit = false\n",
    );
    let measured = freemapper_print::sheet::course_length_m(
        whole.whole("Wende"),
        &whole.courses.event,
        whole.map.georef.scale_denominator,
    );
    assert!(measured.is_some());
    assert_eq!(lengths, [measured, measured]);
}

#[test]
fn the_texts_of_a_visit_follow_the_part() {
    let p = printed(&fixture(), "");
    let before = |number: u32, stop: usize| {
        let visit = p
            .courses
            .descriptions
            .visit(p.part("Wechsel", number), stop)?;
        visit.text_before.clone()
    };
    assert_eq!(before(1, 1).as_deref(), Some("First visit"));
    assert_eq!(before(2, 2).as_deref(), Some("Second visit"));
    assert_eq!(before(2, 1), None);
    // The parts of a variation look the visit up under the variation.
    let line =
        "<description-text-line location=\"before\">After the exchange</description-text-line>";
    let from = "<next course-control=\"59\" />";
    let p = printed(
        &swap(&fixture(), from, &format!("{from}\n    {line}")),
        GABEL,
    );
    for name in ["Gabel A", "Gabel B"] {
        let visit = p.courses.descriptions.visit(p.part(name, 2), 1).unwrap();
        assert_eq!(visit.text_before.as_deref(), Some("After the exchange"));
    }
}

#[test]
fn placeholders_name_the_part() {
    let text = "[$(CourseName)/$(Variation)/$(CoursePart)/$(CourseLength)]";
    let body = fixture_with(&format!(
        "  <special-object id=\"9\" kind=\"text\">\n    <text>{text}</text>\n    \
         <location x=\"0\" y=\"-10\" />\n    <location x=\"60\" y=\"-20\" />\n    \
         <courses all=\"true\" />\n  </special-object>\n"
    ));
    let rows = format!(
        "[[layouts.elements]]\nid = \"t\"\nkind = \"text\"\nlines = [\"{{course}}: {{controls}}\"]\n\
         anchor = {{ to = \"page\", corner = \"top_left\", offset_mm = [10.0, 10.0] }}\n{GABEL}"
    );
    let p = printed(&body, &rows);
    let shown = |course: &Course<MapCoord>| {
        let (page, _) = p.sheet(course);
        let filled = overprint_texts(&page)
            .into_iter()
            .find(|t| t.starts_with('['))
            .unwrap()
            .to_string();
        let title = sheet_texts(&page)
            .into_iter()
            .find(|t| t.contains(": "))
            .unwrap()
            .to_string();
        (filled, title)
    };
    let (filled, title) = shown(p.part("Wechsel", 2));
    assert_eq!(filled, "[Wechsel//2/2.3]");
    // The controls of the whole course: 31, 32, 33 and 31 again.
    assert_eq!(title, "Wechsel-2: 4");
    let (filled, title) = shown(p.part("Gabel A", 2));
    assert!(filled.starts_with("[Gabel/A/2/"), "{filled}");
    assert_eq!(title, "Gabel A-2: 4");
    let (filled, title) = shown(p.whole("Wechsel-2"));
    assert!(filled.starts_with("[Wechsel-2///"), "{filled}");
    assert_eq!(title, "Wechsel-2: 1");
}

const WATER: (f64, f64) = (0.0, 0.0);
const FIRST_AID: (f64, f64) = (30.0, 30.0);

fn mask_ids(p: &Printed, course: &Course<MapCoord>) -> Vec<String> {
    let masks = mask_for(&p.project.project, &p.courses, course);
    masks.iter().map(|m| m.mask().id.clone()).collect()
}

#[test]
fn special_objects_and_white_outs_follow_the_part() {
    // A text in a font the program replaces, for part 2 of Wechsel; a water point that widens part 1 of Wende.
    let body = fixture_with(
        "  <special-object id=\"8\" kind=\"text\">\n    <text>Road</text>\n    \
         <font name=\"Comic Sans MS\" bold=\"false\" italic=\"false\" height=\"4\" />\n    \
         <location x=\"0\" y=\"-60\" />\n    <location x=\"20\" y=\"-66\" />\n    \
         <courses>\n      <course course=\"1\" part=\"1\" />\n    </courses>\n  </special-object>\n  \
         <special-object id=\"9\" kind=\"water\">\n    <location x=\"60\" y=\"0\" />\n    \
         <courses>\n      <course course=\"2\" part=\"0\" />\n    </courses>\n  </special-object>\n",
    );
    let p = printed(&body, "");
    let (one, one_report) = p.sheet(p.part("Wechsel", 1));
    let (two, two_report) = p.sheet(p.part("Wechsel", 2));
    assert!(symbol_at(&one, WATER) && !symbol_at(&two, WATER));
    assert!(mask_ids(&p, p.part("Wechsel", 1)).is_empty());
    assert_eq!(mask_ids(&p, p.part("Wechsel", 2)), ["whiteout-2"]);
    assert_eq!(two_report.mask_ids, ["whiteout-2"]);
    let replaced = |r: &SheetReport| {
        r.print
            .substituted_fonts
            .iter()
            .any(|f| f == "Comic Sans MS")
    };
    assert!(!replaced(&one_report) && replaced(&two_report));
    // -60 to 60 with the water point, and what part 2 of Wende has without it.
    assert_eq!(p.sheet(p.part("Wende", 1)).0.centre_mm.0, 0.0);
    let plain = printed(&fixture(), "");
    assert_eq!(
        p.sheet(p.part("Wende", 2)).0.centre_mm,
        plain.sheet(plain.part("Wende", 2)).0.centre_mm
    );
    // An uncut course shows every object of the course.
    let whole = printed(
        &fixture(),
        "[[assignments]]\ncourse = \"Wechsel\"\nlayout = \"a4\"\nsplit = false\n",
    );
    assert_eq!(mask_ids(&whole, whole.whole("Wechsel")), ["whiteout-2"]);
}

#[test]
fn a_real_course_named_like_a_part_keeps_its_own_objects() {
    let p = printed(&fixture(), "");
    let (real, _) = p.sheet(p.whole("Wechsel-2"));
    let (part, _) = p.sheet(p.part("Wechsel", 2));
    assert!(symbol_at(&real, FIRST_AID) && !symbol_at(&part, FIRST_AID));
    assert!(mask_ids(&p, p.whole("Wechsel-2")).is_empty());
    assert_eq!(mask_ids(&p, p.part("Wechsel", 2)), ["whiteout-2"]);
}

/// A mask of the whole map with one window.
fn mask(id: &str) -> String {
    format!(
        "[[masks]]\nid = \"{id}\"\npolygons = [[[[-2000, -2000], [2000, -2000], [2000, 2000], [-2000, 2000]], \
         [[500, 500], [510, 500], [510, 510], [500, 510]]]]\n"
    )
}

#[test]
fn the_mask_check_follows_the_part() {
    // A forbidden route for part 1 of Wechsel only, on masked ground.
    let body = fixture_with(
        "  <special-object id=\"9\" kind=\"forbidden-route\">\n    <location x=\"0\" y=\"-60\" />\n    \
         <location x=\"10\" y=\"-60\" />\n    <courses>\n      <course course=\"1\" part=\"0\" />\n    \
         </courses>\n  </special-object>\n",
    );
    let rows = format!(
        "{}[[assignments]]\ncourse = \"Wechsel\"\nlayout = \"a4\"\nmask = \"m\"\n",
        mask("m")
    );
    let p = printed(&body, &rows);
    let hidden = |number| {
        let (_, report) = p.sheet(p.part("Wechsel", number));
        let mut notes = report.notes.iter();
        notes.any(|n| matches!(n, SheetNote::OverprintInMaskedArea { .. }))
    };
    assert!(hidden(1) && !hidden(2));
}

#[test]
fn a_mask_that_stands_in_for_the_white_out_of_a_part_is_noted_once() {
    let p = printed(&fixture(), &mask("whiteout-2"));
    let named = p.courses.mask_notes.iter().filter_map(|n| match n {
        MaskNote::WhiteOutByNumber {
            course, stand_in, ..
        } => Some((course.as_str(), *stand_in)),
        _ => None,
    });
    assert_eq!(named.collect::<Vec<_>>(), [("Wechsel", true)]);
    // A white-out that the course's own row names applies to both parts and is noted once as well.
    let rows = "[[assignments]]\ncourse = \"Wechsel\"\nlayout = \"a4\"\nmask = \"whiteout-2\"\n";
    let p = printed(&fixture(), rows);
    assert_eq!(mask_ids(&p, p.part("Wechsel", 1)), ["whiteout-2"]);
    assert_eq!(p.courses.mask_notes.len(), 1, "{:?}", p.courses.mask_notes);
}

#[test]
fn rows_of_a_part() {
    let placed = "at = { to = \"page\", corner = \"top_left\", offset_mm = [10.0, 10.0] }\n";
    let rows = format!(
        "[[layouts]]\nid = \"a3\"\npaper = \"A3\"\n{}{}\
         [[assignments]]\ncourse = \"Wechsel\"\nlayout = \"a4\"\nmask = \"m\"\n\
         [[assignments]]\ncourse = \"Wechsel\"\npart = 2\nlayout = \"a3\"\nno_mask = true\n\
         [[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\nvariations = [\"A\", \"B\"]\n\
         [[assignments]]\ncourse = \"Gabel\"\npart = 2\nlayout = \"a3\"\nmask = \"n\"\n\
         [[description_placements]]\ncourse = \"Wechsel\"\npart = 2\n{placed}\
         [[numbers]]\ncontrol = \"32\"\ncourse = \"Wechsel\"\npart = 2\ndirection = 200.0\ngap_mm = 1.0\n",
        mask("m"),
        mask("n"),
    );
    let p = printed(&fixture(), &rows);
    let layout = |c: &Course<MapCoord>| {
        let (layout, note) = layout_for(&p.project.project, p.courses.row_key(c));
        assert!(note.is_none());
        layout.id.clone()
    };
    let (one, two) = (p.part("Wechsel", 1), p.part("Wechsel", 2));
    assert_eq!([layout(one), layout(two)], ["a4", "a3"]);
    assert_eq!(mask_ids(&p, one), ["m"]);
    // `no_mask` takes the mask of the course away; the white-out of part 2 is an object of the course file.
    assert_eq!(mask_ids(&p, two), ["whiteout-2"]);
    let (one_page, one_report) = p.sheet(one);
    let (two_page, two_report) = p.sheet(two);
    assert_eq!(one_report.mask_ids, ["m"]);
    let long_side = |p: &RenderedPage| p.page_mm.0.max(p.page_mm.1);
    assert_eq!([long_side(&one_page), long_side(&two_page)], [297.0, 420.0]);
    assert!(one_report.description.is_none());
    assert_eq!(two_report.description.unwrap().course, "Wechsel-2");
    let level = |c: &Course<MapCoord>| {
        let numbers = resolve(
            c,
            &p.courses.event,
            &p.project,
            "a4",
            p.courses.row_key(c),
            &p.courses.appearance,
        );
        numbers.iter().find(|n| n.control == "32").unwrap().level
    };
    assert_eq!([level(one), level(two)], [Level::Automatic, Level::Sheet]);
    // The row of part 2 counts for every variation.
    for name in ["Gabel A", "Gabel B"] {
        let (one, two) = (p.part(name, 1), p.part(name, 2));
        assert_eq!([layout(one), layout(two)], ["a4", "a3"]);
        assert!(mask_ids(&p, one).is_empty());
        assert_eq!(mask_ids(&p, two), ["n"]);
    }
}

/// The fixture with a course `Viele` of `parts` parts, which runs between two controls.
fn many_parts(parts: usize) -> String {
    let mut more = String::from(
        "  <course id=\"9\" kind=\"normal\" order=\"9\">\n    <name>Viele</name>\n    \
         <first course-control=\"1000\" />\n    <options print-scale=\"4000\" />\n  </course>\n  \
         <course-control id=\"1000\" control=\"1\"><next course-control=\"1001\" /></course-control>\n",
    );
    for i in 1..parts {
        more.push_str(&format!(
            "  <course-control id=\"{}\" control=\"{}\" map-exchange=\"true\"><next course-control=\"{}\" />\
             </course-control>\n",
            1000 + i,
            2 + i % 2,
            1001 + i
        ));
    }
    let last = 1000 + parts;
    more.push_str(&format!(
        "  <course-control id=\"{last}\" control=\"5\" />\n"
    ));
    fixture_with(&more)
}

#[test]
fn too_many_parts_print_whole_with_a_warning() {
    let p = printed(&many_parts(MAX_PARTS_PER_COURSE), "");
    let too_many = |n: &PartNote| matches!(n, PartNote::TooMany { .. });
    assert!(!p.courses.part_notes.iter().any(too_many));
    let last = p.part("Viele", 50);
    assert_eq!(last.stops.len(), 2);
    let p = printed(&many_parts(MAX_PARTS_PER_COURSE + 1), "");
    assert_eq!(p.whole("Viele").stops.len(), 52);
    let note = PartNote::TooMany {
        course: "Viele".into(),
        parts: 51,
    };
    assert_eq!(p.part_notes("Viele"), std::slice::from_ref(&note));
    let note = SheetNote::Part(note);
    assert!(!note.is_info() && !note.is_error());
    assert!(course_event_notes(&p.courses).contains(&note));
    // The other courses are cut all the same.
    assert_eq!(p.part("Wende", 2).name, "Wende-2");
}

#[test]
fn the_default_layout_is_noted_once_per_course() {
    // Part 1 of Wende has a row, so part 2 is the first that takes the default layout.
    let request = "[[layouts]]\nid = \"a3\"\n[[assignments]]\ncourse = \"Wende\"\npart = 1\nlayout = \"a3\"\n";
    let p = printed(&fixture(), request);
    let noted = |c: &Course<MapCoord>| {
        let (_, report) = p.sheet(c);
        let mut notes = report.notes.iter();
        notes.any(|n| matches!(n, SheetNote::DefaultLayout { .. }))
    };
    assert!(noted(p.part("Wechsel", 1)) && !noted(p.part("Wechsel", 2)));
    assert!(!noted(p.part("Wende", 1)) && noted(p.part("Wende", 2)));
    assert!(noted(p.whole("Wechsel-2")));
}

#[test]
fn the_shown_finish_is_an_obstacle_and_has_no_mask_note() {
    // The finish beside control 36, where the correction puts the number of 36.
    let near = |body: &str| {
        swap(
            body,
            "<location x=\"60\" y=\"20\" />",
            "<location x=\"-52\" y=\"-40\" />",
        )
    };
    let rows = format!(
        "[[layouts.elements]]\nid = \"t\"\nkind = \"text\"\nlines = [\"XXXXXXXX\"]\n\
         anchor = {{ to = \"map_frame\", corner = \"top_left\", offset_mm = [0.0, 0.0] }}\n\
         {}[[assignments]]\ncourse = \"Wende\"\nlayout = \"a4\"\nmask = \"m\"\n\
         [[numbers]]\ncontrol = \"36\"\ncourse = \"Wende\"\ndirection = 0.0\ngap_mm = 1.0\n",
        mask("m")
    );
    let finish_in = |body: &str| {
        let p = printed(&near(body), &rows);
        let (_, report) = p.sheet(p.part("Wende", 1));
        let conflicts: Vec<Conflict> = report
            .notes
            .iter()
            .filter_map(|n| match n {
                SheetNote::NumberConflict(c) if c.control == "36" => Some(c.conflicts.clone()),
                _ => None,
            })
            .flatten()
            .collect();
        let masked: Vec<String> = report
            .notes
            .iter()
            .filter_map(|n| match n {
                SheetNote::ControlInMaskedArea { controls, .. } => Some(controls),
                _ => None,
            })
            .flatten()
            .map(|c| c.code().to_string())
            .collect();
        assert_eq!(masked.len(), 3, "{masked:?}");
        assert!(!masked.contains(&"FIN1".to_string()));
        conflicts.contains(&Conflict::Symbol("FIN1".into()))
    };
    assert!(finish_in(&showing_finish("Wende", 0)));
    assert!(!finish_in(&fixture()));
}

#[test]
fn the_shown_finish_counts_for_the_frame_and_the_elements() {
    // The finish in the middle of an A4 page, under a text; then the whole course far outside the frame.
    let sheet = |centre: &str, body: &str| {
        let rows = format!(
            "orientation = \"portrait\"\nmap_frame = {{ centre_map_mm = {centre} }}\n\
             [[layouts.elements]]\nid = \"t\"\nkind = \"text\"\nlines = [\"XXXXXXXX\"]\n\
             anchor = {{ to = \"page\", corner = \"top_left\", offset_mm = [100.0, 146.0] }}\n"
        );
        let p = printed(body, &rows);
        p.sheet(p.part("Wende", 1)).1.notes
    };
    let covers = |notes: &[SheetNote]| {
        notes.iter().any(|n| {
            matches!(n, SheetNote::ElementCoversCourse { element, controls }
                if element == "t" && controls == &["FIN1"])
        })
    };
    let shown = showing_finish("Wende", 0);
    assert!(covers(&sheet("[60.0, 20.0]", &shown)));
    assert!(!covers(&sheet("[60.0, 20.0]", &fixture())));
    let outside = |notes: &[SheetNote]| {
        let mut found = notes.iter().filter_map(|n| match n {
            SheetNote::CourseOutsideFrame { controls, .. } => Some(controls.clone()),
            _ => None,
        });
        found.next().unwrap()
    };
    let all = outside(&sheet("[900.0, 900.0]", &shown));
    assert_eq!(all, ["STA1", "31", "36", "FIN1"]);
    let own = outside(&sheet("[900.0, 900.0]", &fixture()));
    assert_eq!(own, ["STA1", "31", "36"]);
}

#[test]
fn an_exchange_point_that_ends_a_part_has_no_symbol_to_note() {
    let rows = format!(
        "{}[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\nmask = \"m\"\nvariations = [\"A\"]\n",
        mask("m")
    );
    let p = printed(&fixture(), &rows);
    let masked = |number| -> Vec<String> {
        let (_, report) = p.sheet(p.part("Gabel A", number));
        let notes = report.notes.iter().filter_map(|n| match n {
            SheetNote::ControlInMaskedArea { controls, .. } => Some(controls),
            _ => None,
        });
        notes.flatten().map(|c| c.code().to_string()).collect()
    };
    let exchange = p.part("Gabel A", 2).stops[0].control.clone();
    assert!(!masked(1).contains(&exchange));
    assert!(masked(2).contains(&exchange));
}

#[test]
fn rows_of_a_missing_course_are_stale_once() {
    let rows = "[[assignments]]\ncourse = \"Alt\"\npart = 1\nlayout = \"a4\"\n\
                [[assignments]]\ncourse = \"Alt\"\nlayout = \"a4\"\n\
                [[assignments]]\ncourse = \"Alt\"\npart = 2\nlayout = \"a4\"\n\
                [[numbers]]\ncontrol = \"31\"\ncourse = \"Alt\"\npart = 1\ndirection = 1.0\n\
                [[numbers]]\ncontrol = \"31\"\ncourse = \"Alt\"\npart = 2\ndirection = 1.0\n\
                [[assignments]]\ncourse = \"Wechsel\"\npart = 2\nlayout = \"a4\"\n\
                [[numbers]]\ncontrol = \"33\"\ncourse = \"Wechsel\"\npart = 2\ndirection = 1.0\n";
    let p = printed(&fixture(), rows);
    assert_eq!(
        p.courses.stale,
        [
            Stale::Assignment {
                course: "Alt".into()
            },
            Stale::Correction {
                control: "31".into(),
                scope: CorrectionScope::Course("Alt".into())
            },
        ]
    );
}

// ---- files, front and back ----

#[test]
fn parts_pair_up_from_the_front() {
    let groups = |flips: &[bool]| part_groups(flips);
    let (f, t) = (false, true);
    assert_eq!(groups(&[]), [vec![1]]);
    assert_eq!(groups(&[f]), [vec![1], vec![2]]);
    assert_eq!(groups(&[t]), [vec![1, 2]]);
    assert_eq!(groups(&[f, t]), [vec![1], vec![2, 3]]);
    assert_eq!(groups(&[t, t]), [vec![1, 2], vec![3]]);
    assert_eq!(groups(&[t, t, t]), [vec![1, 2], vec![3, 4]]);
}

/// The widths and heights (mm, rounded) of the pages of a PDF.
fn page_sizes(pdf: &[u8]) -> Vec<(i64, i64)> {
    let text = String::from_utf8_lossy(pdf);
    let boxes = text.match_indices("/MediaBox [").map(|(i, m)| {
        let rest = &text[i + m.len()..];
        let numbers = rest[..rest.find(']').unwrap()].split(' ');
        let mm: Vec<i64> = numbers
            .map(|n| (n.parse::<f64>().unwrap() * 25.4 / 72.0).round() as i64)
            .collect();
        (mm[2], mm[3])
    });
    boxes.collect()
}

/// The callbacks of an export: course, file name and page.
type Written = Vec<(String, String, usize)>;

fn written(rows: &[(&str, &str, usize)]) -> Written {
    let owned =
        |(course, file, page): &(&str, &str, usize)| (course.to_string(), file.to_string(), *page);
    rows.iter().map(owned).collect()
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

impl Printed {
    /// Exports the courses `names` into `out`.
    fn export(&self, names: &[&str], out: &Path) -> Written {
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        let selected = select_courses(&self.courses, &names).unwrap();
        let mut done = Vec::new();
        export_courses(
            &self.project,
            &self.map,
            &self.courses,
            &selected,
            out,
            |c| {
                done.push((c.course.name.clone(), file_name(&c.path), c.page));
            },
        )
        .unwrap();
        done
    }

    fn part_notes(&self, course: &str) -> Vec<PartNote> {
        let notes = self.courses.part_notes.iter();
        notes.filter(|n| n.course() == course).cloned().collect()
    }

    /// The page size `check` gives for `course`.
    fn checked_page(&self, course: &Course<MapCoord>) -> (f64, f64) {
        let (_, report) = course_sheet_report(
            &self.project,
            &self.map,
            &self.courses,
            course,
            &LogoCache::new(),
        )
        .unwrap();
        report.print.page_mm
    }
}

fn files_in(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).unwrap();
    let mut names: Vec<_> = entries.map(|e| file_name(&e.unwrap().path())).collect();
    names.sort();
    names
}

fn pages_of(dir: &Path, file: &str) -> usize {
    page_sizes(&std::fs::read(dir.join(file)).unwrap()).len()
}

#[test]
fn files_follow_the_paper() {
    let p = printed(&fixture(), "");
    let out = tempfile::tempdir().unwrap();
    let parts = |course: &str, parts, files: &[&str]| PartNote::Parts {
        course: course.into(),
        settings: course.into(),
        parts,
        files: files.iter().map(|f| f.to_string()).collect(),
    };
    assert_eq!(
        p.export(&["Wechsel"], out.path()),
        written(&[
            ("Wechsel-1", "Wechsel-1.pdf", 1),
            ("Wechsel-2", "Wechsel-2 (2).pdf", 1)
        ])
    );
    assert_eq!(
        p.part_notes("Wechsel"),
        [parts("Wechsel", 2, &["Wechsel-1.pdf", "Wechsel-2 (2).pdf"])]
    );
    assert_eq!(
        p.export(&["Wende"], out.path()),
        written(&[("Wende-1", "Wende.pdf", 1), ("Wende-2", "Wende.pdf", 2)])
    );
    assert_eq!(p.part_notes("Wende"), [parts("Wende", 2, &["Wende.pdf"])]);
    assert!(p.part_notes("Wende")[0].is_info());
    assert_eq!(
        p.export(&["Dreifach"], out.path()),
        written(&[
            ("Dreifach-1", "Dreifach-1.pdf", 1),
            ("Dreifach-2", "Dreifach-2+3.pdf", 1),
            ("Dreifach-3", "Dreifach-2+3.pdf", 2)
        ])
    );
    assert_eq!(
        p.part_notes("Dreifach"),
        [parts(
            "Dreifach",
            3,
            &["Dreifach-1.pdf", "Dreifach-2+3.pdf"]
        )]
    );
    assert_eq!(
        p.export(&["Doppelwende"], out.path()),
        written(&[
            ("Doppelwende-1", "Doppelwende-1+2.pdf", 1),
            ("Doppelwende-2", "Doppelwende-1+2.pdf", 2),
            ("Doppelwende-3", "Doppelwende-3.pdf", 1)
        ])
    );
    let third = PartNote::FlipThirdSide {
        course: "Doppelwende".into(),
        part: 3,
    };
    assert_eq!(
        p.part_notes("Doppelwende"),
        [
            parts(
                "Doppelwende",
                3,
                &["Doppelwende-1+2.pdf", "Doppelwende-3.pdf"]
            ),
            third
        ]
    );
    let pages = [
        ("Doppelwende-1+2.pdf", 2),
        ("Doppelwende-3.pdf", 1),
        ("Dreifach-1.pdf", 1),
        ("Dreifach-2+3.pdf", 2),
        ("Wechsel-1.pdf", 1),
        ("Wechsel-2 (2).pdf", 1),
        ("Wende.pdf", 2),
    ];
    assert_eq!(files_in(out.path()), pages.map(|(f, _)| f));
    for (file, count) in pages {
        assert_eq!(pages_of(out.path(), file), count, "{file}");
    }
}

#[test]
fn the_parts_of_a_variation_get_files_like_a_course() {
    let gabel = |body: &str| -> Vec<String> {
        let p = printed(body, GABEL);
        let files = course_pdf_paths(&p.courses, Path::new("out"));
        files[10..14].iter().map(|f| file_name(f)).collect()
    };
    assert_eq!(
        gabel(&fixture()),
        ["A-1", "A-2", "B-1", "B-2"].map(|n| format!("Gabel {n}.pdf"))
    );
    // With a flip in the place of the exchange each variation is one sheet of paper.
    let flip = swap(
        &fixture(),
        "control=\"10\" map-exchange=\"true\"",
        "control=\"10\" map-exchange=\"true\" map-flip=\"true\"",
    );
    assert_eq!(
        gabel(&flip),
        ["A", "A", "B", "B"].map(|n| format!("Gabel {n}.pdf"))
    );
}

#[test]
fn a_long_course_name_keeps_the_parts_in_its_file_names() {
    let long = "W".repeat(200);
    let p = printed(&renamed("Dreifach", &long), "");
    let files = course_pdf_paths(&p.courses, Path::new("out"));
    let names: Vec<_> = files[4..7].iter().map(|f| file_name(f)).collect();
    assert!(names[0].ends_with("WW-1.pdf"), "{names:?}");
    assert!(names[1].ends_with("WW-2+3.pdf"), "{names:?}");
}

#[test]
fn one_side_alone_leaves_the_file_of_the_pair() {
    let p = printed(&fixture(), "");
    let out = tempfile::tempdir().unwrap();
    p.export(&["Wende"], out.path());
    let pair = std::fs::read(out.path().join("Wende.pdf")).unwrap();
    assert_eq!(
        p.export(&["Wende-2"], out.path()),
        written(&[("Wende-2", "Wende-2.pdf", 1)])
    );
    assert_eq!(pages_of(out.path(), "Wende-2.pdf"), 1);
    assert!(std::fs::read(out.path().join("Wende.pdf")).unwrap() == pair);
    // Both sides by name, in whatever order and with a course between them, are the pair again.
    assert_eq!(
        p.export(&["Wende-2", "Dreifach-1", "Wende-1"], out.path()),
        written(&[
            ("Wende-1", "Wende.pdf", 1),
            ("Wende-2", "Wende.pdf", 2),
            ("Dreifach-1", "Dreifach-1.pdf", 1)
        ])
    );
    assert!(std::fs::read(out.path().join("Wende.pdf")).unwrap() == pair);
}

#[test]
fn a_real_x_2_and_the_part_get_two_files() {
    // The real course Wende-2 stands before Wende and after it; the sides of Wende get the number either way.
    for from in ["Wechsel", "Wechsel-2"] {
        let rows = "[[assignments]]\ncourse = \"Wende-2\"\nlayout = \"a4\"\nsplit = false\n";
        let p = printed(&renamed(from, "Wende-2"), rows);
        let out = tempfile::tempdir().unwrap();
        assert_eq!(
            p.export(&["Wende-2"], out.path()),
            written(&[("Wende-2", "Wende-2.pdf", 1)])
        );
        let real = std::fs::read(out.path().join("Wende-2.pdf")).unwrap();
        let mut done = Vec::new();
        export_courses(
            &p.project,
            &p.map,
            &p.courses,
            &[p.part("Wende", 2)],
            out.path(),
            |c| done.push(file_name(&c.path)),
        )
        .unwrap();
        assert_eq!(done, ["Wende-2 (2).pdf"]);
        assert!(std::fs::read(out.path().join("Wende-2.pdf")).unwrap() == real);
    }
    // A real course named like the file of a pair keeps its file too.
    let p = printed(&renamed("Wechsel-2", "Dreifach-2+3"), "");
    let files = course_pdf_paths(&p.courses, Path::new("out"));
    assert_eq!(file_name(&files[5]), "Dreifach-2+3 (2).pdf");
    assert_eq!(file_name(files.last().unwrap()), "Dreifach-2+3.pdf");
}

#[test]
fn course_x_selects_all_parts_and_x_2_the_real_course() {
    let p = printed(&fixture(), "");
    let out = tempfile::tempdir().unwrap();
    assert_eq!(
        p.export(&["Wechsel", "Wechsel-2"], out.path()),
        written(&[
            ("Wechsel-1", "Wechsel-1.pdf", 1),
            ("Wechsel-2", "Wechsel-2 (2).pdf", 1),
            ("Wechsel-2", "Wechsel-2.pdf", 1)
        ])
    );
}

#[test]
fn a_course_file_hands_over_both_sides_of_a_flip() {
    let p = printed(&fixture(), "");
    let out = tempfile::tempdir().unwrap();
    let names = ["Wende", "Dreifach"].map(String::from);
    let selected = select_courses(&p.courses, &names).unwrap();
    let mut done = Vec::new();
    export_courses(&p.project, &p.map, &p.courses, &selected, out.path(), |c| {
        let sides = c.sides.map(|(f, b)| (f.name.clone(), b.name.clone()));
        done.push((c.course.name.clone(), sides));
    })
    .unwrap();
    let sides = |front: &str, back: &str| Some((front.to_string(), back.to_string()));
    assert_eq!(
        done,
        [
            ("Wende-1".to_string(), sides("Wende-1", "Wende-2")),
            ("Wende-2".to_string(), sides("Wende-1", "Wende-2")),
            ("Dreifach-1".to_string(), None),
            ("Dreifach-2".to_string(), sides("Dreifach-2", "Dreifach-3")),
            ("Dreifach-3".to_string(), sides("Dreifach-2", "Dreifach-3")),
        ]
    );
}

#[test]
fn only_a_row_with_split_false_takes_the_parts_from_a_variant() {
    let refusal = |row: &str| {
        let rows = format!("[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\n{row}");
        let p = printed(&fixture(), &rows);
        let file = read_course_file(&p.project).unwrap().unwrap();
        resolve_selection(&file, &["Gabel".into()], &["A-2".into()]).unwrap_err()
    };
    let cut = refusal("");
    assert!(
        matches!(&cut, SelectionError::PartAsVariant { name, .. } if name == "Gabel A-2"),
        "{cut:?}"
    );
    let whole = refusal("split = false\n");
    assert!(
        matches!(&whole, SelectionError::UnknownVariant { code, .. } if code == "A-2"),
        "{whole:?}"
    );
}

#[test]
fn a_variant_selects_the_sheets_of_its_variation() {
    let select = |body: &str, codes: &[&str]| -> Vec<String> {
        let p = printed(body, "");
        let file = read_course_file(&p.project).unwrap().unwrap();
        let codes: Vec<String> = codes.iter().map(|c| c.to_string()).collect();
        let selection = resolve_selection(&file, &["Gabel".into()], &codes).unwrap();
        let courses = fit_course_file(&p.project, &p.map, file, &selection.request).unwrap();
        let found = select_for_run(&courses, &selection).unwrap();
        found.iter().map(|c| c.name.clone()).collect()
    };
    assert_eq!(select(&fixture(), &["A"]), ["Gabel A-1", "Gabel A-2"]);
    assert_eq!(
        select(&fixture(), &["B", "A"]),
        ["Gabel B-1", "Gabel B-2", "Gabel A-1", "Gabel A-2"]
    );
    // A real course `Gabel A` takes the place of the variation, but it is none of the variants asked for.
    let real = renamed("Wende", "Gabel A");
    assert_eq!(select(&real, &["A", "B"]), ["Gabel B-1", "Gabel B-2"]);
}

#[test]
fn variants_are_refused_for_a_part_or_a_variation() {
    let ask = |body: &str, name: &str, code: &str| {
        let p = printed(body, "");
        let file = read_course_file(&p.project).unwrap().unwrap();
        resolve_selection(&file, &[name.to_string()], &[code.to_string()])
    };
    let sheet = |name: &str, course: Option<&str>| {
        Err(SelectionError::VariantOnSheet {
            name: name.to_string(),
            course: course.map(String::from),
        })
    };
    assert_eq!(ask(&fixture(), "Wende-1", "A"), sheet("Wende-1", None));
    for name in ["Gabel A", "Gabel A-2"] {
        assert_eq!(ask(&fixture(), name, "A"), sheet(name, Some("Gabel")));
    }
    // The course has no such part, though Dreifach has a third one: the selection reports the name as unknown.
    for name in ["Wende-3", "Wende-9", "Wende-x", "Gabel A-9", "Weg-1"] {
        let left = ask(&fixture(), name, "A").unwrap();
        assert_eq!(left.names, [name]);
        assert_eq!(left.request, VariantRequest::default(), "{name}");
    }
    // `A-2` is part 2 of variation A only while the name `Gabel A-2` selects that part.
    let part = ask(&fixture(), "Gabel", "A-2");
    assert!(
        matches!(&part, Err(SelectionError::PartAsVariant { name, .. }) if name == "Gabel A-2"),
        "{part:?}"
    );
    for real in ["Gabel A-2", "Gabel A"] {
        let err = ask(&renamed("Wende", real), "Gabel", "A-2");
        assert!(
            matches!(&err, Err(SelectionError::UnknownVariant { code, .. }) if code == "A-2"),
            "{err:?}"
        );
    }
}

#[test]
fn a_part_of_an_unchosen_variation_can_be_selected() {
    let select = |body: &str, rows: &str, name: &str| -> Result<Vec<String>, String> {
        let p = printed(body, rows);
        let file = read_course_file(&p.project).unwrap().unwrap();
        let selection =
            resolve_selection(&file, &[name.to_string()], &[]).map_err(|e| e.to_string())?;
        let courses = fit_course_file(&p.project, &p.map, file, &selection.request).unwrap();
        let found = select_for_run(&courses, &selection).map_err(|e| e.to_string())?;
        Ok(found
            .iter()
            .map(|c| {
                let uncut = c.part.as_ref().map_or("-", |p| p.course.as_str());
                format!("{} of {uncut}", c.name)
            })
            .collect())
    };
    let ok = |names: &[&str]| Ok(names.iter().map(|n| n.to_string()).collect());
    assert_eq!(
        select(&fixture(), "", "Gabel A-2"),
        ok(&["Gabel A-2 of Gabel A"])
    );
    // Chosen or not, a part the variation lacks and a code the course lacks are refused.
    for rows in ["", GABEL] {
        let err = select(&fixture(), rows, "Gabel A-9").unwrap_err();
        assert!(
            err.contains("Gabel A-9") && err.contains("Gabel A-2"),
            "{err}"
        );
        let err = select(&fixture(), rows, "Gabel Q-1").unwrap_err();
        assert!(err.contains('Q'), "{err}");
        // A part has a number, so the rest of these names is a code as it stands.
        for code in ["A-", "A-x"] {
            let err = select(&fixture(), rows, &format!("Gabel {code}")).unwrap_err();
            assert!(err.contains(&format!("no variant {code}")), "{err}");
        }
    }
    // A real course of that name wins, and so does one that prints whole under the name of the variation.
    let real = renamed("Wechsel-2", "Gabel A-2");
    assert_eq!(select(&real, "", "Gabel A-2"), ok(&["Gabel A-2 of -"]));
    let real = renamed("Wende", "Gabel A");
    assert_eq!(
        select(&real, "", "Gabel A-2"),
        ok(&["Gabel A-2 of Gabel A"])
    );
    let p = printed(&real, "");
    let file = read_course_file(&p.project).unwrap().unwrap();
    let selection = resolve_selection(&file, &["Gabel A-2".into()], &[]).unwrap();
    assert!(selection.request.add.is_empty(), "{selection:?}");
    // A course whose name begins like one with forks has parts of its own, and the message about one it lacks names
    // them.
    let real = renamed("Wechsel", "Gabel lang");
    for rows in ["", GABEL] {
        for n in [1, 2] {
            let name = format!("Gabel lang-{n}");
            let part = format!("{name} of Gabel lang");
            assert_eq!(select(&real, rows, &name), ok(&[&part]));
        }
        let err = select(&real, rows, "Gabel lang-9").unwrap_err();
        assert!(
            err.contains("Gabel lang-9") && err.contains("Gabel lang-2"),
            "{err}"
        );
        assert_eq!(
            select(&real, rows, "Gabel A-2"),
            ok(&["Gabel A-2 of Gabel A"])
        );
        let err = select(&real, rows, "Gabel X-2").unwrap_err();
        assert!(err.contains("no variant X-2"), "{err}");
    }
    // A course with forks has no parts itself: the name is one of the variation, also beside a course `Gabel A`.
    let forks = swap(
        &fixture_with(
            "<course id=\"99\" kind=\"normal\" order=\"99\"><name>Gabel lang</name>FORK</course>",
        ),
        "FORK",
        &fork_of_gabel(),
    );
    let err = select(&forks, "", "Gabel lang-2").unwrap_err();
    assert!(
        err.contains("Gabel lang-2") && !err.contains("no variant"),
        "{err}"
    );
    let forks = forks.replace("<name>Gabel lang<", "<name>Gabel A<");
    assert_eq!(
        select(&forks, "", "Gabel A-2"),
        ok(&["Gabel A-2 of Gabel A"])
    );
}

/// What the course `Gabel` holds after its name, so that another course runs the same forks.
fn fork_of_gabel() -> String {
    let all = fixture();
    let from = all.find("<name>Gabel</name>").unwrap() + "<name>Gabel</name>".len();
    let len = all[from..].find("</course>").unwrap();
    all[from..from + len].to_string()
}

#[test]
fn each_of_two_courses_of_one_name_names_its_own_files() {
    let p = printed(&renamed("Dreifach", "Wende"), "");
    let named = |selected: &[&Course<MapCoord>], single: Option<&Path>| -> Vec<Vec<String>> {
        let mut notes = course_event_notes(&p.courses);
        name_written_files(&mut notes, &p.courses, selected, single);
        let files = notes.into_iter().filter_map(|n| match n {
            SheetNote::Part(PartNote::Parts { course, files, .. }) if course == "Wende" => {
                Some(files)
            }
            _ => None,
        });
        files.collect()
    };
    let both = select_courses(&p.courses, &["Wende".into()]).unwrap();
    assert_eq!(both.len(), 5);
    // Which files a course in parts gets only informs.
    let notes = course_event_notes(&p.courses);
    let mut parts = notes
        .iter()
        .filter(|n| matches!(n, SheetNote::Part(PartNote::Parts { .. })));
    assert!(parts.next().is_some_and(SheetNote::is_info));
    let whole = [vec!["Wende.pdf"], vec!["Wende-1.pdf", "Wende-2+3.pdf"]];
    let single = Path::new("out/all.pdf");
    // `Wende` has two parts, the course renamed three.
    let count = |c: &&&Course<MapCoord>| c.part.as_ref().unwrap().count;
    let two: Vec<_> = both.iter().filter(|c| count(c) == 2).copied().collect();
    let three: Vec<_> = both.iter().filter(|c| count(c) == 3).copied().collect();
    assert_eq!(named(&both, None), whole);
    assert_eq!(named(&both, Some(single)), [["all.pdf"], ["all.pdf"]]);
    // The one the export leaves out has no note.
    assert_eq!(named(&three, None), whole[1..]);
    let last = named(&three[2..], None);
    assert_eq!((last.len(), last[0].len()), (1, 1));
    assert_ne!(last[0], ["Wende-2+3.pdf"]);
    let first = named(&two[..1], None);
    assert_eq!((first.len(), first[0].len()), (1, 1));
    assert_ne!(first[0], whole[0]);
}

#[test]
fn a_pair_on_auto_shares_one_orientation() {
    // West of the map a landscape page shows more, north of it a portrait page. The side that loses more decides.
    let (west, north, far_north) = ([-200.0, 0.0], [0.0, 100.0], [0.0, 200.0]);
    for (one, two, together) in [
        (west, north, Orientation::Landscape),
        (north, west, Orientation::Landscape),
        (west, far_north, Orientation::Portrait),
        (far_north, west, Orientation::Portrait),
    ] {
        pair_turns(&printed(&fixture(), &centred(one, two)), together);
    }
}

#[test]
fn a_pair_wholly_beside_the_map_turns_towards_it() {
    // Both orientations lose the whole map, so the area ties and the lengths over the edges decide.
    let p = printed(&fixture(), &centred([-3000.0, 0.0], [-2500.0, 0.0]));
    for number in [1, 2] {
        let side = p.part("Wende", number);
        let layout = sheet_layout(&p.project, &p.map, &p.courses, side).unwrap();
        assert_eq!(layout.orientation, Orientation::Landscape);
    }
}

#[test]
fn each_pair_of_a_run_has_its_own_orientation() {
    // Water west of the map for Wende and north of it for Dreifach moves the centre of their sheets.
    let water = |id: u32, course: u32, (x, y): (i32, i32)| {
        format!(
            "  <special-object id=\"{id}\" kind=\"water\">\n    <location x=\"{x}\" y=\"{y}\" />\n    \
             <courses>\n      <course course=\"{course}\" />\n    </courses>\n  </special-object>\n"
        )
    };
    let body = fixture_with(&(water(8, 2, (-450, 0)) + &water(9, 3, (0, 500))));
    let p = printed(&body, "");
    let out = tempfile::tempdir().unwrap();
    let sizes = |names: &[&str], file: &str| {
        p.export(names, out.path());
        page_sizes(&std::fs::read(out.path().join(file)).unwrap())
    };
    let (portrait, landscape) = ((210, 297), (297, 210));
    let both = ["Wende", "Dreifach"];
    assert_eq!(sizes(&both, "Wende.pdf"), [landscape; 2]);
    assert_eq!(sizes(&both, "Dreifach-2+3.pdf"), [portrait; 2]);
}

/// The sides of `Wende` turn different ways on their own, and `together` wherever they are drawn as a pair.
fn pair_turns(p: &Printed, together: Orientation) {
    let (one, two) = (p.part("Wende", 1), p.part("Wende", 2));
    let landscape = |(w, h): (f64, f64)| w > h;
    // Drawn on the layouts of their rows as they stand.
    let alone = [one, two].map(|c| landscape(p.sheet(c).0.page_mm));
    assert_ne!(alone[0], alone[1]);
    for side in [one, two] {
        let layout = sheet_layout(&p.project, &p.map, &p.courses, side).unwrap();
        assert_eq!(layout.orientation, together);
    }
    let pages = [one, two].map(|c| p.checked_page(c));
    assert_eq!(pages[0], pages[1]);
    assert_eq!(landscape(pages[0]), together == Orientation::Landscape);
    // The pair, each side alone and the single file have the pages of `check`.
    let size = (pages[0].0 as i64, pages[0].1 as i64);
    let out = tempfile::tempdir().unwrap();
    for (names, file, count) in [
        (["Wende"], "Wende.pdf", 2),
        (["Wende-1"], "Wende-1.pdf", 1),
        (["Wende-2"], "Wende-2.pdf", 1),
    ] {
        p.export(&names, out.path());
        let pdf = std::fs::read(out.path().join(file)).unwrap();
        assert_eq!(page_sizes(&pdf), vec![size; count], "{file}");
    }
    let path = export_courses_single_file(
        &p.project,
        &p.map,
        &p.courses,
        &[one, two],
        out.path(),
        |_| {},
    )
    .unwrap()
    .unwrap();
    assert_eq!(page_sizes(&std::fs::read(path).unwrap()), [size, size]);
    assert_eq!(p.part_notes("Wende").len(), 1);
}

#[test]
fn a_fixed_side_turns_the_other() {
    let row = |part: u32, layout: &str| {
        format!("[[assignments]]\ncourse = \"Wende\"\npart = {part}\nlayout = \"{layout}\"\n")
    };
    let layouts = "[[layouts]]\nid = \"p\"\norientation = \"portrait\"\n\
                   [[layouts]]\nid = \"l\"\norientation = \"landscape\"\n\
                   [[layouts]]\nid = \"a3\"\npaper = \"A3\"\n";
    let pages = |one: &str, two: &str| {
        let p = printed(
            &fixture(),
            &format!("{layouts}{}{}", row(1, one), row(2, two)),
        );
        let pages = [1, 2].map(|n| p.checked_page(p.part("Wende", n)));
        let differ = PartNote::FlipPageDiffers {
            course: "Wende".into(),
            front: 1,
            back: 2,
        };
        // Different pages still share the file.
        let files = course_pdf_paths(&p.courses, Path::new("out"));
        assert_eq!(files[2], files[3]);
        (pages, p.part_notes("Wende").contains(&differ))
    };
    let (portrait, landscape) = ((210.0, 297.0), (297.0, 210.0));
    assert_eq!(pages("p", "a4"), ([portrait; 2], false));
    assert_eq!(pages("a4", "p"), ([portrait; 2], false));
    assert_eq!(pages("l", "a4"), ([landscape; 2], false));
    assert_eq!(pages("a4", "l"), ([landscape; 2], false));
    assert_eq!(pages("p", "l"), ([portrait, landscape], true));
    assert_eq!(pages("p", "a3"), ([portrait, (297.0, 420.0)], true));
    let ([a4, a3], differ) = pages("a4", "a3");
    assert!(differ);
    assert_eq!(a4.0 > a4.1, a3.0 > a3.1);
}

/// Rows for `Wende` with the map around `one` and `two` (map mm, y up) in the middle of its sides, on `auto`.
fn centred(one: [f64; 2], two: [f64; 2]) -> String {
    let side = |part: u32, id: &str, centre: [f64; 2]| {
        format!(
            "[[layouts]]\nid = \"{id}\"\nmap_frame = {{ centre_map_mm = {centre:?} }}\n\
             [[assignments]]\ncourse = \"Wende\"\npart = {part}\nlayout = \"{id}\"\n"
        )
    };
    side(1, "one", one) + &side(2, "two", two)
}

/// A tiny page where the description box finds no spot, and a row for `course` that sends it to the back.
fn crowded(course: &str) -> String {
    format!(
        "page_mm = [60.0, 70.0]\norientation = \"landscape\"\nmap_frame = {{ margin_mm = 8.0 }}\n\
         [[description_placements]]\ncourse = \"{course}\"\nat = \"auto\"\nfallback = \"back\"\n"
    )
}

#[test]
fn the_back_of_a_pair_is_taken() {
    let p = printed(&fixture(), &crowded("Wende"));
    for number in [1, 2] {
        let (page, report) = p.sheet(p.part("Wende", number));
        let name = format!("Wende-{number}");
        let taken = SheetNote::PartBackTaken { course: name };
        assert!(!taken.is_info());
        assert!(report.notes.contains(&taken), "{:?}", report.notes);
        assert!(!report.back_page);
        // The box prints as with `warn`.
        assert!(report.description.unwrap().fallback);
        assert!(!sheet_texts(&page).is_empty());
    }
    let out = tempfile::tempdir().unwrap();
    p.export(&["Wende", "Wende-1"], out.path());
    p.export(&["Wende-1"], out.path());
    assert_eq!(pages_of(out.path(), "Wende.pdf"), 2);
    assert_eq!(pages_of(out.path(), "Wende-1.pdf"), 1);
    // With room for the box nothing is said.
    let rows =
        "[[description_placements]]\ncourse = \"Wende\"\nat = \"auto\"\nfallback = \"back\"\n";
    let p = printed(&fixture(), rows);
    let (_, report) = p.sheet(p.part("Wende", 1));
    let taken = |n: &SheetNote| matches!(n, SheetNote::PartBackTaken { .. });
    assert!(!report.notes.iter().any(taken), "{:?}", report.notes);
}

#[test]
fn a_part_with_a_file_of_its_own_keeps_its_back_page() {
    let p = printed(&fixture(), &crowded("Dreifach"));
    let (_, report) = p.sheet(p.part("Dreifach", 1));
    assert!(report.back_page);
    let out = tempfile::tempdir().unwrap();
    p.export(&["Dreifach"], out.path());
    assert_eq!(pages_of(out.path(), "Dreifach-1.pdf"), 2);
    assert_eq!(pages_of(out.path(), "Dreifach-2+3.pdf"), 2);
}

#[test]
fn the_single_file_has_the_parts_on_consecutive_pages() {
    let p = printed(&fixture(), "");
    let out = tempfile::tempdir().unwrap();
    let names = ["Wende-2", "Wechsel", "Wende-1"].map(String::from);
    let selected = select_courses(&p.courses, &names).unwrap();
    let mut pages = Vec::new();
    let path =
        export_courses_single_file(&p.project, &p.map, &p.courses, &selected, out.path(), |c| {
            pages.push((c.course.name.clone(), c.page))
        })
        .unwrap()
        .unwrap();
    let page = |name: &str, page: usize| (name.to_string(), page);
    assert_eq!(
        pages,
        [
            page("Wende-1", 1),
            page("Wende-2", 2),
            page("Wechsel-1", 3),
            page("Wechsel-2", 4)
        ]
    );
    assert_eq!(page_sizes(&std::fs::read(&path).unwrap()).len(), 4);
    assert_eq!(files_in(out.path()), [file_name(&path)]);
}

#[test]
fn stopping_after_a_side_leaves_the_whole_file() {
    let p = printed(&fixture(), "");
    let out = tempfile::tempdir().unwrap();
    let names = ["Wende", "Wechsel"].map(String::from);
    let selected = select_courses(&p.courses, &names).unwrap();
    let mut seen = 0;
    export_courses(
        &p.project,
        &p.map,
        &p.courses,
        &selected,
        out.path(),
        |_| {
            seen += 1;
            std::ops::ControlFlow::Break(())
        },
    )
    .unwrap();
    assert_eq!(seen, 1);
    assert_eq!(files_in(out.path()), ["Wende.pdf"]);
    assert_eq!(pages_of(out.path(), "Wende.pdf"), 2);
}

#[test]
fn a_side_that_fails_writes_no_file() {
    let mut p = printed(&fixture(), "");
    // The second side has a layout whose page cannot be built.
    let mut broken = p.project.project.layouts[0].clone();
    broken.id = "broken".into();
    broken.page_mm = Some([-1.0, -1.0]);
    p.project.project.layouts.push(broken);
    let mut row = printed(
        &fixture(),
        "[[assignments]]\ncourse = \"Wende\"\npart = 2\nlayout = \"a4\"\n",
    )
    .project
    .project
    .assignments
    .remove(0);
    row.layout = "broken".into();
    p.project.project.assignments.push(row);
    p.project.project.layouts[0].orientation = Orientation::Portrait;
    let out = tempfile::tempdir().unwrap();
    let selected = select_courses(&p.courses, &["Wende".to_string()]).unwrap();
    let mut seen = 0;
    let run = export_courses(
        &p.project,
        &p.map,
        &p.courses,
        &selected,
        out.path(),
        |_| seen += 1,
    );
    assert!(run.unwrap_err().to_string().contains("Wende-2"));
    assert_eq!(seen, 0);
    assert!(files_in(out.path()).is_empty());
}

#[test]
fn the_description_box_avoids_a_shown_finish() {
    // A small page, so that every place on it lies on the map.
    let rows = "page_mm = [150.0, 150.0]\nmap_frame = { centre_map_mm = [0.0, 10.0] }\norientation = \"portrait\"\n\
                [[description_placements]]\ncourse = \"Wende\"\nat = \"auto\"\n";
    let placed = |body: &str| {
        let p = printed(body, rows);
        let (page, report) = p.sheet(p.part("Wende", 1));
        let d = report.description.unwrap();
        assert!(!d.fallback, "{d:?}");
        (page, d.rect)
    };
    let (page, free) = placed(&fixture());
    // The finish goes where the box is: page mm to the course file's mm with y up.
    let middle = |a: f64, b: f64| (a + b) / 2.0;
    let (x, y) = (
        middle(free.min.0, free.max.0),
        middle(free.min.1, free.max.1),
    );
    let at = (
        x - page.page_mm.0 / 2.0 + page.centre_mm.0,
        page.page_mm.1 / 2.0 - y - page.centre_mm.1,
    );
    assert!((on_page(&page, at).0 - x).hypot(on_page(&page, at).1 - y) < 1e-9);
    let moved = |body: &str| {
        let to = format!("<location x=\"{}\" y=\"{}\" />", at.0, at.1);
        swap(body, "<location x=\"60\" y=\"20\" />", &to)
    };
    // Part 1 does not show it, so the box stays; with `show-finish` it keeps clear of the outer circle.
    assert_eq!(placed(&moved(&fixture())).1, free);
    let (_, clear) = placed(&moved(&showing_finish("Wende", 0)));
    let beside = |v: f64, a: f64, b: f64| (a - v).max(v - b).max(0.0);
    let gap = beside(x, clear.min.0, clear.max.0).hypot(beside(y, clear.min.1, clear.max.1));
    assert!(gap > 3.0, "{clear:?} is {gap} mm from the finish");
}

// ---- notes ----

/// A mask that hides a corner of the map where no control is.
fn corner(id: &str) -> String {
    format!(
        "[[masks]]\nid = \"{id}\"\npolygons = [[[[90, 80], [110, 80], [110, 100], [90, 100]]]]\n"
    )
}

/// A mask of the whole map with a window around each of `points` (map mm, y up).
fn windows(id: &str, points: &[(i32, i32)]) -> String {
    let holes: String = points
        .iter()
        .map(|(x, y)| {
            let (x0, y0, x1, y1) = (x - 4, y - 4, x + 4, y + 4);
            format!(", [[{x0}, {y0}], [{x1}, {y0}], [{x1}, {y1}], [{x0}, {y1}]]")
        })
        .collect();
    format!(
        "[[masks]]\nid = \"{id}\"\npolygons = [[[[-2000, -2000], [2000, -2000], [2000, 2000], [-2000, 2000]]{holes}]]\n"
    )
}

/// The row that gives `course`, or its part, the mask `mask`.
fn masked(course: &str, part: Option<u32>, mask: &str) -> String {
    let part = part.map_or_else(String::new, |n| format!("part = {n}\n"));
    format!("[[assignments]]\ncourse = \"{course}\"\n{part}layout = \"a4\"\nmask = \"{mask}\"\n")
}

impl Printed {
    /// The controls the note about the mask of a part names, `None` without the note.
    fn uncovered(&self, course: &str, number: u32) -> Option<Vec<String>> {
        let part = self.part(course, number);
        let (_, report) = self.sheet(part);
        let mut named = report.notes.iter().filter_map(|n| match n {
            SheetNote::PartMaskUncovers {
                course, controls, ..
            } => {
                assert_eq!(course, &part.name);
                Some(controls.iter().map(|c| c.code().to_string()).collect())
            }
            _ => None,
        });
        let first = named.next();
        assert!(named.next().is_none());
        first
    }

    /// The start, the controls and the finish that the note names, and its advice.
    fn uncovered_note(&self, course: &str, number: u32) -> (Vec<StopName>, PartMaskRemedy) {
        let (_, report) = self.sheet(self.part(course, number));
        let mut notes = report.notes.into_iter().filter_map(|n| match n {
            SheetNote::PartMaskUncovers {
                controls, remedy, ..
            } => Some((controls, remedy)),
            _ => None,
        });
        notes.next().unwrap()
    }

    fn stale_rows(&self) -> Vec<PartNote> {
        let notes = self.courses.part_notes.iter();
        let stale = notes.filter(|n| matches!(n, PartNote::StaleRow { .. }));
        stale.cloned().collect()
    }
}

/// All stops of `Wende` in a frame that shows the whole course.
const WENDE: [(i32, i32); 5] = [(-50, 60), (20, -30), (-60, -40), (-80, -90), (60, 20)];
const BIG: &str = "paper = \"A3\"\n";

fn some(codes: &[&str]) -> Option<Vec<String>> {
    Some(codes.iter().map(|c| c.to_string()).collect())
}

#[test]
fn a_mask_for_the_whole_course_uncovers_the_other_parts() {
    let whole = format!(
        "{BIG}{}{}",
        windows("m", &WENDE),
        masked("Wende", None, "m")
    );
    let p = printed(&fixture(), &whole);
    assert_eq!(p.uncovered("Wende", 1), some(&["33", "FIN1"]));
    assert_eq!(p.uncovered("Wende", 2), some(&["STA1", "31"]));
    // A mask made for part 1 ends the note there and leaves the one of part 2.
    let own = format!(
        "{whole}{}{}",
        windows("one", &WENDE[..3]),
        masked("Wende", Some(1), "one")
    );
    let p = printed(&fixture(), &own);
    assert_eq!(p.uncovered("Wende", 1), None);
    assert_eq!(p.uncovered("Wende", 2), some(&["STA1", "31"]));
}

#[test]
fn a_part_without_a_mask_that_hides_something_uncovers_nothing() {
    let far =
        "[[masks]]\nid = \"far\"\npolygons = [[[[1500, 1500], [1510, 1500], [1510, 1510]]]]\n";
    for rows in [
        BIG.to_string(),
        format!("{BIG}{far}{}", masked("Wende", None, "far")),
        format!(
            "{BIG}{}{}[[assignments]]\ncourse = \"Wende\"\npart = 1\nlayout = \"a4\"\nno_mask = true\n",
            corner("m"),
            masked("Wende", None, "m")
        ),
    ] {
        assert_eq!(
            printed(&fixture(), &rows).uncovered("Wende", 1),
            None,
            "{rows}"
        );
    }
    // Everything hidden: nothing is uncovered.
    let rows = format!("{BIG}{}{}", mask("m"), masked("Wende", None, "m"));
    assert_eq!(printed(&fixture(), &rows).uncovered("Wende", 1), None);
}

#[test]
fn an_uncovered_control_counts_by_its_place_and_once() {
    let rows = |course: &str, layout: &str| {
        format!("{layout}{}{}", corner("m"), masked(course, None, "m"))
    };
    // The frame ends above control 33.
    let small = "page_mm = [200.0, 200.0]\nmap_frame = { centre_map_mm = [0.0, 30.0] }\n";
    let p = printed(&fixture(), &rows("Wende", small));
    assert_eq!(p.uncovered("Wende", 1), some(&["FIN1"]));
    // The finish that part 1 shows is no control of another part.
    let p = printed(&showing_finish("Wende", 0), &rows("Wende", BIG));
    assert_eq!(p.uncovered("Wende", 1), some(&["33"]));
    // 33 at the place of 36, where part 1 ends.
    let body = swap(
        &fixture(),
        "<location x=\"-80\" y=\"-90\" />",
        "<location x=\"-60\" y=\"-40\" />",
    );
    let p = printed(&body, &rows("Wende", BIG));
    assert_eq!(p.uncovered("Wende", 1), some(&["FIN1"]));
    // 35 ends part 2 and begins part 3.
    let p = printed(&fixture(), &rows("Doppelwende", BIG));
    assert_eq!(
        p.uncovered("Doppelwende", 1),
        some(&["34", "35", "37", "FIN1"])
    );
    // Part 2 of Wechsel visits 31 again, so of part 1 only the start is left.
    let p = printed(&fixture(), &rows("Wechsel", BIG));
    assert_eq!(p.uncovered("Wechsel", 2), some(&["STA1"]));
    let rows = format!(
        "{BIG}{}[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\nmask = \"m\"\nvariations = [\"A\"]\n",
        corner("m")
    );
    let p = printed(&fixture(), &rows);
    assert_eq!(p.uncovered("Gabel A", 1), some(&["36", "FIN1"]));
}

#[test]
fn a_mask_note_of_a_part_leaves_other_courses_of_its_name_out() {
    let rows = format!("{BIG}{}{}", corner("m"), masked("Wende", None, "m"));
    let p = printed(&renamed("Dreifach", "Wende"), &rows);
    assert_eq!(p.uncovered("Wende", 1), some(&["33", "FIN1"]));
}

#[test]
fn white_outs_of_the_course_file_cover_but_do_not_warn() {
    let white_out = |id: u32, x: i32, y: i32| {
        format!(
            "  <special-object id=\"{id}\" kind=\"white-out\">\n    <location x=\"{}\" y=\"{}\" />\n    \
             <location x=\"{}\" y=\"{}\" />\n    <location x=\"{}\" y=\"{}\" />\n    \
             <location x=\"{}\" y=\"{}\" />\n    <courses>\n      <course course=\"2\" />\n    </courses>\n  \
             </special-object>\n",
            x - 5,
            y - 5,
            x + 5,
            y - 5,
            x + 5,
            y + 5,
            x - 5,
            y + 5
        )
    };
    // One white-out over control 33, one elsewhere.
    let body = fixture_with(&(white_out(8, -80, -90) + &white_out(9, 100, 90)));
    assert_eq!(printed(&body, BIG).uncovered("Wende", 1), None);
    // A `[[masks]]` entry stands in for the second; the first still hides 33.
    let p = printed(&body, &format!("{BIG}{}", corner("whiteout-9")));
    assert_eq!(
        mask_ids(&p, p.part("Wende", 1)),
        ["whiteout-8", "whiteout-9"]
    );
    assert_eq!(p.uncovered("Wende", 1), some(&["FIN1"]));
}

/// The row of each table for `part` of `course`, with a number correction of `control`.
fn rows_for(course: &str, part: u32, control: &str) -> String {
    format!(
        "[[assignments]]\ncourse = \"{course}\"\npart = {part}\nlayout = \"a4\"\n\
         [[numbers]]\ncontrol = \"{control}\"\ncourse = \"{course}\"\npart = {part}\ndirection = 1.0\n\
         [[description_placements]]\ncourse = \"{course}\"\npart = {part}\nat = \"auto\"\n"
    )
}

/// The notes about the rows of [`rows_for`] when the last part of `course` that prints is `last`.
fn stale(course: &str, part: u32, control: &str, last: Option<u32>) -> Vec<PartNote> {
    let row = |table, control: Option<&str>| PartNote::StaleRow {
        table,
        course: course.into(),
        part,
        last,
        control: control.map(Into::into),
    };
    vec![
        row(RowTable::Assignment, None),
        row(RowTable::Correction, Some(control)),
        row(RowTable::DescriptionPlacement, None),
    ]
}

#[test]
fn a_row_of_a_part_that_does_not_print_is_stale() {
    let rows = rows_for("Wende", 3, "31");
    let p = printed(&fixture(), &rows);
    assert_eq!(p.stale_rows(), stale("Wende", 3, "31", Some(2)));
    assert!(p.courses.stale.is_empty(), "{:?}", p.courses.stale);
    let notes = course_event_notes(&p.courses);
    let note = SheetNote::Part(stale("Wende", 3, "31", Some(2)).remove(0));
    assert!(notes.contains(&note) && !note.is_info() && !note.is_error());
    // The row of a part that prints.
    let p = printed(&fixture(), &rows_for("Wende", 2, "33"));
    assert!(p.stale_rows().is_empty() && p.courses.stale.is_empty());

    // The course prints whole: no exchange any more, `split = false`, too many parts, or never one.
    let no_exchange = swap(
        &fixture(),
        "control=\"8\" map-exchange=\"true\" map-flip=\"true\"",
        "control=\"8\"",
    );
    let p = printed(&no_exchange, &rows_for("Wende", 1, "31"));
    assert_eq!(p.whole("Wende").stops.len(), 5);
    assert_eq!(p.stale_rows(), stale("Wende", 1, "31", None));
    let unsplit = "[[assignments]]\ncourse = \"Wende\"\nlayout = \"a4\"\nsplit = false\n";
    let p = printed(
        &fixture(),
        &(unsplit.to_string() + &rows_for("Wende", 1, "31")),
    );
    assert_eq!(p.stale_rows(), stale("Wende", 1, "31", None));
    let p = printed(
        &many_parts(MAX_PARTS_PER_COURSE + 1),
        &rows_for("Viele", 1, "31"),
    );
    assert_eq!(p.stale_rows(), stale("Viele", 1, "31", None));
    let p = printed(&fixture(), &rows_for("Wechsel-2", 1, "34"));
    assert_eq!(p.stale_rows(), stale("Wechsel-2", 1, "34", None));
}

#[test]
fn a_stale_part_row_is_named_once() {
    // A control and a white-out that the file does not have either; two corrections are two rows.
    let rows = format!(
        "[[assignments]]\ncourse = \"Wende\"\npart = 3\nlayout = \"a4\"\nmask = \"whiteout-77\"\n\
         [[numbers]]\ncontrol = \"99\"\ncourse = \"Wende\"\npart = 3\ndirection = 1.0\n\
         [[numbers]]\ncontrol = \"31\"\ncourse = \"Wende\"\npart = 3\ndirection = 1.0\n{}",
        rows_for("Alt", 1, "31")
    );
    let p = printed(&fixture(), &rows);
    assert_eq!(p.stale_rows().len(), 3, "{:?}", p.stale_rows());
    // A missing course keeps the notes it had.
    assert_eq!(
        p.courses.stale,
        [
            Stale::Assignment {
                course: "Alt".into()
            },
            Stale::Correction {
                control: "31".into(),
                scope: CorrectionScope::Course("Alt".into())
            },
        ]
    );
}

#[test]
fn a_row_of_a_part_of_variations_is_stale_when_none_has_it() {
    let chosen = |rows: String| printed(&fixture(), &(GABEL.to_string() + &rows));
    assert!(chosen(rows_for("Gabel", 2, "36")).stale_rows().is_empty());
    let p = chosen(rows_for("Gabel", 3, "36"));
    assert_eq!(p.stale_rows(), stale("Gabel", 3, "36", Some(2)));
    // Nothing is chosen, so nothing is known about the parts.
    let p = printed(&fixture(), &rows_for("Gabel", 3, "36"));
    assert!(p.stale_rows().is_empty() && p.courses.stale.is_empty());
    // Only path B runs through 33.
    let p = chosen(rows_for("Gabel", 1, "33"));
    assert!(p.stale_rows().is_empty() && p.courses.stale.is_empty());
    // A row for a variation is no row of a part.
    let p = chosen(rows_for("Gabel A", 3, "36"));
    assert!(p.stale_rows().is_empty());
    assert_eq!(p.courses.stale.len(), 3, "{:?}", p.courses.stale);
}

#[test]
fn a_correction_for_a_control_of_another_part_is_stale() {
    let p = printed(&fixture(), &rows_for("Wende", 1, "33"));
    assert_eq!(
        p.courses.stale,
        [Stale::Correction {
            control: "33".into(),
            scope: CorrectionScope::Part {
                course: "Wende".into(),
                part: 1
            }
        }]
    );
    assert!(p.stale_rows().is_empty());
    // The exchange belongs to both parts, and the course's own row counts for the whole course.
    for rows in [
        rows_for("Wende", 1, "36"),
        rows_for("Wende", 2, "36"),
        "[[numbers]]\ncontrol = \"33\"\ncourse = \"Wende\"\ndirection = 1.0\n".into(),
    ] {
        let p = printed(&fixture(), &rows);
        assert!(p.courses.stale.is_empty(), "{:?}", p.courses.stale);
    }
}

#[test]
fn a_correction_for_a_course_counts_for_every_part() {
    let p = printed(&fixture(), "");
    let mut rows = BTreeSet::new();
    for course in &p.courses.event.courses {
        let name = course.part.as_ref().map_or(&course.name, |p| &p.course);
        // A printed variation has no rows of its own.
        assert!(!name.starts_with("Gabel "), "{name}");
        for stop in &course.stops {
            let control = &stop.control;
            rows.insert(format!(
                "[[numbers]]\ncontrol = \"{control}\"\ncourse = \"{name}\"\ndirection = 1.0\n"
            ));
        }
    }
    let p = printed(&fixture(), &Vec::from_iter(rows).concat());
    assert!(p.courses.stale.is_empty(), "{:?}", p.courses.stale);
}

#[test]
fn a_correction_counts_for_every_course_of_its_name() {
    let rows = "[[assignments]]\ncourse = \"Wende\"\nlayout = \"a4\"\nsplit = false\n";
    let correction = |control: &str| {
        format!("{rows}[[numbers]]\ncontrol = \"{control}\"\ncourse = \"Wende\"\ndirection = 1.0\n")
    };
    let body = renamed("Wechsel", "Wende");
    let p = printed(&body, rows);
    let named = p.courses.event.courses.iter().filter(|c| c.name == "Wende");
    let codes: Vec<Vec<&str>> = named
        .map(|c| c.stops.iter().map(|s| s.control.as_str()).collect())
        .collect();
    let [first, second] = &codes[..] else {
        panic!("{codes:?}");
    };
    let later = second.iter().find(|c| !first.contains(c)).unwrap();
    let p = printed(&body, &correction(later));
    assert!(p.courses.stale.is_empty(), "{:?}", p.courses.stale);
    let p = printed(&body, &correction("99"));
    assert!(
        matches!(&p.courses.stale[..], [Stale::Correction { control, .. }] if control == "99"),
        "{:?}",
        p.courses.stale
    );
}

#[test]
fn a_row_of_a_real_course_is_no_row_of_a_variation() {
    let rows = "[[assignments]]\ncourse = \"Gabel A\"\nlayout = \"a4\"\n";
    let stale = |body: &str| printed(body, rows).courses.stale;
    assert!(matches!(
        &stale(&fixture())[..],
        [Stale::VariationRow { .. }]
    ));
    let real = stale(&renamed("Wechsel-2", "Gabel A"));
    assert!(real.is_empty(), "{real:?}");
}

#[test]
fn the_second_course_of_one_name_is_not_reached_by_it() {
    let rows = "[[assignments]]\ncourse = \"Wende\"\nlayout = \"a4\"\nsplit = false\n";
    let p = printed(&renamed("Wechsel-2", "Wende"), rows);
    let courses = p.courses.event.courses.iter();
    let found: Vec<_> = courses
        .filter(|c| c.name == "Wende")
        .map(|c| p.courses.sheet_rows(c))
        .collect();
    let rows = |course: &str, part, [by_name, taken, shared]: [bool; 3]| SheetRows {
        course: course.into(),
        part,
        by_name,
        taken,
        shared,
    };
    assert_eq!(
        found,
        [
            rows("Wende", None, [true, false, true]),
            rows("Wende", None, [false, false, true])
        ]
    );

    // Two courses in parts: the first two parts have the name and the row of the other course's, the third does not.
    let p = printed(&renamed("Dreifach", "Wende"), "");
    let second = |c: &&Course<MapCoord>| c.part.as_ref().is_some_and(|p| p.count == 3);
    let found: Vec<_> = p.courses.event.courses.iter().filter(second).collect();
    let found: Vec<_> = found.iter().map(|c| p.courses.sheet_rows(c)).collect();
    let others = [
        rows("Wende", Some(1), [false, false, true]),
        rows("Wende", Some(2), [false, false, true]),
        rows("Wende", Some(3), [true, false, false]),
    ];
    assert_eq!(found[..3], others);

    // The name of part 2 means the real `Wechsel-2`, which has rows of its own.
    let p = printed(&fixture(), "");
    assert_eq!(
        p.courses.sheet_rows(p.part("Wechsel", 2)),
        rows("Wechsel", Some(2), [false, true, false])
    );
    // It still does when two courses `Wechsel` share the rows of that part.
    let p = printed(&renamed("Dreifach", "Wechsel"), "");
    let of = |number: u32, count: usize| {
        let is = |c: &&Course<MapCoord>| {
            let part = c.part.as_ref();
            part.is_some_and(|p| {
                (p.course.as_str(), p.number, p.count as usize) == ("Wechsel", number, count)
            })
        };
        let course = p.courses.event.courses.iter().find(is).unwrap();
        p.courses.sheet_rows(course)
    };
    for count in [2, 3] {
        assert_eq!(of(2, count), rows("Wechsel", Some(2), [false, true, true]));
    }
    // The first of them is the one that a command takes.
    assert_eq!(of(1, 2), rows("Wechsel", Some(1), [true, false, true]));

    // The rows of a whole course count for the parts of another, but not the other way round.
    let p = printed(&renamed("Wechsel-2", "Wende"), "");
    assert!(p.courses.sheet_rows(p.whole("Wende")).shared);
    assert!(!p.courses.sheet_rows(p.part("Wende", 1)).shared);
}

/// A course with forks prints as `<course> <code>`, and its rows still have the name of the course.
#[test]
fn a_plain_course_shares_the_rows_of_a_forked_one_of_its_name() {
    let shared = |p: &Printed| -> Vec<(String, bool)> {
        let courses = p.courses.event.courses.iter();
        courses
            .map(|c| (c, p.courses.sheet_rows(c)))
            .filter(|(_, rows)| rows.course == "Gabel")
            .map(|(c, rows)| (c.name.clone(), rows.shared))
            .collect()
    };
    let expect = |sheets: &[(&str, bool)]| -> Vec<(String, bool)> {
        sheets.iter().map(|(n, s)| (n.to_string(), *s)).collect()
    };
    // Two variations are one course, whole or in parts.
    let whole = GABEL.to_string() + "split = false\n";
    let sheets = [("Gabel A", false), ("Gabel B", false)];
    assert_eq!(shared(&printed(&fixture(), &whole)), expect(&sheets));
    let parts = ["Gabel A-1", "Gabel A-2", "Gabel B-1", "Gabel B-2"].map(|n| (n, false));
    assert_eq!(shared(&printed(&fixture(), GABEL)), expect(&parts));

    // `Wechsel-2` prints whole. With its new name its row is that of the variations too, and the other way round.
    let namesake = renamed("Wechsel-2", "Gabel");
    let mut found = shared(&printed(&namesake, &whole));
    found.sort();
    let sheets = [("Gabel", true), ("Gabel A", true), ("Gabel B", true)];
    assert_eq!(found, expect(&sheets));
    // The row of a part does not reach the course that prints whole, whose own row counts for the parts.
    let mut found = shared(&printed(&namesake, GABEL));
    found.sort();
    let mut sheets = vec![("Gabel", true)];
    sheets.extend(parts);
    assert_eq!(found, expect(&sheets));

    // Both print in parts: they share the parts that both have.
    let p = printed(&renamed("Dreifach", "Gabel"), GABEL);
    let of_part = |n: u32| {
        let courses = p.courses.event.courses.iter();
        let of = courses.map(|c| p.courses.sheet_rows(c));
        let of = of.filter(|rows| rows.course == "Gabel" && rows.part == Some(n));
        of.map(|rows| rows.shared).collect::<Vec<_>>()
    };
    assert_eq!(
        [1, 2, 3].map(of_part),
        [vec![true; 3], vec![true; 3], vec![false]]
    );
}

#[test]
fn a_correction_says_what_it_applies_to() {
    let (course, part) = ("Wende".to_string(), 2);
    let scopes = [
        CorrectionScope::Layout("a4".into()),
        CorrectionScope::Course(course.clone()),
        CorrectionScope::Part { course, part },
    ];
    let texts = scopes.map(|s| s.to_string());
    assert_eq!(
        texts,
        ["layout a4", "course Wende", "part 2 of course Wende"]
    );
}

#[test]
fn the_note_about_the_parts_of_a_variation_names_the_course_with_the_row() {
    let p = printed(&fixture(), GABEL);
    let [PartNote::Parts { settings, .. }] = &p.part_notes("Gabel A")[..] else {
        panic!("{:?}", p.courses.part_notes);
    };
    assert_eq!(settings, "Gabel");
}

#[test]
fn a_box_over_numbers_of_a_pair_cannot_go_to_the_back() {
    // A text over the whole page leaves the box no free spot.
    let line = "\"XXXXXXXX\"";
    let rows = |fallback: &str| {
        format!(
            "page_mm = [110.0, 100.0]\nmap_frame = {{ margin_mm = 4.0 }}\n[[layouts.elements]]\nid = \"t\"\n\
             kind = \"text\"\nsize_pt = 60.0\nlines = [{line}, {line}, {line}, {line}, {line}]\n\
             anchor = {{ to = \"page\", corner = \"top_left\", offset_mm = [0.0, 0.0] }}\n\
             [[description_placements]]\ncourse = \"Wende\"\nat = \"auto\"\nfallback = \"{fallback}\"\n"
        )
    };
    for fallback in ["back", "warn"] {
        let p = printed(&fixture(), &rows(fallback));
        let (_, report) = p.sheet(p.part("Wende", 2));
        let covers = SheetNote::DescriptionCoversNumber {
            course: "Wende-2".into(),
            controls: vec!["36".into()],
            back_taken: true,
        };
        assert!(report.notes.contains(&covers), "{:?}", report.notes);
    }
}

#[test]
fn the_note_about_the_mask_of_a_part_knows_what_helps() {
    let remedy = |course: &str, part, own_mask, by_name| PartMaskRemedy {
        rows: SheetRows {
            course: course.into(),
            part: Some(part),
            by_name,
            taken: !by_name,
            shared: false,
        },
        own_mask,
    };
    let rows = format!(
        "{BIG}{}{}{}",
        corner("m"),
        masked("Wende", None, "m"),
        masked("Wende", Some(2), "m")
    );
    let p = printed(&fixture(), &rows);
    let (controls, advice) = p.uncovered_note("Wende", 1);
    // The start and the finish by their kind.
    assert_eq!(
        controls,
        [
            StopName::Control("33".into()),
            StopName::Finish("FIN1".into())
        ]
    );
    assert_eq!(advice, remedy("Wende", 1, false, true));
    let (controls, advice) = p.uncovered_note("Wende", 2);
    assert_eq!(controls[0], StopName::Start("STA1".into()));
    assert_eq!(advice, remedy("Wende", 2, true, true));

    // `Wechsel-2` is a course of its own, so the name of part 2 of Wechsel means that course.
    let rows = format!("{BIG}{}{}", corner("m"), masked("Wechsel", None, "m"));
    let p = printed(&fixture(), &rows);
    let advice = |number| p.uncovered_note("Wechsel", number).1;
    assert_eq!(advice(1), remedy("Wechsel", 1, false, true));
    assert_eq!(advice(2), remedy("Wechsel", 2, false, false));

    // The second of two courses with one name, and the part of a variation.
    let rows = format!("{BIG}{}{}", corner("m"), masked("Wende", None, "m"));
    let p = printed(&renamed("Dreifach", "Wende"), &rows);
    let third = |c: &&Course<MapCoord>| c.part.as_ref().is_some_and(|p| p.count == 3);
    let other = p.courses.event.courses.iter().find(third).unwrap();
    let (_, report) = p.sheet(other);
    let by_name = report.notes.iter().find_map(|n| match n {
        SheetNote::PartMaskUncovers { remedy, .. } => Some(remedy.rows.by_name),
        _ => None,
    });
    assert_eq!(by_name, Some(false));
    let rows = format!(
        "{BIG}{}[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\nmask = \"m\"\nvariations = [\"A\"]\n",
        corner("m")
    );
    let p = printed(&fixture(), &rows);
    assert_eq!(
        p.uncovered_note("Gabel A", 1).1,
        remedy("Gabel", 1, false, true)
    );
}

/// What the sheets of `Wende` overflow (area, length) when both are drawn in `orientation`.
fn drawn_overflow(p: &Printed, orientation: Orientation) -> (f64, f64) {
    let mut sum = (0.0, 0.0);
    for number in [1, 2] {
        let course = p.part("Wende", number);
        let (own, _) = layout_for(&p.project.project, p.courses.row_key(course));
        let layout = LayoutSpec {
            orientation,
            ..own.clone()
        };
        let logos = LogoCache::new();
        let (_, report) =
            render_course_sheet(&p.project, &p.map, &p.courses, course, &layout, &logos).unwrap();
        let [portrait, landscape] = report.print.orientation_overflow.unwrap();
        let (area, length) = match orientation {
            Orientation::Landscape => landscape,
            _ => portrait,
        };
        sum = (sum.0 + area, sum.1 + length);
    }
    sum
}

#[test]
fn a_pair_is_measured_as_it_is_drawn() {
    // With these water points the frame of only one of the two orientations holds the course and the point, so the
    // sheets centre differently in portrait and in landscape.
    let mut p = printed(&fixture(), "");
    for (x, y, together) in [
        (40_000, 200_000, Orientation::Landscape),
        (120_000, 140_000, Orientation::Landscape),
        (200_000, 0, Orientation::Portrait),
        (180_000, 120_000, Orientation::Portrait),
    ] {
        p.courses.event.specials = vec![Special::Water {
            pt: MapCoord::new(x, y),
            courses: CourseFilter::All,
            id: None,
        }];
        let [portrait, landscape] =
            [Orientation::Portrait, Orientation::Landscape].map(|o| drawn_overflow(&p, o).0);
        assert_eq!(landscape < portrait, together == Orientation::Landscape);
        for number in [1, 2] {
            let side = p.part("Wende", number);
            let layout = sheet_layout(&p.project, &p.map, &p.courses, side).unwrap();
            assert_eq!(layout.orientation, together, "{x} {y}");
        }
    }
}

#[test]
fn an_export_has_the_notes_about_the_flips_of_its_courses_only() {
    // Both sides of `Doppelwende` and of `Wende` are fixed to different orientations.
    let rows = "[[layouts]]\nid = \"p\"\norientation = \"portrait\"\n\
                [[layouts]]\nid = \"l\"\norientation = \"landscape\"\n\
                [[assignments]]\ncourse = \"Wende\"\npart = 1\nlayout = \"p\"\n\
                [[assignments]]\ncourse = \"Wende\"\npart = 2\nlayout = \"l\"\n";
    let p = printed(&fixture(), rows);
    let of = |names: &[&str]| -> Vec<(String, &str)> {
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        let selected = select_courses(&p.courses, &names).unwrap();
        let mut notes = course_event_notes(&p.courses);
        name_written_files(&mut notes, &p.courses, &selected, None);
        let parts = notes.iter().filter_map(|n| match n {
            SheetNote::Part(PartNote::Parts { course, .. }) => Some((course.clone(), "parts")),
            SheetNote::Part(PartNote::FlipPageDiffers { course, .. }) => {
                Some((course.clone(), "page"))
            }
            SheetNote::Part(PartNote::FlipThirdSide { course, .. }) => {
                Some((course.clone(), "side"))
            }
            _ => None,
        });
        parts.collect()
    };
    let wende = [("Wende".to_string(), "parts"), ("Wende".into(), "page")];
    let twice = [
        ("Doppelwende".to_string(), "parts"),
        ("Doppelwende".into(), "side"),
    ];
    assert_eq!(of(&["Wende"]), wende);
    assert_eq!(of(&["Doppelwende"]), twice);
    assert_eq!(of(&["Wechsel-2"]), []);
    let all = of(&[]);
    assert!(
        wende.iter().chain(&twice).all(|n| all.contains(n)),
        "{all:?}"
    );
}
