// SPDX-License-Identifier: AGPL-3.0-or-later

//! Courses with map exchanges print as one sheet per part, on the fixture `luebeck-parts.ppen`.

use std::path::{Path, PathBuf};

use freemapper_print::course::fit::FitOptions;
use freemapper_print::course::{Course, fit, read_ppen};
use freemapper_print::courses::{
    CorrectionScope, LoadedCourses, MaskNote, Stale, fit_course_file, layout_for, load_courses,
    mask_for, read_course_file,
};
use freemapper_print::describe::{
    BoxShape, BoxSource, Cell, DescriptionHeader, Row, description_box,
};
use freemapper_print::export::{
    SelectError, course_pdf_paths, course_sheet_pdf, select_courses, select_for_run,
};
use freemapper_print::numbers::{Conflict, Level, resolve};
use freemapper_print::omap::read::read_map_file;
use freemapper_print::omap::{MapCoord, MapDocument};
use freemapper_print::parts::{MAX_PARTS_PER_COURSE, Named, PartNote, SplitCourse};
use freemapper_print::project::{self, FILE_NAME, LoadedProject, SheetLang};
use freemapper_print::render::bounds::shape_bounds;
use freemapper_print::render::page::{RenderedPage, Shape, SheetItem};
use freemapper_print::sheet::{
    LogoCache, SheetNote, SheetReport, course_event_notes, map_to_page_mm, render_course_sheet,
};
use freemapper_print::variations::resolve_selection;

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
    assert!(p.courses.part_notes.is_empty());
    // The whole course of a name wins over the part.
    assert!(p.courses.course("Wechsel-2").unwrap().part.is_none());
    assert!(p.courses.course("Wechsel-1").unwrap().part.is_some());
    assert!(p.courses.course("Wechsel").is_none());
    // Each part has a file of its own; a part whose name a whole course has gets the number.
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
    assert!(p.courses.part_notes.is_empty());
    let last = p.part("Viele", 50);
    assert_eq!(last.stops.len(), 2);
    let p = printed(&many_parts(MAX_PARTS_PER_COURSE + 1), "");
    assert_eq!(p.whole("Viele").stops.len(), 52);
    let note = PartNote::TooMany {
        course: "Viele".into(),
        parts: 51,
    };
    assert_eq!(p.courses.part_notes, std::slice::from_ref(&note));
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
        assert!(select(&fixture(), rows, "Gabel A-").is_err());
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
