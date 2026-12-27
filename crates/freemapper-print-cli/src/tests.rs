// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tests of the command line and its messages.

use std::path::{Path, PathBuf};

use clap::FromArgMatches;
use freemapper_print::course::fit::{SkipReason, YAxis};
use freemapper_print::course::{CourseNote, FitNote};
use freemapper_print::courses::{CorrectionScope, MaskNote, SheetRows, Stale, StopName};
use freemapper_print::numbers::{Conflict, NumberConflict};
use freemapper_print::print::{Paper, PrintReport};
use freemapper_print::scale::MapKind;
use freemapper_print::sheet::{
    FooterContent, LogoSimplification, LogoSkipReason, MaskedObject, MissingItem, NoBoxReason,
    PlaceholderProblem, SheetNote,
};
use freemapper_print::variations::{SelectionError, VariationNote};

use crate::args::{Cli, OrientationArg, PaperArg, localised_command};
use crate::commands::sheets::{check_document, export_document, report_lines};
use crate::notes::{appearance_note_line, print_notes, sheet_note_line, variation_note_line};
use crate::text::{Lang, Texts};
use crate::words::{paper_name, printable};
use crate::{ops, owns_stdout, text};

#[test]
fn json_commands_own_stdout() {
    let texts = Texts::new(&text::available()[0]);
    let parse = |args: &[&str]| {
        let m = localised_command(&texts).get_matches_from(args.iter().copied());
        Cli::from_arg_matches(&m).unwrap()
    };
    for (args, owns) in [
        (&["freemapper-print", "check", "p", "--json"][..], true),
        (&["freemapper-print", "export", "p", "--json"][..], true),
        (&["freemapper-print", "check", "p"][..], false),
        (&["freemapper-print", "export", "p"][..], false),
        (
            &["freemapper-print", "init", "p", "--map", "m.omap"][..],
            false,
        ),
    ] {
        assert_eq!(owns_stdout(&parse(args).command), owns, "{args:?}");
    }
}

/// The command line passes no limit: 250 notes stay 250 (the MCP server would cut at 200).
#[test]
fn json_documents_are_not_cut_at_200() {
    let texts = Texts::new(&text::available()[0]);
    let notices = || -> Vec<ops::note::Notice> {
        (0..250)
            .map(|_| {
                ops::note::Notice::sheet(
                    None,
                    SheetNote::DescriptionOmitted {
                        course: "A".to_string(),
                    },
                )
            })
            .collect()
    };
    let checked = ops::check::CheckResult {
        map_scale: 15000,
        map_file: Vec::new(),
        course_file: Some(notices()),
        courses: Vec::new(),
        layouts: Vec::new(),
        variations: Vec::new(),
    };
    let doc = serde_json::to_value(check_document(&texts, &checked)).unwrap();
    assert_eq!(doc["course_file"].as_array().unwrap().len(), 250);
    assert!(doc.get("more").is_none(), "{doc}");
    let exported = ops::export::ExportResult {
        mode: ops::export::ExportMode::Courses,
        out_dir: PathBuf::from("out"),
        map_file: Vec::new(),
        course_file: Some(notices()),
        pages: Vec::new(),
        files: Vec::new(),
    };
    let doc = serde_json::to_value(export_document(&texts, &exported)).unwrap();
    assert_eq!(doc["notes"].as_array().unwrap().len(), 250);
    assert!(doc.get("more").is_none(), "{doc}");
}

#[test]
fn description_notes_render_with_their_values() {
    let c = || "Kurz".to_string();
    let notes = [
        SheetNote::DescriptionBelowStandard {
            course: c(),
            cell_mm: 4.5,
        },
        SheetNote::DescriptionBelowMinimum {
            course: c(),
            cell_mm: 4.5,
            min_mm: 5.5,
        },
        SheetNote::DescriptionOmitted { course: c() },
        SheetNote::DescriptionOnBackPage { course: c() },
        SheetNote::DescriptionCoversElement {
            course: c(),
            id: "logo1".to_string(),
        },
        SheetNote::DescriptionCoversNumber {
            course: c(),
            controls: vec!["31".to_string(), "47".to_string()],
            back_taken: false,
        },
    ];
    let want: [&[&str]; 6] = [
        &["4#5"],
        &["4#5", "5#5"],
        &[],
        &[],
        &["logo1", "Element"],
        &["31, 47", "back"],
    ];
    for lang in text::available() {
        let texts = Texts::new(&lang);
        let de = lang.code().as_str() == "de";
        for (note, parts) in notes.iter().zip(want) {
            let line = sheet_note_line(&texts, note);
            assert!(line.contains("Kurz"), "{line}");
            assert!(!line.contains("note-description"), "{line}");
            for part in parts {
                let part = if part.contains('#') {
                    part.replace('#', if de { "," } else { "." })
                } else if *part == "Element" && !de {
                    "element".to_string()
                } else {
                    part.to_string()
                };
                assert!(line.contains(&part), "{line} lacks {part}");
            }
        }
        let covers = sheet_note_line(&texts, &notes[4]);
        let move_hint = if de {
            "Verschieben Sie die Beschreibung oder das Element."
        } else {
            "Move the description or the element."
        };
        assert!(covers.contains(move_hint), "{covers}");
        // Each id maps to its own message: the texts differ from each other.
        let lines: std::collections::HashSet<_> =
            notes.iter().map(|n| sheet_note_line(&texts, n)).collect();
        assert_eq!(lines.len(), 6);
    }
}

#[test]
fn every_din_paper_has_its_name_and_its_switch() {
    let switches = [
        PaperArg::A6,
        PaperArg::A5,
        PaperArg::A4,
        PaperArg::A3,
        PaperArg::A2,
    ];
    let names = switches.map(|s| paper_name(Paper::from(s)));
    assert_eq!(names, ["A6", "A5", "A4", "A3", "A2"]);
}

fn report() -> PrintReport {
    PrintReport {
        page_mm: (297.0, 210.0),
        print_scale: 4000,
        geometry_factor: 1.0,
        symbol_factor: 1.0,
        non_standard_scale: false,
        overflow_mm: None,
        orientation_overflow: None,
        skipped_objects: 0,
        unknown_type_objects: 0,
        truncated_objects: 0,
        objects_not_drawn_page_limit: 0,
        dropped_pattern_objects: 0,
        substituted_fonts: vec![],
        missing_glyphs: vec![],
        source_objects: vec![],
    }
}

fn lines(r: &PrintReport, paper: PaperArg) -> Vec<String> {
    report_lines(
        &Texts::new(&Lang::english()),
        r,
        paper,
        OrientationArg::Auto,
        MapKind::Sprint,
        4000,
        Path::new("o.pdf"),
    )
}

#[test]
fn empty_report_has_summary_and_reminder_only() {
    let l = lines(&report(), PaperArg::A4);
    assert_eq!(l.len(), 2, "{l:?}");
    assert!(
        l[0].contains("A4 landscape") && l[0].contains("1:4000"),
        "{l:?}"
    );
    assert!(l[1].contains("actual size"), "{l:?}");
}

#[test]
fn full_report_has_every_note_in_order() {
    let r = PrintReport {
        overflow_mm: Some((12.34, 0.04)),
        skipped_objects: 3,
        truncated_objects: 2,
        substituted_fonts: vec!["Comic Sans".into(), "Papyrus".into()],
        missing_glyphs: vec!['Ж', '猫'],
        source_objects: vec![],
        ..report()
    };
    let l = lines(&r, PaperArg::A4);
    assert_eq!(l.len(), 7, "{l:?}");
    assert!(
        l[1].contains("does not fit") && l[1].contains("12.3 mm too wide"),
        "{l:?}"
    );
    assert!(
        l[1].contains("0.1 mm too tall") && l[1].contains("A3"),
        "{l:?}"
    );
    assert!(l[2].contains("3 objects are not drawn"), "{l:?}");
    assert!(
        l[3].contains("2 objects were simplified or cut short"),
        "{l:?}"
    );
    assert!(l[4].contains("Comic Sans, Papyrus"), "{l:?}");
    assert!(l[5].contains("no glyph") && l[5].contains("Ж 猫"), "{l:?}");
    assert!(l[6].contains("actual size"), "{l:?}");
}

#[test]
fn limit_notes_name_their_cause() {
    let r = PrintReport {
        unknown_type_objects: 2,
        objects_not_drawn_page_limit: 17,
        dropped_pattern_objects: 1,
        ..report()
    };
    let l = lines(&r, PaperArg::A4);
    assert_eq!(l.len(), 5, "{l:?}");
    assert!(l[1].contains("2 objects are not drawn") && l[1].contains("object type"));
    assert!(l[2].contains("17 objects are not drawn") && l[2].contains("drawing limit"));
    assert!(
        l[3].contains("1 object is drawn without an area pattern"),
        "{l:?}"
    );
}

#[test]
fn every_sheet_note_has_a_text_with_its_fields() {
    let s = |v: &str| v.to_string();
    let mut notes: Vec<(SheetNote, Vec<&str>)> = vec![
        (
            SheetNote::ElementOutsidePage { id: s("logo1") },
            vec!["logo1"],
        ),
        (
            SheetNote::FooterOutsidePage {
                content: FooterContent::Credit,
            },
            vec![],
        ),
        (
            SheetNote::ElementOverlapsMap { id: s("logo1") },
            vec!["logo1"],
        ),
        (
            SheetNote::FooterOverlapsMap {
                content: FooterContent::CopyrightAndCredit,
            },
            vec!["margin_mm"],
        ),
        (SheetNote::LargerThanA3, vec!["A3"]),
        (
            SheetNote::MissingScaleOrContour {
                layout: s("L1"),
                missing: vec![
                    MissingItem::PrintScaleText,
                    MissingItem::ContourText,
                    MissingItem::ContourValue,
                ],
            },
            vec![
                "L1",
                "{print_scale}",
                "{contour_interval}",
                "map.contour_interval_m",
            ],
        ),
        (SheetNote::NorthLinesAdded { count: 7 }, vec!["7"]),
        (
            SheetNote::MapCropped {
                overflow_mm: (0.0, 14.0),
            },
            vec!["14", "map_frame.crop"],
        ),
        (
            SheetNote::NorthLinesWithoutSymbol { count: 3 },
            vec!["3", "601"],
        ),
        (
            SheetNote::CopyrightTruncated {
                layout: s("L1"),
                total: 9,
                shown: 5,
            },
            vec!["L1", "9", "5"],
        ),
        (
            SheetNote::LogoSkipped {
                id: s("logo1"),
                file: Some(PathBuf::from("logos/x.png")),
                reason: LogoSkipReason::Undecodable {
                    error: s("broken file"),
                },
            },
            vec!["logo1", "logos/x.png", "broken file"],
        ),
        (
            SheetNote::LogoSimplified {
                id: s("logo1"),
                reason: LogoSimplification::ClipPath,
            },
            vec!["logo1"],
        ),
        (
            SheetNote::UnknownPlaceholder {
                id: s("t1"),
                name: s("curse"),
            },
            vec!["t1", "{curse}"],
        ),
        (
            SheetNote::CourseTextPlaceholder {
                course: s("Kurz"),
                problem: PlaceholderProblem::Unknown,
                names: vec![s("$(Foo)"), s("$(Bar)")],
            },
            vec!["Kurz", "$(Foo), $(Bar)"],
        ),
        (
            SheetNote::CourseTextPlaceholder {
                course: s("Kurz"),
                problem: PlaceholderProblem::NoValue,
                names: vec![s("$(CourseClimb)")],
            },
            vec!["Kurz", "$(CourseClimb)"],
        ),
        (
            SheetNote::CourseTextPlaceholder {
                course: s("Kurz"),
                problem: PlaceholderProblem::Relay,
                names: vec![s("$(RelayTeam)"), s("$(RelayLeg)")],
            },
            vec!["Kurz", "$(RelayTeam), $(RelayLeg)"],
        ),
        (
            SheetNote::UnknownPart {
                layout: s("L1"),
                name: s("courses"),
            },
            vec!["L1", "courses"],
        ),
        (
            SheetNote::CreditLineMoved { id: s("credit") },
            vec!["credit"],
        ),
        (
            SheetNote::CopyrightLineCut {
                line: s("© Someone, a very long line"),
            },
            vec!["© Someone, a very long line"],
        ),
        (
            SheetNote::FooterCoversElement {
                id: s("bar1"),
                content: FooterContent::Copyright,
            },
            vec!["bar1"],
        ),
        (
            SheetNote::MissingScaleCheckBar { layout: s("L1") },
            vec!["L1", "scale_check_bar"],
        ),
        (
            SheetNote::CourseOutsideFrame {
                course: s("D/H 12"),
                controls: vec![s("31"), s("47")],
            },
            vec!["D/H 12", "31, 47", "map_frame.centre_map_mm"],
        ),
        (
            SheetNote::DefaultLayout {
                course: s("Kurz"),
                layout: s("a4"),
            },
            vec!["Kurz", "a4"],
        ),
        (
            SheetNote::NoDescriptionBox {
                course: s("Kurz"),
                reason: NoBoxReason::IofXml,
            },
            vec!["Kurz", "IOF"],
        ),
        (
            SheetNote::NoDescriptionBox {
                course: s("Kurz"),
                reason: NoBoxReason::NoElement,
            },
            vec!["Kurz", "control_descriptions"],
        ),
        (
            SheetNote::NoDescriptionBox {
                course: s("Kurz"),
                reason: NoBoxReason::OutsidePage,
            },
            vec!["Kurz", "cell_mm"],
        ),
        (
            SheetNote::NoDescriptionBox {
                course: s("Kurz"),
                reason: NoBoxReason::NoDescriptions,
            },
            vec!["Kurz", "Purple Pen"],
        ),
        (
            SheetNote::ElementCoversCourse {
                element: s("descriptions"),
                controls: vec![s("S1"), s("31")],
            },
            vec!["descriptions", "S1, 31"],
        ),
        (
            SheetNote::UnknownDescriptionSymbol {
                course: s("Kurz"),
                id: s("99.9"),
            },
            vec!["Kurz", "99.9"],
        ),
        (SheetNote::OverprintCut { course: s("Kurz") }, vec!["Kurz"]),
        (
            SheetNote::MasksCapped {
                course: s("Kurz"),
                applied: 1000,
                total: 2345,
            },
            vec!["Kurz", "1000", "2345"],
        ),
        (
            SheetNote::ControlInMaskedArea {
                course: s("Kurz"),
                controls: vec![
                    StopName::Start(s("S1")),
                    StopName::Control(s("31")),
                    StopName::Control(s("32")),
                    StopName::Finish(s("F1")),
                ],
            },
            vec!["Kurz", "31", "32"],
        ),
        (
            SheetNote::ControlInMaskedArea {
                course: s("Kurz"),
                controls: vec![StopName::Control(s("32"))],
            },
            vec!["Kurz", "32"],
        ),
        (
            SheetNote::MaskCoversNothing {
                course: s("Kurz"),
                mask: s("fenster"),
            },
            vec!["Kurz", "fenster"],
        ),
        (
            SheetNote::WhiteOutsCoverNothing {
                course: s("Kurz"),
                ids: vec![s("whiteout-1"), s("whiteout-3")],
            },
            vec!["Kurz", "whiteout-1", "whiteout-3"],
        ),
        (
            SheetNote::WhiteOutsCoverNothing {
                course: s("Kurz"),
                ids: (1..=12).map(|i| format!("whiteout-{i}")).collect(),
            },
            vec!["Kurz", "whiteout-10", "12", "2"],
        ),
        (
            SheetNote::ElementCoversWindow {
                course: s("Kurz"),
                element: s("descriptions"),
                mask: s("fenster"),
            },
            vec!["Kurz", "descriptions", "fenster"],
        ),
        (
            SheetNote::MaskLeavesNoWindow {
                course: s("Kurz"),
                mask: s("fenster"),
            },
            vec!["Kurz", "fenster"],
        ),
        (
            SheetNote::MaskCheckLimited { course: s("Kurz") },
            vec!["Kurz"],
        ),
        (
            SheetNote::Mask(MaskNote::MaskUnused { id: s("spare") }),
            vec!["spare", "[[masks]]"],
        ),
        (
            SheetNote::Mask(MaskNote::WhiteOutByNumber {
                course: s("Kurz"),
                id: s("whiteout-2"),
                centre: [-12.25, 40.0],
                stand_in: false,
            }),
            vec!["Kurz", "whiteout-2", "-12", "40", "Purple Pen"],
        ),
        (
            SheetNote::Mask(MaskNote::WhiteOutByNumber {
                course: s("Kurz"),
                id: s("whiteout-2"),
                centre: [-12.25, 40.0],
                stand_in: true,
            }),
            vec!["Kurz", "whiteout-2", "[[masks]]", "-12", "40", "Purple Pen"],
        ),
        (
            SheetNote::MapCroppedToCourse {
                overflow_mm: (12.0, 0.0),
            },
            vec!["12"],
        ),
        (
            SheetNote::CoursePlaceholderNotFilled {
                element: s("t2"),
                name: s("length_km"),
            },
            vec!["t2", "{length_km}"],
        ),
        (
            SheetNote::CourseValueUnknown {
                course: s("Kurz"),
                id: s("t1"),
                name: s("climb_m"),
            },
            vec!["Kurz", "t1", "{climb_m}"],
        ),
        (
            SheetNote::Course(CourseNote::UnknownElement(s("Gizmo"))),
            vec!["Gizmo"],
        ),
        (
            SheetNote::Course(CourseNote::Forked {
                family: s("Staffel"),
                variants: vec![s("A1"), s("A2")],
            }),
            vec!["Staffel", "A1", "A2"],
        ),
        (
            SheetNote::Course(CourseNote::AlternativeControls(s("Lang"))),
            vec!["Lang"],
        ),
        (SheetNote::Course(CourseNote::NotesTruncated), vec![]),
        (SheetNote::Course(CourseNote::WhiteOutLaterInM4), vec![]),
        (SheetNote::Course(CourseNote::NoDescriptions), vec![]),
        (
            SheetNote::Course(CourseNote::MapIssueAsStart(s("ISSUE1"))),
            vec!["ISSUE1"],
        ),
        (
            SheetNote::Course(CourseNote::Variations(s("Schleife"))),
            vec!["Schleife"],
        ),
        (SheetNote::Fit(FitNote::YUpDetected), vec![]),
        (
            SheetNote::Fit(FitNote::OrientationAssumed),
            vec!["course_y_axis", "[sources]"],
        ),
        (
            SheetNote::Fit(FitNote::AxisAgainstFormat {
                set: YAxis::Down,
                format: YAxis::Up,
            }),
            vec!["course_y_axis = \"down\"", "Purple Pen"],
        ),
        (SheetNote::Fit(FitNote::ScaleUnchecked), vec![]),
        (
            SheetNote::Fit(FitNote::GeorefChecked {
                controls: 4,
                metres: 3.25,
            }),
            vec!["4", "3"],
        ),
        (
            SheetNote::Fit(FitNote::GeorefSkipped(SkipReason::NotGeoreferenced)),
            vec![],
        ),
        (
            SheetNote::Fit(FitNote::GeorefSkipped(SkipReason::UnsupportedCrs(s(
                "EPSG:31467",
            )))),
            vec!["EPSG:31467", "UTM"],
        ),
        (
            SheetNote::Fit(FitNote::GeorefSkipped(SkipReason::NoLatLng)),
            vec![],
        ),
        (
            SheetNote::Fit(FitNote::GeorefSkipped(SkipReason::CheckOff)),
            vec![],
        ),
        (
            SheetNote::Fit(FitNote::GeorefCheckOff),
            vec!["course_georef_check"],
        ),
        (
            SheetNote::Fit(FitNote::PlacedByGeoref(vec![s("33")])),
            vec!["33"],
        ),
        (
            SheetNote::Stale(Stale::Assignment { course: s("Alt") }),
            vec!["Alt"],
        ),
        (
            SheetNote::Stale(Stale::Correction {
                control: s("47"),
                scope: CorrectionScope::Layout(s("a3")),
            }),
            vec!["47", "a3"],
        ),
        (
            SheetNote::Stale(Stale::Correction {
                control: s("48"),
                scope: CorrectionScope::Course(s("Kurz")),
            }),
            vec!["48", "Kurz"],
        ),
        (
            SheetNote::Stale(Stale::CorrectionOverridesChangedBase { control: s("49") }),
            vec!["49"],
        ),
        (
            SheetNote::Stale(Stale::Mask {
                course: s("Kurz"),
                mask: s("whiteout-9"),
            }),
            vec!["Kurz", "whiteout-9"],
        ),
        (
            SheetNote::Stale(Stale::VariationRow {
                table: freemapper_print::courses::RowTable::Assignment,
                course: s("Gabel A"),
                base: s("Gabel"),
            }),
            vec!["Gabel A", "[[assignments]]"],
        ),
        (
            SheetNote::Stale(Stale::VariationRow {
                table: freemapper_print::courses::RowTable::Correction,
                course: s("Gabel B"),
                base: s("Gabel"),
            }),
            vec!["Gabel B", "[[numbers]]"],
        ),
        (
            SheetNote::Stale(Stale::VariationRow {
                table: freemapper_print::courses::RowTable::DescriptionPlacement,
                course: s("Gabel C"),
                base: s("Gabel"),
            }),
            vec!["Gabel C", "[[description_placements]]"],
        ),
        (
            SheetNote::Stale(Stale::VariationsOnPlainCourse { course: s("Kurz") }),
            vec!["Kurz", "variations"],
        ),
        (
            SheetNote::NumberConflict(NumberConflict {
                course: s("Kurz"),
                rows: rows("Kurz", None, true),
                control: s("31"),
                conflicts: vec![
                    Conflict::Symbol(s("32")),
                    Conflict::Leg(s("S1"), s("31")),
                    Conflict::Number(s("33")),
                    Conflict::Element(s("title")),
                    Conflict::OutsideFrame,
                    Conflict::MapSymbol {
                        line: false,
                        code: s("204"),
                        count: 2,
                    },
                    Conflict::MapSymbol {
                        line: true,
                        code: s("506"),
                        count: 1,
                    },
                ],
                proposal: freemapper_print::course::NumberPlacement {
                    direction: 112.5,
                    gap_mm: 0.8,
                },
                free: true,
                searched: true,
            }),
            vec![
                "Kurz", "31", "32", "S1", "33", "title", "112", "5°", "0", "8 mm", "2 ", "204",
                "506",
            ],
        ),
        (
            SheetNote::NumberConflict(NumberConflict {
                course: s("Kurz"),
                rows: rows("Kurz", None, true),
                control: s("32"),
                conflicts: vec![Conflict::MapSymbol {
                    line: true,
                    code: s("501.1"),
                    count: 3,
                }],
                proposal: freemapper_print::course::NumberPlacement {
                    direction: 45.0,
                    gap_mm: 0.5,
                },
                free: false,
                searched: true,
            }),
            vec!["Kurz", "32", "501", "3 ", "45°"],
        ),
        (
            SheetNote::NumberConflict(NumberConflict {
                course: s("Kurz"),
                rows: rows("Kurz", None, true),
                control: s("33"),
                conflicts: vec![Conflict::Symbol(s("31"))],
                proposal: freemapper_print::course::NumberPlacement {
                    direction: 45.0,
                    gap_mm: 0.5,
                },
                free: false,
                searched: false,
            }),
            vec!["Kurz", "33"],
        ),
        (
            SheetNote::NumberSearchLimited { course: s("Kurz") },
            vec!["Kurz"],
        ),
        (
            SheetNote::NumberGapOutOfRange {
                course: s("Kurz"),
                control: s("31"),
                gap_mm: 0.25,
                min: 0.5,
                max: 5.0,
            },
            vec!["Kurz", "31", "25 mm", "5 mm"],
        ),
    ];
    // Each kind of masked object, once and several times.
    for kind in [
        MaskedObject::MarkedRoute,
        MaskedObject::CrossingPoint,
        MaskedObject::ForbiddenRoute,
        MaskedObject::Boundary,
        MaskedObject::OutOfBoundsArea,
        MaskedObject::DangerousArea,
        MaskedObject::Text,
    ] {
        for count in [1, 7] {
            let fields = if count == 1 {
                vec!["Kurz"]
            } else {
                vec!["Kurz", "7 "]
            };
            notes.push((
                SheetNote::OverprintInMaskedArea {
                    course: s("Kurz"),
                    kind,
                    count,
                },
                fields,
            ));
        }
    }
    for lang in text::available() {
        let texts = Texts::new(&lang);
        let mut seen = std::collections::HashSet::new();
        let (info, note_word) = match lang.code().as_str() {
            "de" => ("Zur Information: ", "Hinweis: "),
            _ => ("Info: ", "Note: "),
        };
        for (note, fields) in &notes {
            let line = sheet_note_line(&texts, note);
            // Notes that do not count toward the exit code say so in their prefix.
            let prefix = if note.is_info() { info } else { note_word };
            assert!(line.starts_with(prefix), "{line}");
            assert!(!line.starts_with("note-"), "{line}");
            assert!(seen.insert(line.clone()), "two notes share {line}");
            for f in fields {
                assert!(line.contains(f), "{}: {f} missing in {line}", lang.code());
            }
        }
    }
}

/// Every note about the variations has its own text in each language, with what it names, and the prefix of
/// its weight: an error stops the export.
#[test]
fn every_variation_note_has_its_own_text() {
    use freemapper_print::course::{Shape, VariationError as V};
    let s = |t: &str| t.to_string();
    let mut notes: Vec<(VariationNote, Vec<&str>)> = vec![
        (
            VariationNote::Unchosen {
                course: s("Schleife"),
                count: 6,
                codes: vec![s("ABC"), s("ACB")],
            },
            vec![
                "Schleife",
                "6 ",
                "ABC, ACB",
                "--variant",
                "variations",
                "[sources] assignments",
            ],
        ),
        (
            VariationNote::Unchosen {
                course: s("Acht"),
                count: 40320,
                codes: Vec::new(),
            },
            vec!["Acht", "40320", "--variant"],
        ),
        (
            VariationNote::Unchosen {
                course: s("Riesig"),
                count: u64::MAX,
                codes: Vec::new(),
            },
            vec!["Riesig", "18"],
        ),
        (
            VariationNote::Unknown {
                course: s("Gabel"),
                code: s("abc"),
                valid: vec![s("A"), s("B")],
            },
            vec!["Gabel", "abc", "A, B"],
        ),
        (
            VariationNote::TooMany {
                course: s("Gabel"),
                chosen: 501,
                max: 500,
            },
            vec!["Gabel", "501", "500"],
        ),
        (
            VariationNote::AssignmentsUnmatched {
                course: s("Gabel"),
                codes: vec![s("C"), s("D")],
            },
            vec!["Gabel C", "Gabel D"],
        ),
        (
            VariationNote::FamilyUnknown {
                families: vec![s("Staffel")],
                more: 0,
            },
            vec!["Staffel"],
        ),
        (
            VariationNote::FamilyUnknown {
                families: vec![s("F1"), s("F2")],
                more: 99_998,
            },
            vec!["F1", "F2", "99998"],
        ),
        (
            VariationNote::TeamRowsUnmatched {
                rows: 3,
                courses: vec![s("Gabel"), s("Unbekannt X")],
            },
            vec!["3", "Gabel", "Unbekannt X"],
        ),
        (
            VariationNote::TeamRowsUnmatched {
                rows: 30,
                courses: vec![s("Gabel")],
            },
            vec!["30", "Gabel"],
        ),
        (
            VariationNote::TooManyInAll {
                chosen: 2001,
                max: 2000,
            },
            vec!["2001", "2000"],
        ),
        (
            VariationNote::NameTaken {
                course: s("Gabel"),
                name: s("Gabel A"),
            },
            vec!["Gabel", "Gabel A", "Purple Pen"],
        ),
        (
            VariationNote::ControlNotVisited {
                course: s("Gabel B"),
                control: s("34"),
            },
            vec!["Gabel B", "34"],
        ),
    ];
    let reasons = [
        V::UnknownKind {
            id: 7,
            value: s("split"),
        },
        V::MissingEnd { id: 7 },
        V::MissingBranches { id: 7 },
        V::BranchesWithoutVariation { id: 7 },
        V::Undefined { id: 7 },
        V::Mismatch { id: 7 },
        V::Unreachable { id: 7 },
        V::UsedTwice { id: 7 },
        V::TooManyBranches,
        V::TooDeep,
        V::Unverified {
            shape: Shape::LoopInLoopBody,
        },
        V::Unverified {
            shape: Shape::TwoForksInLoopBody,
        },
        V::Unverified {
            shape: Shape::SplitInForkInLoopBody,
        },
        V::Unverified {
            shape: Shape::DeepNesting,
        },
        V::Unverified {
            shape: Shape::LoopAtEnd,
        },
        V::Unverified {
            shape: Shape::LoopAtStart,
        },
        V::Score,
        V::Control { id: 7 },
        V::TooManyStops,
        V::TooLarge,
    ];
    for reason in reasons {
        notes.push((
            VariationNote::Unreadable {
                course: s("Wirr"),
                reason,
            },
            vec!["Wirr"],
        ));
    }
    for lang in text::available() {
        let texts = Texts::new(&lang);
        let mut seen = std::collections::HashSet::new();
        let (info, note_word, error) = match lang.code().as_str() {
            "de" => ("Zur Information: ", "Hinweis: ", "Fehler: "),
            _ => ("Info: ", "Note: ", "Error: "),
        };
        for (note, fields) in &notes {
            let line = variation_note_line(&texts, note);
            let prefix = if note.is_info() {
                info
            } else if note.is_error() {
                error
            } else {
                note_word
            };
            assert!(line.starts_with(prefix), "{line}");
            assert!(!line.contains("note-") && !line.contains('{'), "{line}");
            assert!(seen.insert(line.clone()), "two notes share {line}");
            for f in fields {
                assert!(line.contains(f), "{}: {f} missing in {line}", lang.code());
            }
            // The reason is in the language of the texts, not core's English.
            if let (VariationNote::Unreadable { reason, .. }, "de") = (note, lang.code().as_str()) {
                assert!(!line.contains(&reason.to_string()), "{line}");
            }
        }
    }
}

#[test]
fn the_note_about_too_many_parts_names_course_count_and_limits() {
    use freemapper_print::parts::PartNote;
    let note = SheetNote::Part(PartNote::TooMany {
        course: "Viele".into(),
        parts: 51,
    });
    for lang in text::available() {
        let line = sheet_note_line(&Texts::new(&lang), &note);
        let words = match lang.code().as_str() {
            "de" => ["Hinweis: ", "Viele", "51 Teile", "50 Teile", "2000 Teile"],
            _ => ["Note: ", "Viele", "51 parts", "50 parts", "2000 parts"],
        };
        for w in words {
            assert!(line.contains(w), "{w} missing in {line}");
        }
    }
}

fn rows(course: &str, part: Option<u32>, by_name: bool) -> SheetRows {
    SheetRows {
        course: course.into(),
        part,
        by_name,
        taken: !by_name,
        shared: false,
    }
}

/// The rows of the second of two courses named `course`.
fn shared_rows(course: &str, part: Option<u32>) -> SheetRows {
    SheetRows {
        taken: false,
        shared: true,
        ..rows(course, part, false)
    }
}

/// The note about a mask that uncovers `controls` on the sheet of the part `name`, part 2 of course `X`.
fn uncovers(name: &str, controls: Vec<StopName>, own_mask: bool, by_name: bool) -> SheetNote {
    SheetNote::PartMaskUncovers {
        course: name.into(),
        controls,
        remedy: freemapper_print::sheet::PartMaskRemedy {
            rows: rows("X", Some(2), by_name),
            own_mask,
        },
    }
}

#[test]
fn the_note_about_the_mask_of_a_part_gives_the_advice_that_fits() {
    let post = |c: &str| StopName::Control(c.into());
    let line = |lang: &Lang, agent: bool, own_mask, by_name| {
        let texts = if agent {
            Texts::for_agent(lang)
        } else {
            Texts::new(lang)
        };
        sheet_note_line(
            &texts,
            &uncovers("X-2", vec![post("33")], own_mask, by_name),
        )
    };
    for lang in text::available() {
        let de = lang.code().as_str() == "de";
        let head = if de {
            "Hinweis: Auf dem Blatt des Teils „X-2“ lässt die Abdeckung die Karte an einer Stelle sichtbar, die nur \
             andere Teile der Bahn anlaufen: Posten 33. Das kann den Läufern den Verlauf der anderen Teile verraten. "
        } else {
            "Note: on the sheet of part \"X-2\" the mask leaves the map visible at a place that only other parts of \
             the course visit: control 33. This can show runners where the other parts go. "
        };
        let build = if de {
            "Für eine eigene Abdeckung des Teils „X-2“ rufen Sie masks window --course \"X-2\" --assign auf und hängen \
             Sie den Pfad des Projekts an."
        } else {
            "For a mask for part \"X-2\" alone, run masks window --course \"X-2\" --assign and add the path of \
             the project at the end."
        };
        assert_eq!(line(&lang, false, false, true), format!("{head}{build}"));

        for agent in [false, true] {
            for (own_mask, by_name) in [(false, true), (false, false), (true, true), (true, false)]
            {
                let line = line(&lang, agent, own_mask, by_name);
                assert!(line.starts_with(head), "{line}");
                assert!(!line.contains("note-") && !line.contains('{'), "{line}");
                let command = if agent {
                    "masks_window"
                } else {
                    "masks window --course \"X-2\""
                };
                // The name of another course must not go into a command: it would mask that course.
                assert_eq!(line.contains(command), by_name, "{line}");
                assert!(by_name || !line.contains("--course"), "{line}");
                assert!(!agent || !line.contains("--"), "{line}");
                // A new mask cannot be assigned while the row of the part names one.
                let assign = if agent { "assign true" } else { "--assign" };
                assert_eq!(line.contains(assign), by_name && !own_mask, "{line}");
                let new_mask = if de {
                    "ID der neuen Abdeckung"
                } else {
                    "id of the new mask"
                };
                assert_eq!(line.contains(new_mask), by_name && own_mask, "{line}");
                let radius = if agent { "radius_for" } else { "--radius-for" };
                assert_eq!(line.contains(radius), by_name && own_mask, "{line}");
                assert_eq!(
                    line.contains("[[assignments]]") && line.contains("part = 2"),
                    !by_name && !own_mask,
                    "{line}"
                );
            }
        }
    }
}

#[test]
fn the_note_about_the_mask_of_a_part_names_the_start_and_the_finish() {
    let start = || StopName::Start("STA1".into());
    let finish = || StopName::Finish("FIN1".into());
    let post = |c: &str| StopName::Control(c.into());
    let cases = [
        (
            vec![start()],
            "anlaufen: der Start. Das",
            "visit: the start. This",
        ),
        (
            vec![finish()],
            "anlaufen: das Ziel. Das",
            "visit: the finish. This",
        ),
        (
            vec![post("31"), post("32")],
            "anlaufen: die Posten 31 und 32. Das",
            "visit: controls 31 and 32. This",
        ),
        (
            vec![start(), post("33"), finish()],
            "anlaufen: der Start, Posten 33 und das Ziel. Das",
            "visit: the start, control 33 and the finish. This",
        ),
    ];
    for lang in text::available() {
        let texts = Texts::new(&lang);
        let de = lang.code().as_str() == "de";
        for (controls, german, english) in &cases {
            let line = sheet_note_line(&texts, &uncovers("X-2", controls.clone(), false, true));
            assert!(line.contains(if de { *german } else { *english }), "{line}");
            let places = match (de, controls.len()) {
                (true, 1) => "an einer Stelle sichtbar, die",
                (true, _) => "an Stellen sichtbar, die",
                (false, 1) => "at a place that",
                (false, _) => "at places that",
            };
            assert!(line.contains(places), "{line}");
        }
    }
}

#[test]
fn a_number_whose_course_has_a_taken_name_gets_the_row_to_write() {
    let line = |texts: &Texts, part, searched| {
        let conflict = NumberConflict {
            course: "Wechsel-2".into(),
            rows: rows("Wechsel", part, false),
            control: "31".into(),
            conflicts: vec![Conflict::OutsideFrame],
            proposal: freemapper_print::course::NumberPlacement {
                direction: 45.0,
                gap_mm: 1.25,
            },
            free: true,
            searched,
        };
        sheet_note_line(texts, &SheetNote::NumberConflict(conflict))
    };
    for lang in text::available() {
        let de = lang.code().as_str() == "de";
        for texts in [Texts::new(&lang), Texts::for_agent(&lang)] {
            let found = line(&texts, Some(2), true);
            let row = if de {
                "Der Name „Wechsel-2“ meint in Befehlen eine andere Bahn. Um diese Lage zu nutzen, schreiben Sie in die \
                 Projektdatei eine Zeile [[numbers]] mit „Wechsel“ als course, part = 2, „31“ als control, \
                 direction = 45.0 und gap_mm = 1.25. Gibt es diese Zeile schon, ändern Sie sie."
            } else {
                "In commands the name \"Wechsel-2\" means another course. To use that position, write a [[numbers]] row \
                 into the project file with \"Wechsel\" as course, part = 2, \"31\" as control, direction = 45.0 and \
                 gap_mm = 1.25. If the file has such a row already, change it."
            };
            assert!(found.ends_with(row), "{found}");
            let unsearched = line(&texts, Some(2), false);
            assert!(
                unsearched.contains("[[numbers]]") && unsearched.contains("part = 2, "),
                "{unsearched}"
            );
            for text in [found, unsearched, line(&texts, None, true)] {
                let command = ["numbers accept", "numbers_accept", "--course"];
                assert!(!command.iter().any(|c| text.contains(c)), "{text}");
            }
            assert!(!line(&texts, None, true).contains("part ="));
        }
    }
}

/// Two courses with exactly one name share the row, so the notes must not promise a change of one sheet.
#[test]
fn the_row_for_one_of_two_courses_of_one_name_applies_to_both() {
    let number = |name: &str, rows, searched| {
        SheetNote::NumberConflict(NumberConflict {
            course: name.into(),
            rows,
            control: "31".into(),
            conflicts: vec![Conflict::OutsideFrame],
            proposal: freemapper_print::course::NumberPlacement {
                direction: 45.0,
                gap_mm: 1.25,
            },
            free: true,
            searched,
        })
    };
    let mask = |rows, own_mask| SheetNote::PartMaskUncovers {
        course: "Wende-1".into(),
        controls: vec![StopName::Control("33".into())],
        remedy: freemapper_print::sheet::PartMaskRemedy { rows, own_mask },
    };
    let part = || shared_rows("Wende", Some(1));
    let shared = [
        number("Wende", shared_rows("Wende", None), true),
        number("Wende", shared_rows("Wende", None), false),
        number("Wende-1", part(), true),
        number("Wende-1", part(), false),
        mask(part(), false),
        mask(part(), true),
    ];
    let single = || rows("Wende", Some(1), false);
    let alone = [
        number("Wende-1", single(), true),
        number("Wende-1", single(), false),
        mask(single(), false),
        mask(single(), true),
    ];
    // The name printed on the sheet means this sheet, or another course has it besides the two.
    let twin = |by_name| SheetRows {
        shared: true,
        ..rows("Wende", Some(1), by_name)
    };
    let of_both = |by_name| {
        [
            number("Wende-1", twin(by_name), true),
            number("Wende-1", twin(by_name), false),
            mask(twin(by_name), false),
            mask(twin(by_name), true),
        ]
    };
    let reached = |by_name| {
        [
            number("Wende-1", rows("Wende", Some(1), by_name), true),
            number("Wende-1", rows("Wende", Some(1), by_name), false),
            mask(rows("Wende", Some(1), by_name), false),
            mask(rows("Wende", Some(1), by_name), true),
        ]
    };
    for lang in text::available() {
        let both = if lang.code().as_str() == "de" {
            "für alle Bahnen mit dem Namen „Wende“."
        } else {
            "to every course named \"Wende\"."
        };
        let (same, all, other) = if lang.code().as_str() == "de" {
            (
                "Es gibt eine weitere Bahn „Wende“, und Befehle meinen nur diese",
                "gilt für alle Bahnen mit dem Namen „Wende“.",
                "Der Name „Wende-1“ meint in Befehlen eine andere Bahn",
            )
        } else {
            (
                "There is another course \"Wende\", and commands take only that one",
                "applies to every course named \"Wende\".",
                "In commands the name \"Wende-1\" means another course",
            )
        };
        for texts in [Texts::new(&lang), Texts::for_agent(&lang)] {
            for note in &shared {
                let line = sheet_note_line(&texts, note);
                assert!(line.contains(same) && line.ends_with(all), "{line}");
                assert!(!line.contains(other), "{line}");
            }
            for note in &alone {
                let line = sheet_note_line(&texts, note);
                assert!(line.contains(other), "{line}");
                assert!(!line.contains(same) && !line.contains(all), "{line}");
            }
            for by_name in [true, false] {
                for (note, one) in of_both(by_name).iter().zip(&reached(by_name)) {
                    // The same advice as for one course of the name, and what it changes besides.
                    let line = sheet_note_line(&texts, note);
                    let one = sheet_note_line(&texts, one);
                    let more = line.strip_prefix(&one).unwrap_or_else(|| panic!("{line}"));
                    assert!(more.ends_with(both) && !one.contains(both), "{line}");
                    assert_eq!(line.contains(other), !by_name, "{line}");
                    assert!(!line.contains(same), "{line}");
                }
            }
        }
    }
}

/// A course file may be anyone's, and people copy the commands of the notes into a shell.
#[test]
fn a_command_to_copy_never_holds_a_name_a_shell_could_act_on() {
    let lines = |texts: &Texts, name: &str| -> Vec<String> {
        let conflict = SheetNote::NumberConflict(NumberConflict {
            course: name.into(),
            rows: rows("Kurz", None, true),
            control: "31".into(),
            conflicts: vec![Conflict::OutsideFrame],
            proposal: freemapper_print::course::NumberPlacement {
                direction: 45.0,
                gap_mm: 1.0,
            },
            free: true,
            searched: true,
        });
        let unchosen = |codes: Vec<String>| VariationNote::Unchosen {
            course: name.into(),
            count: 2,
            codes,
        };
        let error = crate::errors::op_error(
            texts,
            crate::ops::OpError::NothingChosen {
                course: name.into(),
                count: 2,
                first_codes: vec!["A".into()],
            },
        );
        let part = SelectionError::PartAsVariant {
            course: "Gabel".into(),
            code: "A-1".into(),
            whole: "A".into(),
            name: name.into(),
        };
        let sheet = |name: &str, course: Option<&str>| SelectionError::VariantOnSheet {
            name: name.into(),
            course: course.map(String::from),
        };
        vec![
            crate::errors::selection_error(texts, &part),
            crate::errors::selection_error(texts, &sheet(name, None)),
            sheet_note_line(texts, &uncovers(name, vec![], false, true)),
            sheet_note_line(texts, &uncovers(name, vec![], true, true)),
            sheet_note_line(texts, &conflict),
            variation_note_line(texts, &unchosen(vec!["A".into()])),
            variation_note_line(texts, &unchosen(vec![])),
            error.to_string(),
        ]
    };
    for lang in text::available() {
        let texts = Texts::new(&lang);
        for name in ["Wende-1", "Grüne Bahn 2", "Öl_1.5+", "Łódź"] {
            for line in lines(&texts, name) {
                assert!(line.contains(&format!("--course \"{name}\"")), "{line}");
                assert!(!line.contains("NAME"), "{line}");
            }
        }
        for line in lines(&texts, "-Wende-1") {
            assert!(line.contains("--course=\"-Wende-1"), "{line}");
        }
        // The name to enter for the placeholder begins with a dash.
        for line in lines(&texts, "-A&B") {
            assert!(line.contains("--course=\"NAME"), "{line}");
        }
        for bad in [
            "&", "%", "'", "\"", "$", "`", "\n", "\u{201c}", "\u{201d}", "\u{201e}", "\u{2019}",
            "\\", "!", ";", "|",
        ] {
            let name = format!("A{bad}calc");
            for line in lines(&texts, &name) {
                let (_, option) = line.split_once("--course ").unwrap();
                assert!(option.starts_with("\"NAME\""), "{line}");
                assert!(!line.contains('\n'), "{line}");
                // The text tells which name the placeholder stands for.
                let (_, hint) = line.rsplit_once("NAME ").unwrap();
                assert!(hint.contains(&printable(&name)), "{line}");
            }
        }
        // A control code comes from the course file too.
        let conflict = |control: &str| {
            sheet_note_line(
                &texts,
                &SheetNote::NumberConflict(NumberConflict {
                    course: "A".into(),
                    rows: rows("Kurz", None, true),
                    control: control.into(),
                    conflicts: vec![Conflict::OutsideFrame],
                    proposal: freemapper_print::course::NumberPlacement {
                        direction: 45.0,
                        gap_mm: 1.0,
                    },
                    free: true,
                    searched: true,
                }),
            )
        };
        assert!(conflict("31").contains("--course \"A\" --control 31 "));
        assert!(conflict("3$x").contains("--course \"A\" --control \"CONTROL\" "));
    }
}

#[test]
fn the_notes_about_the_paper_of_parts_have_their_texts() {
    use freemapper_print::parts::PartNote;
    let c = || "Wende".to_string();
    let part = SheetNote::Part;
    let notes = [
        part(PartNote::Parts {
            course: c(),
            settings: c(),
            parts: 3,
            files: vec!["Wende-1.pdf".into(), "Wende-2+3.pdf".into()],
        }),
        part(PartNote::FlipPageDiffers {
            course: c(),
            front: 2,
            back: 3,
        }),
        part(PartNote::FlipThirdSide {
            course: c(),
            part: 3,
        }),
        SheetNote::PartBackTaken { course: c() },
    ];
    let wanted: [&[&str]; 4] = [
        &["3", "Wende-1.pdf, Wende-2+3.pdf", "split = false"],
        &["2", "3"],
        &["3"],
        &["back"],
    ];
    for lang in text::available() {
        let texts = Texts::new(&lang);
        let (info, note_word) = match lang.code().as_str() {
            "de" => ("Zur Information: ", "Hinweis: "),
            _ => ("Info: ", "Note: "),
        };
        for (note, parts) in notes.iter().zip(wanted) {
            let line = sheet_note_line(&texts, note);
            let prefix = if note.is_info() { info } else { note_word };
            assert!(line.starts_with(prefix), "{line}");
            assert!(!line.contains("note-") && !line.contains('{'), "{line}");
            for w in parts.iter().chain(&["Wende"]) {
                assert!(line.contains(w), "{w} missing in {line}");
            }
        }
    }
}

/// Every logo reason, with details that name themselves.
fn all_logo_reasons() -> Vec<LogoSkipReason> {
    use LogoSkipReason::*;
    let detail = |d: &str| d.to_string();
    vec![
        NeedsFileAndWidth,
        NotFound,
        Unreadable {
            error: detail("os-error-text"),
        },
        NotAFile,
        FileTooLarge,
        UnknownFormat,
        TooManyPixels {
            width: 6000,
            height: 5000,
        },
        TooWideOrHigh {
            width: 70000,
            height: 2,
        },
        Undecodable {
            error: detail("decoder-text"),
        },
        DecoderLimit,
        SvgNotUtf8,
        SvgUnreadable {
            error: detail("xml-text"),
        },
        SvgUnsupported {
            what: detail("the element <text>"),
        },
        SvgTooComplex {
            what: detail("more than 20 000 path segments"),
        },
        CannotSize,
        PixelBudget,
        SvgBudget,
    ]
}

#[test]
fn logo_reasons_have_texts_in_every_language() {
    let simplifications = [
        LogoSimplification::Gradient,
        LogoSimplification::Pattern,
        LogoSimplification::Opacity,
        LogoSimplification::Dashes,
        LogoSimplification::Image,
        LogoSimplification::Text,
        LogoSimplification::ClipPath,
    ];
    for lang in text::available() {
        let texts = Texts::new(&lang);
        let mut seen = std::collections::HashSet::new();
        for reason in all_logo_reasons() {
            let note = SheetNote::LogoSkipped {
                id: "logo1".into(),
                file: Some(PathBuf::from("logos/x.svg")),
                reason: reason.clone(),
            };
            let line = sheet_note_line(&texts, &note);
            assert!(!line.contains("logo-reason"), "{line}");
            assert!(seen.insert(line.clone()), "two reasons share {line}");
            if reason != LogoSkipReason::NeedsFileAndWidth {
                assert!(line.contains("logos/x.svg"), "{line}");
            }
            // Details come through as they are.
            for d in [
                "os-error-text",
                "decoder-text",
                "xml-text",
                "<text>",
                "20 000",
            ] {
                if reason.to_string().contains(d) {
                    assert!(line.contains(d), "{d} missing in {line}");
                }
            }
            if lang.code() == "de" {
                // No English remedy reaches a German run.
                for english in ["export the logo", "save it", "not found", "on this sheet"] {
                    assert!(!line.contains(english), "{line}");
                }
            }
        }
        for reason in simplifications {
            let line = sheet_note_line(
                &texts,
                &SheetNote::LogoSimplified {
                    id: "logo1".into(),
                    reason,
                },
            );
            assert!(!line.contains("logo-simplified"), "{line}");
            assert!(seen.insert(line.clone()), "two reasons share {line}");
            if lang.code() == "de" {
                assert!(!line.contains(&reason.to_string()), "{line}");
            }
        }
    }
}

#[test]
fn footer_notes_name_only_what_the_footer_holds() {
    let notes = |content| {
        [
            SheetNote::FooterOverlapsMap { content },
            SheetNote::FooterOutsidePage { content },
            SheetNote::FooterCoversElement {
                id: "bar".into(),
                content,
            },
        ]
    };
    for (lang, copyright, credit) in [
        ("en", "copyright lines", "credit line"),
        ("de", "Quellenangaben", "Namensnennung"),
    ] {
        let texts = Texts::new(
            &text::available()
                .into_iter()
                .find(|l| l.code() == lang)
                .unwrap(),
        );
        for n in notes(FooterContent::Copyright) {
            let line = sheet_note_line(&texts, &n);
            assert!(line.contains(copyright) && !line.contains(credit), "{line}");
        }
        for n in notes(FooterContent::Credit) {
            let line = sheet_note_line(&texts, &n);
            assert!(line.contains(credit) && !line.contains(copyright), "{line}");
        }
        for n in notes(FooterContent::CopyrightAndCredit) {
            let line = sheet_note_line(&texts, &n);
            assert!(line.contains(credit), "{line}");
        }
        // The covers-element text holds in every position: no "inside the map frame".
        let line = sheet_note_line(&texts, &notes(FooterContent::Credit)[2]);
        assert!(
            !line.contains("inside the map frame") && !line.contains("im Kartenausschnitt"),
            "{line}"
        );
    }
}

#[test]
fn notes_cannot_inject_escape_sequences() {
    let line = sheet_note_line(
        &Texts::new(&Lang::english()),
        &SheetNote::UnknownPart {
            layout: "a\u{1b}[2J".into(),
            name: "\u{202e}x".into(),
        },
    );
    assert!(
        !line.contains('\u{1b}') && !line.contains('\u{202e}'),
        "{line:?}"
    );
}

#[test]
fn printable_keeps_newline_and_tab_readable() {
    assert_eq!(
        printable("a\nb\tc\u{1b}d\u{202e}"),
        "a\\nb\\tc\\u{1b}d\\u{202e}"
    );
}

#[test]
fn zero_overflow_prints_no_note() {
    let r = PrintReport {
        overflow_mm: Some((0.0, 0.0)),
        ..report()
    };
    assert_eq!(lines(&r, PaperArg::A4).len(), 2);
}

#[test]
fn hint_names_the_next_allowed_scale_only() {
    let r = PrintReport {
        overflow_mm: Some((1.0, 0.0)),
        ..report()
    };
    let l = lines(&r, PaperArg::A4);
    assert!(
        l[1].contains("for example 1:5000 (not standard, for training only)."),
        "{l:?}"
    );
    let r = PrintReport {
        print_scale: 3000,
        symbol_factor: 4.0 / 3.0,
        ..r
    };
    let l = lines(&r, PaperArg::A4);
    assert!(l[1].ends_with("for example 1:4000."), "{l:?}");
    let r = PrintReport {
        print_scale: 5000,
        ..r
    };
    let l = lines(&r, PaperArg::A4);
    assert!(!l[1].contains("for example"), "{l:?}");
    assert!(
        l[1].contains("a print scale with a larger number."),
        "{l:?}"
    );
}

#[test]
fn non_standard_scale_warns() {
    let r = PrintReport {
        print_scale: 5000,
        non_standard_scale: true,
        ..report()
    };
    let l = lines(&r, PaperArg::A4);
    assert_eq!(l.len(), 3, "{l:?}");
    assert_eq!(
        l[1],
        "Warning: 1:5000 is not a standard scale for sprint maps. The map is reduced and the \
         symbols keep their 1:4000 size. Use this print for training only."
    );
}

#[test]
fn a_free_scale_that_enlarges_the_symbols_does_not_claim_a_reduction() {
    let r = PrintReport {
        print_scale: 2000,
        symbol_factor: 2.0,
        non_standard_scale: true,
        ..report()
    };
    let l = lines(&r, PaperArg::A4);
    assert_eq!(l.len(), 3, "{l:?}");
    assert_eq!(
        l[1],
        "Warning: 1:2000 is not a standard scale for sprint maps. The standard gives no symbol \
         size for it, so the symbols grow from their 1:4000 size by the same rule. Use this \
         print for training only."
    );
    // A reduction without a table row keeps the old text.
    let r = PrintReport {
        print_scale: 6000,
        ..r
    };
    assert!(lines(&r, PaperArg::A4)[1].contains("The map is reduced"));
}

#[test]
fn other_orientation_hint_only_after_an_explicit_choice() {
    let r = PrintReport {
        overflow_mm: Some((1.0, 0.0)),
        ..report()
    };
    assert!(!lines(&r, PaperArg::A4)[1].contains("orientation"));
    let explicit = report_lines(
        &Texts::new(&Lang::english()),
        &r,
        PaperArg::A4,
        OrientationArg::Landscape,
        MapKind::Sprint,
        4000,
        Path::new("o.pdf"),
    );
    assert!(
        explicit[1].contains("the other orientation"),
        "{explicit:?}"
    );
}

#[test]
fn single_object_uses_singular() {
    let r = PrintReport {
        skipped_objects: 1,
        truncated_objects: 1,
        ..report()
    };
    let l = lines(&r, PaperArg::A4).join("\n");
    assert!(l.contains("1 object is not drawn"), "{l}");
    assert!(l.contains("1 object was simplified"), "{l}");
}

#[test]
fn single_axis_overflow_names_only_that_axis() {
    let r = PrintReport {
        overflow_mm: Some((0.0, 3.9)),
        ..report()
    };
    let l = lines(&r, PaperArg::A3);
    assert!(l[1].contains("3.9 mm too tall"), "{l:?}");
    assert!(!l[1].contains("too wide"), "{l:?}");
    assert!(!l[1].contains("A3"), "no A3 hint on A3 paper: {l:?}");
    let r = PrintReport {
        overflow_mm: Some((58.0, 0.0)),
        ..report()
    };
    let l = lines(&r, PaperArg::A4);
    assert!(
        l[1].contains("58.0 mm too wide") && !l[1].contains("too tall"),
        "{l:?}"
    );
}

#[test]
fn map_text_cannot_inject_escape_sequences() {
    let r = PrintReport {
        substituted_fonts: vec!["Evil\u{1b}[2J".into()],
        missing_glyphs: vec!['\u{1b}', '\u{7}', '\u{202e}'],
        source_objects: vec![],
        ..report()
    };
    let all = lines(&r, PaperArg::A4).join("\n");
    assert!(
        !all.contains('\u{1b}') && !all.contains('\u{7}') && !all.contains('\u{202e}'),
        "{all:?}"
    );
    assert!(all.contains("Evil\\u{1b}[2J"), "{all:?}");
}

#[test]
fn layout_overflow_points_at_centre_and_crop() {
    let texts = Texts::new(&Lang::english());
    let report = PrintReport {
        page_mm: (297.0, 210.0),
        print_scale: 4000,
        geometry_factor: 1.0,
        symbol_factor: 1.0,
        non_standard_scale: false,
        overflow_mm: Some((0.0, 14.0)),
        orientation_overflow: None,
        skipped_objects: 0,
        unknown_type_objects: 0,
        truncated_objects: 0,
        objects_not_drawn_page_limit: 0,
        dropped_pattern_objects: 0,
        substituted_fonts: vec![],
        missing_glyphs: vec![],
        source_objects: vec![],
    };
    let sheet = print_notes(&texts, &report, Paper::A4, false, MapKind::Sprint, true);
    assert!(
        sheet[0].contains("map_frame.centre_map_mm") && sheet[0].contains("map_frame.crop"),
        "{sheet:?}"
    );
    // `render` has neither.
    let render = print_notes(&texts, &report, Paper::A4, false, MapKind::Sprint, false);
    assert!(!render[0].contains("map_frame"), "{render:?}");
}

#[test]
fn appearance_notes_name_every_difference_in_both_languages() {
    use freemapper_print::appearance::{AppearanceNote, Difference, Setting};
    let applied = AppearanceNote::Applied(vec![
        Difference::Circle(1.2),
        Difference::Line(0.8),
        Difference::Number(1.125),
        Difference::BoldNumbers,
        Difference::Outline(0.25),
        Difference::CentreDot(0.4),
        Difference::Purple([0.1, 0.9, 0.0, 0.0]),
    ]);
    let line = |lang: &str, note: &AppearanceNote| {
        let lang = text::available()
            .into_iter()
            .find(|l| l.code().as_str() == lang)
            .unwrap();
        appearance_note_line(&Texts::new(&lang), note)
    };
    let de = line("de", &applied);
    assert!(
        de.contains(
            "Kreis 120 %, Linie 80 %, Nummern 112,5 %, fette Nummern, Nummern mit 0,25 mm Umrandung, \
             Mittelpunkt 0,4 mm, Violett CMYK 10/90/0/0."
        ),
        "{de}"
    );
    let en = line("en", &applied);
    assert!(
        en.contains("circle 120 %, line 80 %, numbers 112.5 %, bold numbers"),
        "{en}"
    );
    let huge = AppearanceNote::OutOfRange {
        setting: Setting::Circle,
        value: 1e300,
    };
    assert!(line("en", &huge).len() < 600);
    assert!(line("en", &huge).contains("1e300 times"));
    let near = AppearanceNote::OutOfRange {
        setting: Setting::Circle,
        value: 4.0004,
    };
    assert!(line("de", &near).contains("4,0004fache"));
    let unread = AppearanceNote::NotRead("bad number".into());
    assert!(line("de", &unread).contains("(bad number)"));
    let low = AppearanceNote::OutOfRange {
        setting: Setting::Circle,
        value: 0.1,
    };
    let de = line("de", &low);
    assert!(
        de.contains("0,1fache") && de.contains("0,25- bis 4fache"),
        "{de}"
    );
}

#[test]
fn placeholder_notes_say_what_prints() {
    use PlaceholderProblem::{NoValue, Relay, Unknown};
    for (problem, de, en) in [
        (Unknown, "wie es dasteht", "as written"),
        (NoValue, "leer", "empty"),
        (Relay, "Striche", "dashes"),
    ] {
        for lang in text::available() {
            let part = if lang.code().as_str() == "de" { de } else { en };
            for names in [vec!["$(A)"], vec!["$(A)", "$(B)"]] {
                let note = SheetNote::CourseTextPlaceholder {
                    course: "Kurz".into(),
                    problem,
                    names: names.iter().map(|n| (*n).to_string()).collect(),
                };
                let line = sheet_note_line(&Texts::new(&lang), &note);
                assert!(line.contains(part), "{line}");
                assert!(line.contains(&names.join(", ")), "{line}");
            }
        }
    }
}

#[test]
fn the_notes_about_the_rows_and_masks_of_parts_say_what_to_do() {
    use freemapper_print::courses::RowTable;
    use freemapper_print::parts::PartNote;
    let row = |table, last, control: Option<&str>| {
        SheetNote::Part(PartNote::StaleRow {
            table,
            course: "X".into(),
            part: 3,
            last,
            control: control.map(Into::into),
        })
    };
    let covers = |back_taken| SheetNote::DescriptionCoversNumber {
        course: "X-1".into(),
        controls: vec!["31".into()],
        back_taken,
    };
    let cases = [
        (
            row(RowTable::Assignment, Some(2), None),
            "Hinweis: Die Projektdatei hat eine Zeile [[assignments]] für Teil 3 der Bahn „X“, die Bahn hat aber nur \
             2 Teile. Die Zeile hat keine Wirkung; sie bleibt in der Projektdatei.",
            "Note: the project file has a [[assignments]] row for part 3 of course \"X\", but the course has only 2 \
             parts. The row has no effect and stays in the project file.",
        ),
        (
            row(RowTable::Correction, None, Some("31")),
            "Hinweis: Die Projektdatei hat eine Zeile [[numbers]] für Teil 3 der Bahn „X“ (Posten 31), die Bahn wird \
             aber ungeteilt auf ein Blatt gedruckt. Die Zeile hat keine Wirkung; sie bleibt in der Projektdatei.",
            "Note: the project file has a [[numbers]] row for part 3 of course \"X\" (control 31), but the course \
             prints whole, on one sheet. The row has no effect and stays in the project file.",
        ),
        (
            SheetNote::Stale(Stale::Correction {
                control: "33".into(),
                scope: CorrectionScope::Part {
                    course: "X".into(),
                    part: 1,
                },
            }),
            "Hinweis: Die Projektdatei korrigiert die Nummer von Posten 33 für Teil 1 der Bahn „X“, die Bahndatei hat \
             dort aber keinen solchen Posten. Die Korrektur bleibt in der Projektdatei.",
            "Note: the project file corrects the number of control 33 for part 1 of course \"X\", but the course file \
             has no such control there. The correction stays in the project file.",
        ),
        (
            covers(true),
            "Hinweis: Auf dem Blatt des Teils „X-1“ war kein Platz frei, deshalb deckt die Postenbeschreibung die \
             Nummer des Postens 31 ab. Verschieben Sie die Beschreibung.",
            "Note: no spot on the sheet of part \"X-1\" was free, so the description box covers the number of \
             control 31. Move the description.",
        ),
        (
            covers(false),
            "Hinweis: Auf dem Blatt der Bahn „X-1“ war kein Platz frei, deshalb deckt die Postenbeschreibung die \
             Nummer des Postens 31 ab. Verschieben Sie die Beschreibung, oder setzen Sie ihre Ausweichregel auf \
             back, dann kommt sie auf eine Rückseite.",
            "Note: no spot on the sheet of course \"X-1\" was free, so the description box covers the number of \
             control 31. Move the description, or set its fallback to back to print it on a back page.",
        ),
    ];
    for lang in text::available() {
        let texts = Texts::new(&lang);
        let de = lang.code().as_str() == "de";
        for (note, german, english) in &cases {
            let line = sheet_note_line(&texts, note);
            assert_eq!(line, if de { *german } else { *english });
            assert!(!note.is_info());
        }
        // The row of a variation is the one of its course.
        let parts = PartNote::Parts {
            course: "Gabel A".into(),
            settings: "Gabel".into(),
            parts: 2,
            files: vec!["Gabel A-1.pdf".into(), "Gabel A-2.pdf".into()],
        };
        let line = sheet_note_line(&texts, &SheetNote::Part(parts));
        let wanted = if de {
            "in der Zeile [[assignments]] der Bahn „Gabel“."
        } else {
            "in the [[assignments]] row of course \"Gabel\"."
        };
        assert!(line.ends_with(wanted), "{line}");
    }
}
