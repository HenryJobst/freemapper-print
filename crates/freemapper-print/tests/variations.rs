// SPDX-License-Identifier: AGPL-3.0-or-later

//! Choosing and expanding course variations in the course loader, and printing them as course sheets, on the
//! fixtures `luebeck-variations*.ppen` and `luebeck-teams.xml`.

use std::path::{Path, PathBuf};

use freemapper_print::course::fit::FitOptions;
use freemapper_print::course::{
    Course, CourseFilter, CourseNote, CoursePart, fit, read_ppen, read_ppen_with_variations,
};
use freemapper_print::courses::{
    CorrectionScope, CourseFile, LoadedCourses, MaskNote, RowTable, Stale, fit_course_file,
    load_courses, read_course_file,
};
use freemapper_print::export::{
    SelectError, course_pdf_paths, course_sheet_pdf, course_sheet_report,
    export_courses_single_file, select_courses,
};
use freemapper_print::numbers::{Level, resolve};
use freemapper_print::omap::read::read_map_file;
use freemapper_print::omap::{MapCoord, MapDocument};
use freemapper_print::project::{self, FILE_NAME};
use freemapper_print::render::page::Shape;
use freemapper_print::sheet::placeholders::{self, CourseValues, PlaceholderValues};
use freemapper_print::sheet::{LogoCache, SheetNote, course_event_notes, render_course_sheet};
use freemapper_print::variations::{
    FIRST_CODES, MAX_CHOSEN_VARIATIONS, SelectionError, VariantRequest, VariationNote,
    resolve_selection,
};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/courses")
        .join(name)
}

fn luebeck_map() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/maps/luebeck.omap")
}

/// A project folder with the Lübeck map, the course file `body` as `c.ppen`, the team table when `teams`, and
/// `rows` after the head and one layout.
fn project_with(body: &str, teams: bool, rows: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(luebeck_map(), dir.path().join("m.omap")).unwrap();
    std::fs::write(dir.path().join("c.ppen"), body).unwrap();
    let mut sources = "map = \"m.omap\"\ncourses = \"c.ppen\"\n".to_string();
    if teams {
        std::fs::copy(fixture("luebeck-teams.xml"), dir.path().join("t.xml")).unwrap();
        sources.push_str("assignments = \"t.xml\"\n");
    }
    let path = dir.path().join(FILE_NAME);
    std::fs::write(
        &path,
        format!(
            "format = 1\n[event]\ntitle = \"T\"\n[sources]\n{sources}[map]\nkind = \"sprint\"\n\
             [[layouts]]\nid = \"a4\"\n{rows}"
        ),
    )
    .unwrap();
    (dir, path)
}

fn fixture_text(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).unwrap()
}

fn load(path: &Path) -> LoadedCourses {
    let lp = project::load(path).unwrap();
    let map = read_map_file(&lp.map_path()).unwrap();
    load_courses(&lp, &map).unwrap().unwrap()
}

fn load_with(path: &Path, request: &VariantRequest) -> LoadedCourses {
    let lp = project::load(path).unwrap();
    let map = read_map_file(&lp.map_path()).unwrap();
    let file = read_course_file(&lp).unwrap().unwrap();
    fit_course_file(&lp, &map, file, request).unwrap()
}

fn course_file(path: &Path) -> CourseFile {
    let lp = project::load(path).unwrap();
    read_course_file(&lp).unwrap().unwrap()
}

fn names(loaded: &LoadedCourses) -> Vec<&str> {
    loaded
        .event
        .courses
        .iter()
        .map(|c| c.name.as_str())
        .collect()
}

fn chosen<'a>(loaded: &'a LoadedCourses, course: &str) -> &'a [String] {
    &loaded
        .variations
        .iter()
        .find(|v| v.course == course)
        .unwrap_or_else(|| panic!("no variation course {course}"))
        .chosen
}

fn row(course: &str, codes: &[&str]) -> String {
    let list: Vec<String> = codes.iter().map(|c| format!("\"{c}\"")).collect();
    format!(
        "[[assignments]]\ncourse = \"{course}\"\nlayout = \"a4\"\nvariations = [{}]\n",
        list.join(", ")
    )
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// A course file with the plain course `Kurz` and the variation course `Acht`: start, a loop of eight bodies of
/// one control each, finish.
fn eight_loop() -> String {
    let mut controls = String::from(
        "<control id=\"1\" kind=\"start\"><location x=\"-50\" y=\"60\" /></control>\n\
         <control id=\"2\" kind=\"normal\"><code>31</code><location x=\"20\" y=\"-30\" /></control>\n\
         <control id=\"5\" kind=\"finish\"><location x=\"60\" y=\"20\" /></control>\n",
    );
    for i in 0..8 {
        controls.push_str(&format!(
            "<control id=\"{}\" kind=\"normal\"><code>{}</code><location x=\"{}\" y=\"-100\" /></control>\n",
            10 + i,
            40 + i,
            -60 + 20 * i
        ));
    }
    let members: String = (0..=8)
        .map(|i| format!("<variation course-control=\"{}\" />", 20 + i))
        .collect();
    let mut ccs = String::from(
        "<course-control id=\"1\" control=\"1\"><next course-control=\"2\" /></course-control>\n\
         <course-control id=\"2\" control=\"5\" />\n\
         <course-control id=\"11\" control=\"1\"><next course-control=\"20\" /></course-control>\n",
    );
    // Member 0 is the exit (cc 20); member i (cc 20+i) runs to cc 30+i and back to the exit.
    ccs.push_str(&format!(
        "<course-control id=\"20\" control=\"2\" variation=\"loop\" variation-end=\"20\">\
         <next course-control=\"40\" />{members}</course-control>\n"
    ));
    for i in 1..=8 {
        ccs.push_str(&format!(
            "<course-control id=\"{}\" control=\"2\" variation=\"loop\" variation-end=\"20\">\
             <next course-control=\"{}\" />{members}</course-control>\n\
             <course-control id=\"{}\" control=\"{}\"><next course-control=\"20\" /></course-control>\n",
            20 + i,
            30 + i,
            30 + i,
            9 + i
        ));
    }
    ccs.push_str("<course-control id=\"40\" control=\"5\" />\n");
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<course-scribe-event>\n\
         <event id=\"1\"><title>Acht</title><map kind=\"OCAD\" scale=\"4000\" dpi=\"300\">luebeck.omap</map>\
         <all-controls print-scale=\"4000\" description-kind=\"symbols\" /></event>\n\
         {controls}\
         <course id=\"1\" kind=\"normal\" order=\"1\"><name>Kurz</name><first course-control=\"1\" />\
         <options print-scale=\"4000\" description-kind=\"symbols\" /></course>\n\
         <course id=\"2\" kind=\"normal\" order=\"2\"><name>Acht</name><first course-control=\"11\" />\
         <options print-scale=\"4000\" description-kind=\"symbols\" /></course>\n\
         {ccs}</course-scribe-event>\n"
    )
}

#[test]
fn unchosen_course_is_left_out_with_count_and_codes() {
    let (_d, path) = project_with(&fixture_text("luebeck-variations.ppen"), false, "");
    let loaded = load(&path);
    assert!(loaded.variation_notes.contains(&VariationNote::Unchosen {
        course: "Schleife".into(),
        count: 6,
        codes: strings(&["ABC", "ACB", "BAC", "BCA", "CAB", "CBA"]),
    }));
    assert!(!names(&loaded).iter().any(|n| n.starts_with("Schleife")));
    assert!(
        !loaded
            .notes
            .contains(&CourseNote::Variations("Schleife".into()))
    );
    assert_eq!(names(&loaded), ["Kurz"]);
    assert_eq!(chosen(&loaded, "Gabel"), [] as [String; 0]);
}

#[test]
fn big_loop_unchosen_lists_no_codes_but_first_codes() {
    let (_d, path) = project_with(&eight_loop(), false, "");
    let started = std::time::Instant::now();
    let loaded = load(&path);
    assert_eq!(loaded.variations.len(), 1);
    assert_eq!(loaded.variations[0].count, 40_320);
    assert_eq!(loaded.variations[0].first_codes.len(), FIRST_CODES);
    assert!(loaded.variation_notes.contains(&VariationNote::Unchosen {
        course: "Acht".into(),
        count: 40_320,
        codes: Vec::new(),
    }));
    // Nothing enumerates the 40,320 orders.
    assert!(started.elapsed().as_secs() < 30);
}

#[test]
fn project_choice_expands_in_order_at_the_course_position() {
    let (_d, path) = project_with(
        &fixture_text("luebeck-variations.ppen"),
        false,
        &row("Gabel", &["B", "A"]),
    );
    let loaded = load(&path);
    assert_eq!(names(&loaded), ["Kurz", "Gabel B", "Gabel A"]);
    let b = &loaded.event.courses[1];
    assert_eq!(b.family.as_deref(), Some("Gabel"));
    assert_eq!(chosen(&loaded, "Gabel"), strings(&["B", "A"]));
    assert_eq!(base(&loaded, "Gabel B"), "Gabel");
    assert_eq!(base(&loaded, "Gabel A"), "Gabel");
    assert_eq!(base(&loaded, "Kurz"), "Kurz");
    let unchosen = Course {
        name: "Gabel C".into(),
        ..loaded.event.courses[1].clone()
    };
    assert_eq!(loaded.row_key(&unchosen).course, "Gabel C");
    assert!(
        !loaded
            .notes
            .contains(&CourseNote::Variations("Gabel".into()))
    );
    // The variation course without a choice is still left out with its note.
    assert!(
        loaded
            .variation_notes
            .iter()
            .any(|n| matches!(n, VariationNote::Unchosen { course, .. } if course == "Schleife"))
    );
}

#[test]
fn specials_of_the_course_apply_to_its_variations() {
    // A water point for course 2 (Gabel) only.
    let body = fixture_text("luebeck-variations.ppen").replace(
        "</course-scribe-event>",
        "  <special-object id=\"1\" kind=\"water\">\n    <location x=\"10\" y=\"-10\" />\n    \
         <courses>\n      <course course=\"2\" />\n    </courses>\n  </special-object>\n</course-scribe-event>",
    );
    let (_d, path) = project_with(&body, false, &row("Gabel", &["A"]));
    let loaded = load(&path);
    assert_eq!(loaded.event.specials.len(), 1);
    let CourseFilter::Only(only) = loaded.event.specials[0].courses() else {
        panic!("{:?}", loaded.event.specials[0]);
    };
    assert!(only.iter().any(|n| n == "Gabel"), "{only:?}");
    assert!(only.iter().any(|n| n == "Gabel A"), "{only:?}");
    assert!(!only.iter().any(|n| n == "Kurz"), "{only:?}");
}

#[test]
fn a_variation_takes_no_special_objects_of_a_course_with_its_name() {
    // Course 4 is called `Gabel A` and has forks of its own, so variation A of `Gabel` can print under that name.
    let object = |id: u32, course: u32| {
        format!(
            "  <special-object id=\"{id}\" kind=\"water\">\n    <location x=\"10\" y=\"-10\" />\n    \
             <courses>\n      <course course=\"{course}\" />\n    </courses>\n  </special-object>\n"
        )
    };
    let body = fixture_text("luebeck-variations-clash.ppen")
        .replace(
            "<name>Gabel A</name>\n    <first course-control=\"51\" />",
            "<name>Gabel A</name>\n    <first course-control=\"11\" />",
        )
        .replace(
            "</course-scribe-event>",
            &format!("{}{}</course-scribe-event>", object(1, 2), object(2, 4)),
        );
    let rows = format!("{}{}", row("Gabel", &["A"]), row("Gabel A", &["B"]));
    let (_d, path) = project_with(&body, false, &rows);
    let loaded = load(&path);
    assert_eq!(names(&loaded), ["Kurz", "Gabel A", "Gabel A B"]);
    let on = |special: usize| -> Vec<&str> {
        let CourseFilter::Only(only) = loaded.event.specials[special].courses() else {
            panic!("{:?}", loaded.event.specials[special]);
        };
        let printed = names(&loaded);
        printed
            .into_iter()
            .filter(|n| only.iter().any(|o| o == n))
            .collect()
    };
    assert_eq!(on(0), ["Gabel A"]);
    assert_eq!(on(1), ["Gabel A B"]);
}

#[test]
fn a_variation_takes_no_special_objects_of_a_refused_course_with_its_name() {
    // Course 4 is called `Gabel A`; the two branches of its fork disagree, so the reader refuses it.
    let body = fixture_text("luebeck-variations-clash.ppen")
        .replace(
            "<name>Gabel A</name>\n    <first course-control=\"51\" />",
            "<name>Gabel A</name>\n    <first course-control=\"61\" />",
        )
        .replace(
            "</course-scribe-event>",
            "  <course-control id=\"61\" control=\"1\"><next course-control=\"62\" /></course-control>\n  \
             <course-control id=\"62\" control=\"2\" variation=\"fork\" variation-end=\"64\">\
             <next course-control=\"64\" /><variation course-control=\"62\" />\
             <variation course-control=\"63\" /></course-control>\n  \
             <course-control id=\"63\" control=\"2\" variation=\"fork\" variation-end=\"64\">\
             <next course-control=\"64\" /><variation course-control=\"62\" /></course-control>\n  \
             <course-control id=\"64\" control=\"5\" />\n  \
             <special-object id=\"1\" kind=\"water\"><location x=\"10\" y=\"-10\" />\
             <courses><course course=\"4\" /></courses></special-object>\n</course-scribe-event>",
        );
    let (_d, path) = project_with(&body, false, &row("Gabel", &["A"]));
    let loaded = load(&path);
    assert!(
        loaded
            .variation_notes
            .iter()
            .any(|n| matches!(n, VariationNote::Unreadable { course, .. } if course == "Gabel A")),
        "{:?}",
        loaded.variation_notes
    );
    assert_eq!(names(&loaded), ["Kurz", "Gabel A"]);
    assert_eq!(loaded.event.specials.len(), 1);
    let CourseFilter::Only(only) = loaded.event.specials[0].courses() else {
        panic!("{:?}", loaded.event.specials[0]);
    };
    assert!(only.is_empty(), "{only:?}");
}

#[test]
fn a_course_file_with_too_much_variation_text_is_refused() {
    // 10,000 objects with eight variation names of over 200 characters each, more than 16 MiB in all.
    let long = "S".repeat(200);
    let objects: String = (1..=10_000)
        .map(|id| {
            format!(
                "<special-object id=\"{id}\" kind=\"water\"><location x=\"10\" y=\"-10\" />\
                 <courses><course course=\"2\" /></courses></special-object>\n"
            )
        })
        .collect();
    let body = eight_loop()
        .replace("<name>Acht</name>", &format!("<name>{long}</name>"))
        .replace(
            "</course-scribe-event>",
            &format!("{objects}</course-scribe-event>"),
        );
    let load_codes = |codes: &[&str]| {
        let (_d, path) = project_with(&body, false, &row(&long, codes));
        let lp = project::load(&path).unwrap();
        let map = read_map_file(&lp.map_path()).unwrap();
        load_courses(&lp, &map).map(|loaded| loaded.unwrap().event.specials.len())
    };
    assert_eq!(load_codes(&["ABCDEFGH"]).unwrap(), 10_000);
    let err = load_codes(&[
        "ABCDEFGH", "BACDEFGH", "CABDEFGH", "DABCEFGH", "EABCDFGH", "FABCDEGH", "GABCDEFH",
        "HABCDEFG",
    ])
    .unwrap_err();
    assert!(
        format!("{err:?}").contains("more than 16 MiB of variation names in the special objects"),
        "{err:?}"
    );
}

#[test]
fn team_table_unites_with_the_project_choice() {
    let (_d, path) = project_with(
        &fixture_text("luebeck-variations.ppen"),
        true,
        &row("Gabel", &["A"]),
    );
    let loaded = load(&path);
    assert_eq!(chosen(&loaded, "Gabel"), strings(&["A", "B"]));
    assert_eq!(chosen(&loaded, "Schleife"), strings(&["ABC"]));
    assert_eq!(
        names(&loaded),
        ["Kurz", "Gabel A", "Gabel B", "Schleife ABC"]
    );
    let unmatched = VariationNote::AssignmentsUnmatched {
        course: "Gabel".into(),
        codes: strings(&["C"]),
    };
    let n = loaded
        .variation_notes
        .iter()
        .find(|n| **n == unmatched)
        .expect("the unmatched team code");
    assert!(!n.is_error() && !n.is_info());
    let family = VariationNote::FamilyUnknown {
        families: vec!["Staffel".into()],
        more: 0,
    };
    let n = loaded
        .variation_notes
        .iter()
        .find(|n| **n == family)
        .expect("the unknown family");
    assert!(n.is_info() && !n.is_error());
    assert_eq!(n.course(), None);
}

#[test]
fn team_rows_without_family_match_course_and_code() {
    let teams = fixture_text("luebeck-teams.xml")
        .replace("<CourseFamily>Schleife</CourseFamily>", "")
        .replace(
            "<CourseName>Schleife ABC</CourseName>",
            "<CourseName>Schleife CBA</CourseName>",
        );
    let (dir, path) = project_with(&fixture_text("luebeck-variations.ppen"), true, "");
    std::fs::write(dir.path().join("t.xml"), teams).unwrap();
    let loaded = load(&path);
    assert_eq!(chosen(&loaded, "Schleife"), strings(&["CBA"]));
}

#[test]
fn unknown_project_code_is_an_error_listing_valid_codes() {
    let (_d, path) = project_with(
        &fixture_text("luebeck-variations.ppen"),
        false,
        &row("Gabel", &["A", "a"]),
    );
    let loaded = load(&path);
    let note = VariationNote::Unknown {
        course: "Gabel".into(),
        code: "a".into(),
        valid: strings(&["A", "B"]),
    };
    assert!(note.is_error());
    assert_eq!(note.course(), Some("Gabel"));
    assert!(
        loaded.variation_notes.contains(&note),
        "{:?}",
        loaded.variation_notes
    );
    assert!(names(&loaded).contains(&"Gabel A"));
    assert_eq!(chosen(&loaded, "Gabel"), strings(&["A"]));
}

#[test]
fn an_overlong_project_code_is_unknown_and_shown_short() {
    let long = "A".repeat(200);
    let (_d, path) = project_with(
        &fixture_text("luebeck-variations.ppen"),
        false,
        &row("Gabel", &[&long]),
    );
    let loaded = load(&path);
    let code = loaded
        .variation_notes
        .iter()
        .find_map(|n| match n {
            VariationNote::Unknown { code, .. } => Some(code.clone()),
            _ => None,
        })
        .expect("an unknown code");
    assert!(code.chars().count() <= 65, "{code}");
}

#[test]
fn more_than_500_chosen_is_too_many() {
    let body = eight_loop();
    let (_, v) = read_ppen_with_variations(body.as_bytes()).unwrap();
    let codes = v.courses[0].first_codes(MAX_CHOSEN_VARIATIONS + 1);
    assert_eq!(codes.len(), 501);
    let refs: Vec<&str> = codes.iter().map(String::as_str).collect();
    let (_d, path) = project_with(&body, false, &row("Acht", &refs));
    let loaded = load(&path);
    let note = VariationNote::TooMany {
        course: "Acht".into(),
        chosen: 501,
        max: MAX_CHOSEN_VARIATIONS,
    };
    assert!(note.is_error());
    assert!(
        loaded.variation_notes.contains(&note),
        "{:?}",
        loaded.variation_notes
    );
    assert_eq!(names(&loaded), ["Kurz"]);
    // Exactly 500 is allowed.
    let (_d, path) = project_with(&body, false, &row("Acht", &refs[..500]));
    let loaded = load(&path);
    assert_eq!(loaded.event.courses.len(), 501);
}

#[test]
fn replace_overrides_project_and_teams() {
    let (_d, path) = project_with(
        &fixture_text("luebeck-variations.ppen"),
        true,
        &row("Gabel", &["A"]),
    );
    let request = VariantRequest {
        replace: vec![("Gabel".into(), strings(&["B"]))],
        add: Vec::new(),
    };
    let loaded = load_with(&path, &request);
    assert_eq!(chosen(&loaded, "Gabel"), strings(&["B"]));
    assert_eq!(chosen(&loaded, "Schleife"), strings(&["ABC"]));
    assert!(!loaded.variation_notes.iter().any(|n| matches!(
        n,
        VariationNote::AssignmentsUnmatched { course, .. } if course == "Gabel"
    )));
}

#[test]
fn add_extends_the_choice() {
    let (_d, path) = project_with(
        &fixture_text("luebeck-variations.ppen"),
        false,
        &row("Gabel", &["A"]),
    );
    let request = VariantRequest {
        replace: Vec::new(),
        add: vec![
            ("Gabel".into(), strings(&["B", "A"])),
            ("Schleife".into(), strings(&["CBA"])),
        ],
    };
    let loaded = load_with(&path, &request);
    assert_eq!(chosen(&loaded, "Gabel"), strings(&["A", "B"]));
    assert_eq!(chosen(&loaded, "Schleife"), strings(&["CBA"]));
}

#[test]
fn plain_course_named_like_a_variation_wins_and_the_clash_is_an_error() {
    let (_d, path) = project_with(
        &fixture_text("luebeck-variations-clash.ppen"),
        false,
        &row("Gabel", &["A", "B"]),
    );
    let loaded = load(&path);
    let note = VariationNote::NameTaken {
        course: "Gabel".into(),
        name: "Gabel A".into(),
    };
    assert!(note.is_error());
    assert!(
        loaded.variation_notes.contains(&note),
        "{:?}",
        loaded.variation_notes
    );
    assert_eq!(
        names(&loaded).iter().filter(|n| **n == "Gabel A").count(),
        1
    );
    assert!(names(&loaded).contains(&"Gabel B"));
    // The plain course keeps its own rows.
    assert_eq!(base(&loaded, "Gabel A"), "Gabel A");
    assert_eq!(base(&loaded, "Gabel B"), "Gabel");
    assert_eq!(chosen(&loaded, "Gabel"), strings(&["B"]));
}

fn correction(course: &str, control: &str) -> String {
    format!("[[numbers]]\ncontrol = \"{control}\"\ncourse = \"{course}\"\ndirection = 90.0\n")
}

#[test]
fn stale_entries_know_variation_courses() {
    let rows = format!(
        "[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\n{}{}",
        correction("Gabel", "32"),
        correction("Gabel", "36"),
    );
    let (_d, path) = project_with(&fixture_text("luebeck-variations.ppen"), false, &rows);
    let loaded = load(&path);
    assert!(
        !loaded
            .stale
            .iter()
            .any(|s| matches!(s, Stale::Assignment { course } if course == "Gabel")),
        "{:?}",
        loaded.stale
    );
    assert!(!loaded.stale.contains(&Stale::Correction {
        control: "32".into(),
        scope: CorrectionScope::Course("Gabel".into()),
    }));
    assert!(loaded.stale.contains(&Stale::Correction {
        control: "36".into(),
        scope: CorrectionScope::Course("Gabel".into()),
    }));
}

#[test]
fn rows_named_after_a_variation_are_stale_and_name_the_base_course() {
    let rows = format!(
        "{}[[assignments]]\ncourse = \"Gabel A\"\nlayout = \"a4\"\n\
         [[assignments]]\ncourse = \"Gabel B\"\nlayout = \"a4\"\n{}\
         [[description_placements]]\ncourse = \"Gabel A\"\n",
        row("Gabel", &["A"]),
        correction("Gabel A", "32"),
    );
    let (_d, path) = project_with(&fixture_text("luebeck-variations.ppen"), false, &rows);
    let loaded = load(&path);
    let row_of = |table, course: &str| Stale::VariationRow {
        table,
        course: course.into(),
        base: "Gabel".into(),
    };
    // A printed variation (`Gabel A`) and one that does not print (`Gabel B`) alike.
    for stale in [
        row_of(RowTable::Assignment, "Gabel A"),
        row_of(RowTable::Assignment, "Gabel B"),
        row_of(RowTable::Correction, "Gabel A"),
        row_of(RowTable::DescriptionPlacement, "Gabel A"),
    ] {
        assert!(stale.is_warning());
        assert!(
            loaded.stale.contains(&stale),
            "{stale:?} in {:?}",
            loaded.stale
        );
    }
    // One note per row: not also "no such course" or "no such control".
    assert_eq!(loaded.stale.len(), 4, "{:?}", loaded.stale);
}

#[test]
fn variations_on_a_course_without_forks_or_loops_are_stale() {
    let rows = format!("{}{}", row("Kurz", &["A"]), row("Gabel", &["A"]));
    let (_d, path) = project_with(&fixture_text("luebeck-variations.ppen"), false, &rows);
    let loaded = load(&path);
    assert_eq!(
        loaded.stale,
        [Stale::VariationsOnPlainCourse {
            course: "Kurz".into()
        }]
    );
    assert!(loaded.stale[0].is_warning());
}

/// The variation fixture with `Gabel` broken: member 13 loses its list, so the fork's members disagree and the
/// reader refuses the course.
fn refused_gabel() -> String {
    let body = fixture_text("luebeck-variations.ppen").replacen(
        "<course-control id=\"13\" control=\"2\" variation=\"fork\" variation-end=\"17\">\n    \
         <next course-control=\"16\" />\n    <variation course-control=\"12\" />\n    \
         <variation course-control=\"13\" />",
        "<course-control id=\"13\" control=\"2\" variation=\"fork\" variation-end=\"17\">\n    \
         <next course-control=\"16\" />\n    <variation course-control=\"12\" />",
        1,
    );
    assert_ne!(body, fixture_text("luebeck-variations.ppen"));
    body
}

/// The variation fixture with a second variation course `Gabel A` on the course-controls of `Gabel`.
fn with_gabel_a_course() -> String {
    fixture_text("luebeck-variations.ppen").replace(
        "  <course-control id=\"1\" control=\"1\">",
        "  <course id=\"4\" kind=\"normal\" order=\"4\">\n    <name>Gabel A</name>\n    \
         <first course-control=\"11\" />\n  </course>\n  <course-control id=\"1\" control=\"1\">",
    )
}

#[test]
fn team_family_of_a_refused_course_is_not_unknown() {
    let (_d, path) = project_with(&refused_gabel(), true, "");
    let loaded = load(&path);
    assert!(
        loaded
            .variation_notes
            .iter()
            .any(|n| matches!(n, VariationNote::Unreadable { course, .. } if course == "Gabel"))
    );
    assert!(
        !loaded
            .variation_notes
            .contains(&VariationNote::FamilyUnknown {
                families: vec!["Gabel".into()],
                more: 0,
            })
    );
    assert!(
        loaded
            .variation_notes
            .contains(&VariationNote::FamilyUnknown {
                families: vec!["Staffel".into()],
                more: 0,
            })
    );
}

#[test]
fn team_family_of_a_plain_course_is_unknown() {
    let teams = fixture_text("luebeck-teams.xml")
        .replace(
            "<CourseName>Staffel A</CourseName>",
            "<CourseName>Kurz A</CourseName>",
        )
        .replace(
            "<CourseFamily>Staffel</CourseFamily>",
            "<CourseFamily>Kurz</CourseFamily>",
        );
    let (dir, path) = project_with(&fixture_text("luebeck-variations.ppen"), true, "");
    std::fs::write(dir.path().join("t.xml"), teams).unwrap();
    let loaded = load(&path);
    assert!(
        loaded
            .variation_notes
            .contains(&VariationNote::FamilyUnknown {
                families: vec!["Kurz".into()],
                more: 0,
            })
    );
    assert_eq!(names(&loaded).iter().filter(|n| **n == "Kurz").count(), 1);
    assert!(!names(&loaded).contains(&"Kurz A"));
}

#[test]
fn rows_of_a_refused_course_are_not_stale() {
    let body = refused_gabel();
    let rows = format!(
        "[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\n{}",
        correction("Gabel", "99")
    );
    let (_d, path) = project_with(&body, false, &rows);
    let loaded = load(&path);
    let reason = loaded
        .variation_notes
        .iter()
        .find_map(|n| match n {
            VariationNote::Unreadable { course, reason } if course == "Gabel" => Some(reason),
            _ => None,
        })
        .expect("Gabel is refused");
    assert!(!reason.to_string().is_empty());
    assert!(
        !loaded
            .notes
            .contains(&CourseNote::Variations("Gabel".into()))
    );
    assert!(loaded.stale.is_empty(), "{:?}", loaded.stale);
}

#[test]
fn control_not_visited_is_info() {
    let rows = format!("{}{}", row("Gabel", &["A", "B"]), correction("Gabel", "32"));
    let (_d, path) = project_with(&fixture_text("luebeck-variations.ppen"), false, &rows);
    let loaded = load(&path);
    let note = VariationNote::ControlNotVisited {
        course: "Gabel B".into(),
        control: "32".into(),
    };
    assert!(note.is_info() && !note.is_error());
    assert!(
        loaded.variation_notes.contains(&note),
        "{:?}",
        loaded.variation_notes
    );
    assert!(!loaded.variation_notes.iter().any(|n| matches!(
        n,
        VariationNote::ControlNotVisited { course, .. } if course == "Gabel A"
    )));
}

#[test]
fn white_out_note_names_the_base_course_once() {
    let body = fixture_text("luebeck-variations.ppen").replace(
        "</course-scribe-event>",
        "  <special-object id=\"1\" kind=\"white-out\">\n    <location x=\"0\" y=\"0\" />\n    \
         <location x=\"10\" y=\"0\" />\n    <location x=\"10\" y=\"10\" />\n    \
         <courses>\n      <course course=\"2\" />\n    </courses>\n  </special-object>\n</course-scribe-event>",
    );
    let rows = "[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\nmask = \"whiteout-1\"\n\
                variations = [\"A\", \"B\"]\n";
    let (_d, path) = project_with(&body, false, rows);
    let loaded = load(&path);
    assert_eq!(names(&loaded), ["Kurz", "Gabel A", "Gabel B"]);
    let named: Vec<&str> = loaded
        .mask_notes
        .iter()
        .filter_map(|n| match n {
            MaskNote::WhiteOutByNumber { course, .. } => Some(course.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(named, ["Gabel"]);
}

#[test]
fn a_team_file_that_cannot_be_read_names_the_team_file() {
    let (dir, path) = project_with(&fixture_text("luebeck-variations.ppen"), true, "");
    std::fs::write(dir.path().join("t.xml"), "<NotCourseData/>").unwrap();
    let lp = project::load(&path).unwrap();
    let err = read_course_file(&lp).unwrap_err();
    assert!(err.to_string().contains("t.xml"), "{err}");
    std::fs::remove_file(dir.path().join("t.xml")).unwrap();
    let err = read_course_file(&lp).unwrap_err();
    assert!(err.to_string().contains("t.xml"), "{err}");
}

// ---- resolve_selection ----

fn selection_file(name: &str) -> (tempfile::TempDir, CourseFile) {
    let (dir, path) = project_with(&fixture_text(name), false, "");
    (dir, course_file(&path))
}

#[test]
fn resolve_selection_shorthand_adds_the_code() {
    let (_d, file) = selection_file("luebeck-variations.ppen");
    let s = resolve_selection(&file, &strings(&["Gabel B", "Kurz"]), &[]).unwrap();
    assert_eq!(s.names, strings(&["Gabel B", "Kurz"]));
    assert_eq!(s.request.add, vec![("Gabel".to_string(), strings(&["B"]))]);
    assert!(s.request.replace.is_empty());
}

#[test]
fn resolve_selection_base_name_stays() {
    let (_d, file) = selection_file("luebeck-variations.ppen");
    let s = resolve_selection(&file, &strings(&["Gabel", "Nirgends"]), &[]).unwrap();
    assert_eq!(s.names, strings(&["Gabel", "Nirgends"]));
    assert_eq!(s.request, VariantRequest::default());
}

#[test]
fn resolve_selection_plain_name_wins_over_shorthand() {
    let (_d, file) = selection_file("luebeck-variations-clash.ppen");
    let s = resolve_selection(&file, &strings(&["Gabel A"]), &[]).unwrap();
    assert_eq!(s.names, strings(&["Gabel A"]));
    assert_eq!(s.request, VariantRequest::default());
}

#[test]
fn resolve_selection_variants_replace_in_given_order() {
    let (_d, file) = selection_file("luebeck-variations.ppen");
    let s = resolve_selection(&file, &strings(&["Gabel"]), &strings(&["B", "A", "B"])).unwrap();
    assert_eq!(s.names, strings(&["Gabel B", "Gabel A"]));
    assert_eq!(
        s.request.replace,
        vec![("Gabel".to_string(), strings(&["B", "A"]))]
    );
    assert!(s.request.add.is_empty());
}

#[test]
fn resolve_selection_variant_needs_exactly_one_course() {
    let (_d, file) = selection_file("luebeck-variations.ppen");
    for courses in [strings(&[]), strings(&["Gabel", "Schleife"])] {
        assert_eq!(
            resolve_selection(&file, &courses, &strings(&["A"])),
            Err(SelectionError::VariantNeedsOneCourse)
        );
    }
}

#[test]
fn resolve_selection_variant_on_plain_course() {
    let (_d, file) = selection_file("luebeck-variations.ppen");
    assert_eq!(
        resolve_selection(&file, &strings(&["Kurz"]), &strings(&["A"])),
        Err(SelectionError::VariantOnPlainCourse {
            course: "Kurz".into()
        })
    );
}

#[test]
fn resolve_selection_unknown_variant_lists_valid_codes() {
    let (_d, file) = selection_file("luebeck-variations.ppen");
    // An empty code is `EmptyCode` (unit test in `variations`).
    for code in ["C", "a", "AB"] {
        assert_eq!(
            resolve_selection(&file, &strings(&["Gabel"]), &strings(&[code])),
            Err(SelectionError::UnknownVariant {
                course: "Gabel".into(),
                code: code.into(),
                valid: strings(&["A", "B"]),
            }),
            "{code}"
        );
    }
    // The shorthand checks the code too, in any case.
    assert_eq!(
        resolve_selection(&file, &strings(&["Gabel a"]), &[]),
        Err(SelectionError::UnknownVariant {
            course: "Gabel".into(),
            code: "a".into(),
            valid: strings(&["A", "B"]),
        })
    );
    // An overlong code is never walked and comes back short.
    let long = "A".repeat(500);
    let Err(SelectionError::UnknownVariant { code, .. }) =
        resolve_selection(&file, &strings(&["Gabel"]), &[long])
    else {
        panic!("not unknown");
    };
    assert!(code.chars().count() <= 65, "{code}");
}

#[test]
fn resolve_selection_variant_on_refused_course() {
    let (dir, path) = project_with(&refused_gabel(), false, "");
    let file = course_file(&path);
    drop(dir);
    assert_eq!(
        resolve_selection(&file, &strings(&["Gabel"]), &strings(&["A"])),
        Err(SelectionError::VariantOnRefusedCourse {
            course: "Gabel".into()
        })
    );
}

#[test]
fn resolve_selection_variant_on_unknown_course_is_left_to_the_selection() {
    let (_d, file) = selection_file("luebeck-variations.ppen");
    let s = resolve_selection(&file, &strings(&["Gabl"]), &strings(&["A"])).unwrap();
    assert_eq!(s.names, strings(&["Gabl"]));
    assert_eq!(s.request, VariantRequest::default());
}

#[test]
fn resolve_selection_shorthand_takes_the_longest_course_name() {
    let (_d, path) = project_with(&with_gabel_a_course(), false, "");
    let file = course_file(&path);
    let names: Vec<&str> = file
        .variations
        .courses
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["Gabel", "Schleife", "Gabel A"]);
    let s = resolve_selection(&file, &strings(&["Gabel A B"]), &[]).unwrap();
    assert_eq!(
        s.request.add,
        vec![("Gabel A".to_string(), strings(&["B"]))]
    );
    // `Gabel A` is a variation course itself, so its name selects it; `Gabel` + `A` needs the variant.
    let s = resolve_selection(&file, &strings(&["Gabel A"]), &[]).unwrap();
    assert_eq!(s.request, VariantRequest::default());
    // A wrong code is wrong for the longest name; for `Gabel` the code would be `A C`, which no course has.
    assert_eq!(
        resolve_selection(&file, &strings(&["Gabel A C"]), &[]),
        Err(SelectionError::UnknownVariant {
            course: "Gabel A".into(),
            code: "C".into(),
            valid: strings(&["A", "B"]),
        })
    );
}

#[test]
fn resolve_selection_too_many_variants() {
    let (_d, file) = selection_file("luebeck-variations.ppen");
    let many = vec!["A".to_string(); MAX_CHOSEN_VARIATIONS + 1];
    assert_eq!(
        resolve_selection(&file, &strings(&["Gabel"]), &many),
        Err(SelectionError::TooManyVariants {
            course: "Gabel".into(),
            given: 501,
            max: MAX_CHOSEN_VARIATIONS,
        })
    );
}

// ---- sheets, selection and files ----

/// The project at `path`, its map and its courses as the loader gives them.
fn load_all(path: &Path) -> (project::LoadedProject, MapDocument, LoadedCourses) {
    let lp = project::load(path).unwrap();
    let map = read_map_file(&lp.map_path()).unwrap();
    let courses = load_courses(&lp, &map).unwrap().unwrap();
    (lp, map, courses)
}

/// The course whose project rows the printed course `name` takes.
fn base(loaded: &LoadedCourses, name: &str) -> String {
    loaded.row_key(event_course(loaded, name)).course.to_owned()
}

fn event_course<'a>(courses: &'a LoadedCourses, name: &str) -> &'a Course<MapCoord> {
    courses
        .event
        .courses
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no course {name}"))
}

fn course_names(selected: &[&Course<MapCoord>]) -> Vec<String> {
    selected.iter().map(|c| c.name.clone()).collect()
}

/// The fixture `name` with control descriptions for the start and controls 31, 32 and 34, so that a sheet
/// draws a description box.
fn described(name: &str) -> String {
    let mut text = fixture_text(name);
    for (code, symbol) in [("31", "1.10"), ("32", "3.9"), ("34", "6.1")] {
        let tag = format!("<code>{code}</code>");
        text = text.replacen(
            &tag,
            &format!("{tag}\n    <description box=\"D\" iof-2004-ref=\"{symbol}\" />"),
            1,
        );
    }
    text.replacen(
        "<location x=\"-50\" y=\"60\" />",
        "<location x=\"-50\" y=\"60\" />\n    <description box=\"all\" iof-2004-ref=\"14.3\" />",
        1,
    )
}

#[test]
fn variation_sheet_pdf_equals_plain_course_with_its_path() {
    let fixed_box = |course: &str| {
        format!(
            "[[description_placements]]\ncourse = \"{course}\"\n\
             at = {{ to = \"page\", corner = \"top_left\", offset_mm = [10.0, 10.0] }}\n"
        )
    };
    let (_a, varied) = project_with(
        &described("luebeck-variations.ppen"),
        false,
        &format!("{}{}", row("Gabel", &["A"]), fixed_box("Gabel")),
    );
    let (_b, plain) = project_with(
        &described("luebeck-variations-path.ppen"),
        false,
        &format!(
            "[[assignments]]\ncourse = \"Gabel A\"\nlayout = \"a4\"\n{}",
            fixed_box("Gabel A")
        ),
    );
    let (lp_v, map_v, courses_v) = load_all(&varied);
    let (lp_p, map_p, courses_p) = load_all(&plain);
    let logos = LogoCache::new();
    let (pdf_v, layout_v, report_v) = course_sheet_pdf(
        &lp_v,
        &map_v,
        &courses_v,
        event_course(&courses_v, "Gabel A"),
        &logos,
    )
    .unwrap();
    let (pdf_p, layout_p, report_p) = course_sheet_pdf(
        &lp_p,
        &map_p,
        &courses_p,
        event_course(&courses_p, "Gabel A"),
        &logos,
    )
    .unwrap();
    assert_eq!(layout_v.id, layout_p.id);
    assert_eq!(report_v.numbers, report_p.numbers);
    assert!(
        !report_v
            .notes
            .iter()
            .any(|n| matches!(n, SheetNote::NoDescriptionBox { .. })),
        "{:?}",
        report_v.notes
    );
    assert!(report_v.description.is_some());
    assert!(
        pdf_v == pdf_p,
        "the PDF of Gabel A differs from the plain course's"
    );
}

#[test]
fn plain_courses_render_the_same_through_the_variation_loader() {
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut projects: Vec<PathBuf> = std::fs::read_dir(&examples)
        .unwrap()
        .map(|e| e.unwrap().path().join(FILE_NAME))
        .filter(|p| p.is_file())
        .collect();
    projects.sort();
    let mut sheets = 0;
    for path in projects {
        let lp = project::load(&path).unwrap();
        let Some(rel) = lp.project.sources.courses.clone() else {
            continue;
        };
        let file = lp.resolve(&rel);
        if file.extension().and_then(|e| e.to_str()) != Some("ppen") {
            continue;
        }
        let map = read_map_file(&lp.map_path()).unwrap();
        let new = load_courses(&lp, &map).unwrap().unwrap();
        assert!(new.variations.is_empty(), "{}", path.display());
        // The path before course variations: read, fit, nothing chosen or expanded.
        let raw = read_ppen(&std::fs::read(&file).unwrap()).unwrap();
        let s = &lp.project.sources;
        let options = FitOptions {
            y_axis: s.course_y_axis,
            check_georef: s.course_georef_check,
        };
        let fitted = fit(raw, &map, &options).unwrap();
        let old = LoadedCourses {
            notes: fitted.event.notes.clone(),
            event: fitted.event,
            fit_notes: fitted.notes,
            stale: new.stale.clone(),
            white_outs: new.white_outs.clone(),
            mask_notes: new.mask_notes.clone(),
            variations: Vec::new(),
            variation_notes: Vec::new(),
            split: Vec::new(),
            part_notes: Vec::new(),
            looks: new.looks.clone(),
            appearance: new.appearance.clone(),
            appearance_notes: new.appearance_notes.clone(),
            descriptions: new.descriptions.clone(),
        };
        // Equal loaded courses draw equal sheets; one sheet per project shows it in PDF bytes, and every PDF of
        // the examples is compared in a release build before a merge (the debug build takes seconds per sheet).
        assert_eq!(old, new, "{}", path.display());
        let logos = LogoCache::new();
        for (o, n) in old.event.courses.iter().zip(&new.event.courses).take(1) {
            let (old_pdf, _, _) = course_sheet_pdf(&lp, &map, &old, o, &logos).unwrap();
            let (new_pdf, _, _) = course_sheet_pdf(&lp, &map, &new, n, &logos).unwrap();
            assert!(old_pdf == new_pdf, "{} {}", path.display(), n.name);
            sheets += 1;
        }
    }
    assert!(sheets > 0, "no example with a .ppen");
}

/// Two layouts (`a4` first) and the rows of `course`: layout `a3-4000`, mask `w`, a fixed description box in
/// the top left corner, and a sheet correction for control 32 (on path A).
fn base_rows(course: &str) -> String {
    format!(
        "[[layouts]]\nid = \"a3-4000\"\npaper = \"A3\"\nprint_scale = 4000\n\
         [[masks]]\nid = \"w\"\npolygons = [[[[-2000, -2000], [2000, -2000], [2000, 2000], [-2000, 2000]], \
         [[-100, -200], [200, -200], [200, 100], [-100, 100]]]]\n\
         [[assignments]]\ncourse = \"{course}\"\nlayout = \"a3-4000\"\nmask = \"w\"\n{choice}\
         [[description_placements]]\ncourse = \"{course}\"\n\
         at = {{ to = \"page\", corner = \"top_left\", offset_mm = [10.0, 10.0] }}\n\
         [[numbers]]\ncontrol = \"32\"\ncourse = \"{course}\"\ndirection = 200.0\ngap_mm = 1.0\n",
        choice = if course == "Gabel" {
            "variations = [\"A\"]\n"
        } else {
            ""
        },
    )
}

#[test]
fn default_layout_note_comes_once_per_variation_course() {
    let (_d, path) = project_with(&fixture_text("luebeck-variations.ppen"), false, "");
    let lp = project::load(&path).unwrap();
    let map = read_map_file(&lp.map_path()).unwrap();
    let request = VariantRequest {
        replace: vec![("Gabel".into(), strings(&["B", "A"]))],
        add: Vec::new(),
    };
    let courses = load_with(&path, &request);
    let logos = LogoCache::new();
    let defaults = |name: &str| -> Vec<String> {
        let (_, report) =
            course_sheet_report(&lp, &map, &courses, event_course(&courses, name), &logos).unwrap();
        report
            .notes
            .iter()
            .filter_map(|n| match n {
                SheetNote::DefaultLayout { course, .. } => Some(course.clone()),
                _ => None,
            })
            .collect()
    };
    // The first variation chosen says it for the course with forks or loops; the others do not repeat it.
    assert_eq!(defaults("Gabel B"), ["Gabel"]);
    assert!(defaults("Gabel A").is_empty());
    assert_eq!(defaults("Kurz"), ["Kurz"]);
}

#[test]
fn variation_sheet_takes_the_base_rows() {
    let (_a, varied) = project_with(
        &described("luebeck-variations.ppen"),
        false,
        &base_rows("Gabel"),
    );
    let (_b, plain) = project_with(
        &described("luebeck-variations-path.ppen"),
        false,
        &base_rows("Gabel A"),
    );
    let (lp_v, map_v, courses_v) = load_all(&varied);
    let (lp_p, map_p, courses_p) = load_all(&plain);
    let logos = LogoCache::new();
    let (layout, report) = course_sheet_report(
        &lp_v,
        &map_v,
        &courses_v,
        event_course(&courses_v, "Gabel A"),
        &logos,
    )
    .unwrap();
    let (layout_p, report_p) = course_sheet_report(
        &lp_p,
        &map_p,
        &courses_p,
        event_course(&courses_p, "Gabel A"),
        &logos,
    )
    .unwrap();
    assert_eq!(layout.id, "a3-4000");
    assert_eq!(layout_p.id, "a3-4000");
    assert_eq!(report.mask_ids, ["w"]);
    let rect = report.description.as_ref().map(|d| d.rect);
    assert!(rect.is_some(), "no description box placed by the row");
    assert_eq!(rect, report_p.description.as_ref().map(|d| d.rect));
    assert_eq!(report.numbers, report_p.numbers);
    assert!(
        !report
            .notes
            .iter()
            .any(|n| matches!(n, SheetNote::DefaultLayout { .. })),
        "{:?}",
        report.notes
    );
    // The correction moved number 32 away from where the course file puts it.
    let lp = project::load(&varied).unwrap();
    let resolved = resolve(
        event_course(&courses_v, "Gabel A"),
        &courses_v.event,
        &lp,
        "a3-4000",
        courses_v.row_key(event_course(&courses_v, "Gabel A")),
        &Default::default(),
    );
    let n32 = resolved.iter().find(|n| n.control == "32").unwrap();
    assert_eq!(n32.level, Level::Sheet);
    assert!((n32.placement.direction - 200.0).abs() < 1e-9);
}

#[test]
fn a_base_correction_with_base_seen_is_unchanged_for_its_variations() {
    let rows = format!("{}{}", row("Gabel", &["A"]), correction("Gabel", "32"));
    let (_d, path) = project_with(&fixture_text("luebeck-variations.ppen"), false, &rows);
    let (lp, _map, courses) = load_all(&path);
    let base = resolve(
        event_course(&courses, "Gabel A"),
        &courses.event,
        &lp,
        "a4",
        project::RowKey::whole("Gabel"),
        &Default::default(),
    )
    .into_iter()
    .find(|n| n.control == "32")
    .and_then(|n| n.base)
    .expect("the fixture places number 32");
    let rows = format!(
        "{}{}base_seen = {{ direction = {}, gap_mm = {} }}\n",
        row("Gabel", &["A"]),
        correction("Gabel", "32"),
        base.direction,
        base.gap_mm
    );
    let (_d, path) = project_with(&fixture_text("luebeck-variations.ppen"), false, &rows);
    let loaded = load(&path);
    assert!(
        !loaded
            .stale
            .iter()
            .any(|s| matches!(s, Stale::CorrectionOverridesChangedBase { .. })),
        "{:?}",
        loaded.stale
    );
}

#[test]
fn variation_files_and_title() {
    let (_d, path) = project_with(
        &fixture_text("luebeck-variations.ppen"),
        false,
        &row("Gabel", &["B", "A"]),
    );
    let (lp, map, courses) = load_all(&path);
    let out = Path::new("/out");
    let paths = course_pdf_paths(&courses, out);
    assert!(paths.contains(&out.join("Gabel B.pdf")), "{paths:?}");
    assert!(paths.contains(&out.join("Gabel A.pdf")), "{paths:?}");
    let course = event_course(&courses, "Gabel A");
    let mut values = PlaceholderValues::new(&lp, "a4", 4000, map.georef.scale_denominator);
    values.course = Some(CourseValues::new(
        &course.name,
        None,
        course.climb_m,
        0,
        lp.project.event.lang,
    ));
    assert_eq!(placeholders::fill("{course}", &values).0, "Gabel A");
}

#[test]
fn a_long_course_name_keeps_the_code_in_the_file_name() {
    let long = "G".repeat(200);
    let body = fixture_text("luebeck-variations.ppen")
        .replace("<name>Gabel</name>", &format!("<name>{long}</name>"));
    let (_d, path) = project_with(&body, false, &row(&long, &["A", "B"]));
    let (_lp, _map, courses) = load_all(&path);
    let names: Vec<String> = course_pdf_paths(&courses, Path::new("/out"))
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 3, "{names:?}");
    assert!(names[1].ends_with("G A.pdf"), "{names:?}");
    assert!(names[2].ends_with("G B.pdf"), "{names:?}");
    assert!(names[1].len() <= 150 + ".pdf".len(), "{names:?}");
}

#[test]
fn select_base_name_gives_chosen_variations_in_order() {
    let (_d, path) = project_with(
        &fixture_text("luebeck-variations.ppen"),
        false,
        &row("Gabel", &["B", "A"]),
    );
    let loaded = load(&path);
    let selected = select_courses(&loaded, &strings(&["Gabel"])).unwrap();
    assert_eq!(course_names(&selected), ["Gabel B", "Gabel A"]);
    let selected = select_courses(&loaded, &strings(&["Gabel A", "Gabel", "Kurz"])).unwrap();
    assert_eq!(course_names(&selected), ["Gabel A", "Gabel B", "Kurz"]);
    let all = select_courses(&loaded, &[]).unwrap();
    assert_eq!(course_names(&all), ["Kurz", "Gabel B", "Gabel A"]);
    match select_courses(&loaded, &strings(&["Nope"])) {
        Err(SelectError::Unknown(unknown)) => {
            assert_eq!(unknown.name, "Nope");
            assert_eq!(
                unknown.known,
                ["Kurz", "Gabel B", "Gabel A", "Gabel", "Schleife"]
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn select_unchosen_base_is_nothing_chosen() {
    let (_d, path) = project_with(&fixture_text("luebeck-variations.ppen"), false, "");
    let loaded = load(&path);
    let err = select_courses(&loaded, &strings(&["Kurz", "Schleife"])).unwrap_err();
    assert_eq!(
        err,
        SelectError::NothingChosen {
            course: "Schleife".into(),
            count: 6,
            first_codes: strings(&["ABC", "ACB", "BAC", "BCA", "CAB", "CBA"]),
        }
    );
    assert_eq!(
        err.to_string(),
        "course Schleife has 6 variations and none is chosen"
    );
}

#[test]
fn single_file_pages_follow_the_chosen_order() {
    let (dir, path) = project_with(
        &fixture_text("luebeck-variations.ppen"),
        false,
        &row("Gabel", &["B", "A"]),
    );
    let (lp, map, courses) = load_all(&path);
    let selected = select_courses(&courses, &strings(&["Gabel"])).unwrap();
    let mut pages = Vec::new();
    let file = export_courses_single_file(&lp, &map, &courses, &selected, dir.path(), |c| {
        pages.push((c.page, c.course.name.clone()));
    })
    .unwrap()
    .unwrap();
    assert!(file.is_file());
    assert_eq!(
        pages,
        [(1, "Gabel B".to_string()), (2, "Gabel A".to_string())]
    );
}

#[test]
fn variation_notes_have_their_severity() {
    let unknown = SheetNote::Variation(VariationNote::Unknown {
        course: "Gabel".into(),
        code: "a".into(),
        valid: strings(&["A", "B"]),
    });
    assert!(unknown.is_error() && !unknown.is_info());
    let family = SheetNote::Variation(VariationNote::FamilyUnknown {
        families: vec!["Staffel".into()],
        more: 0,
    });
    assert!(family.is_info() && !family.is_error());
    let unchosen = SheetNote::Variation(VariationNote::Unchosen {
        course: "Schleife".into(),
        count: 6,
        codes: Vec::new(),
    });
    assert!(!unchosen.is_info() && !unchosen.is_error());
    // Other sheet notes are no errors.
    assert!(!SheetNote::LargerThanA3.is_error());
}

#[test]
fn course_event_notes_carry_the_variation_notes() {
    let (_d, path) = project_with(&fixture_text("luebeck-variations.ppen"), false, "");
    let loaded = load(&path);
    let notes = course_event_notes(&loaded);
    assert!(
        notes.contains(&SheetNote::Variation(VariationNote::Unchosen {
            course: "Schleife".into(),
            count: 6,
            codes: strings(&["ABC", "ACB", "BAC", "BCA", "CAB", "CBA"]),
        })),
        "{notes:?}"
    );
}

/// The text lines of a branch print on the variation that runs through it, and nowhere else.
#[test]
fn a_variation_shows_the_description_lines_of_its_own_branch() {
    let from = "<next course-control=\"17\" />\n    <number-location x=\"3\" y=\"2\" />";
    let body = fixture_text("luebeck-variations.ppen");
    assert!(body.contains(from));
    let body = body.replacen(
        from,
        &format!(
            "{from}\n    <description-text-line location=\"before\">Nur Zweig eins</description-text-line>"
        ),
        1,
    );
    let (_dir, path) = project_with(
        &body,
        false,
        "[[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\nvariations = [\"A\", \"B\"]\n",
    );
    let courses = load(&path);
    // The control of each stop that has a line of its visit.
    let lines = |name: &str| -> Vec<&str> {
        let course = courses
            .event
            .courses
            .iter()
            .find(|c| c.name == name)
            .unwrap();
        (0..course.stops.len())
            .filter(|&i| courses.descriptions.visit(course, i).is_some())
            .map(|i| course.stops[i].control.as_str())
            .collect()
    };
    let third = &courses.event.controls[2].code;
    assert_eq!(lines("Gabel A"), [third]);
    assert!(lines("Gabel B").is_empty());
    // The same control on another course has no line.
    assert!(lines("Kurz").is_empty());
}

/// The texts of the course overprint on the sheet of `name`, and the placeholder notes as `problem: names`.
fn purple_pen_texts(path: &Path, name: &str) -> (Vec<String>, Vec<String>) {
    let lp = project::load(path).unwrap();
    let map = read_map_file(&lp.map_path()).unwrap();
    let courses = load_courses(&lp, &map).unwrap().unwrap();
    let (page, report) = render_course_sheet(
        &lp,
        &map,
        &courses,
        event_course(&courses, name),
        &lp.project.layouts[0],
        &LogoCache::new(),
    )
    .unwrap();
    let shapes = page.overprint.upper.iter();
    let texts = shapes
        .filter_map(|s| match s {
            Shape::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    let notes = report
        .notes
        .iter()
        .filter_map(|n| match n {
            SheetNote::CourseTextPlaceholder {
                course,
                problem,
                names,
            } => {
                assert_eq!(course, name);
                Some(format!("{problem:?}: {}", names.join(" ")))
            }
            _ => None,
        })
        .collect();
    (texts, notes)
}

#[test]
fn placeholders_of_purple_pen_texts_are_filled_per_sheet() {
    let text = "$(EventTitle)|$(CourseName)|$(Variation)|$(CourseLength) km|$(CourseClimb) m|$(ClassList)|\
                $(PrintScale)|$(FileName)|$(MapFileName)|$(CoursePart)|$(RelayTeam)|$(Foo)|";
    let body = fixture_text("luebeck-variations.ppen")
        .replace(
            "<title>Luebeck Variations</title>",
            "<title>Stadt|OL</title>",
        )
        .replace(
            "<name>Kurz</name>",
            "<name>Kurz</name>\n    <secondary-title>D21|H21</secondary-title>",
        )
        .replace(
            "</course-scribe-event>",
            &format!(
                "  <special-object id=\"1\" kind=\"text\">\n    <text>{text}</text>\n    \
                 <location x=\"10\" y=\"-10\" />\n    <location x=\"60\" y=\"-20\" />\n    \
                 <courses all=\"true\" />\n  </special-object>\n</course-scribe-event>"
            ),
        );
    let rows = format!("print_scale = 3000\n{}", row("Gabel", &["A", "B"]));
    let (_d, path) = project_with(&body, false, &rows);
    let sheet = |name: &str| {
        let (texts, notes) = purple_pen_texts(&path, name);
        let text = texts.into_iter().find(|t| t.contains("Stadt")).unwrap();
        let cells: Vec<String> = text.split('|').map(str::to_string).collect();
        (cells, notes)
    };
    for code in ["A", "B"] {
        let (cells, notes) = sheet(&format!("Gabel {code}"));
        assert_eq!(cells[..3], ["Stadt OL", "Gabel", code]);
        assert!(
            cells[3].contains(',') && cells[3].ends_with(" km"),
            "{cells:?}"
        );
        assert_eq!(
            cells[4..],
            [
                " m", "", "1:3000", "c.ppen", "m.omap", "", "--", "$(Foo)", ""
            ]
        );
        assert_eq!(
            notes,
            [
                "Unknown: $(Foo)",
                "NoValue: $(CourseClimb) $(ClassList)",
                "Relay: $(RelayTeam)"
            ]
        );
    }
    let (cells, notes) = sheet("Kurz");
    assert_eq!(cells[..3], ["Stadt OL", "Kurz", ""]);
    assert_eq!(cells[5], "D21 H21");
    assert_eq!(notes[1], "NoValue: $(CourseClimb)");
}

#[test]
fn a_part_of_a_variation_takes_the_rows_of_the_variation_course() {
    let part_row = "[[assignments]]\ncourse = \"Gabel\"\npart = 2\nlayout = \"a4\"\n";
    let (_d, path) = project_with(
        &fixture_text("luebeck-variations.ppen"),
        false,
        &format!("{part_row}{}", row("Gabel", &["A"])),
    );
    let loaded = load(&path);
    // The row of the part stands first and says nothing about variations.
    assert_eq!(chosen(&loaded, "Gabel"), strings(&["A"]));
    let whole = event_course(&loaded, "Gabel A");
    let part = Course {
        name: "Gabel A-2".into(),
        part: Some(CoursePart {
            course: whole.name.clone(),
            number: 2,
            count: 2,
            first_stop: 0,
            controls: whole.stops.len(),
            ends_at_exchange: false,
            ends_with_flip: false,
            finish: None,
        }),
        ..whole.clone()
    };
    let key = loaded.row_key(&part);
    assert_eq!((key.course, key.part), ("Gabel", Some(2)));
}
