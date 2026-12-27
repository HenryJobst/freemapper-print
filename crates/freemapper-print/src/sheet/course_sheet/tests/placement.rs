// SPDX-License-Identifier: AGPL-3.0-or-later

//! The description box per course (`[[description_placements]]`): rows, the automatic spot and the fallbacks.

use super::*;
use crate::project::SheetLang;
use crate::sheet::layout::{inside, overlap};
use crate::sheet::{DescriptionResult, FOOTER_ID};

const KURZ_AUTO: &str = "[[description_placements]]\ncourse = \"Kurz\"\nat = \"auto\"\n";

/// A black SVG of `w` × `h` units in a folder of its own, which must outlive the sheet.
fn black_svg(w: u32, h: u32) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("black.svg");
    std::fs::write(
        &path,
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><rect width="{w}" height="{h}" fill="#000"/></svg>"##
        ),
    )
    .unwrap();
    let path = path.to_str().unwrap().to_string();
    (dir, path)
}

/// A logo element `id` of layout `a4`, `width_mm` wide, hung on `anchor`.
fn logo(id: &str, file: &str, width_mm: f64, anchor: &str) -> String {
    format!(
        "[[layouts.elements]]\nid = \"{id}\"\nkind = \"logo\"\nfile = {file:?}\nwidth_mm = {width_mm:?}\nanchor = {anchor}\n"
    )
}

fn result(report: &SheetReport) -> &DescriptionResult {
    report
        .description
        .as_ref()
        .unwrap_or_else(|| panic!("no description: {:?}", report.notes))
}

fn size(b: PaperBox) -> (f64, f64) {
    (b.max.0 - b.min.0, b.max.1 - b.min.1)
}

fn close_to(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

fn has(report: &SheetReport, f: impl Fn(&SheetNote) -> bool) -> bool {
    report.notes.iter().any(f)
}

/// Whether `b` lies wholly inside the map frame line of `page` (`border_mm` wide) or wholly outside it.
fn clear_of_the_frame_line(page: &RenderedPage, b: PaperBox, border_mm: f64) -> bool {
    let f = page.clip;
    let h = border_mm / 2.0;
    let inner = PaperBox {
        min: (f.min.0 + h, f.min.1 + h),
        max: (f.max.0 - h, f.max.1 - h),
    };
    let outer = PaperBox {
        min: (f.min.0 - h, f.min.1 - h),
        max: (f.max.0 + h, f.max.1 + h),
    };
    inside(b, inner) || !overlap(b, outer)
}

/// A change of the course file before the sheet is drawn.
type Change = fn(&mut LoadedCourses);

#[test]
fn a_course_without_a_row_prints_as_before() {
    // A course without a row keeps the element's box. The description tests of the parent module
    // (`box_respects_anchor_and_stays_on_page` and the others) check that box itself; this test checks that rows for
    // other courses and `min_cell_mm` change nothing on the sheet, byte for byte.
    let boxed = with_box(TOP_RIGHT, "");
    let cases: [(&str, Change); 3] = [(&boxed, as_ppen), (A4, as_ppen), (&boxed, |_| {})];
    for (base, change) in cases {
        // Rows for the other course, and a minimum, leave Kurz's sheet as it was.
        let other = format!(
            "[print]\nmin_cell_mm = 5.0\n{base}[[description_placements]]\ncourse = \"D/H 12\"\n\
             at = {{ to = \"page\", corner = \"top_left\", offset_mm = [10.0, 10.0] }}\n\
             [[description_placements]]\ncourse = \"Lang\"\nfallback = \"back\"\n"
        );
        let (page, report) = ppen_sheet(base, "Kurz", change);
        let (with_rows, with_report) = ppen_sheet(&other, "Kurz", change);
        assert_eq!(page, with_rows, "{base}");
        assert_eq!(report, with_report, "{base}");
        assert_eq!(report.description, None);
        assert!(!report.back_page);
    }
}

#[test]
fn auto_finds_a_free_spot_at_the_standard_size() {
    let body = format!("{}{KURZ_AUTO}", with_box(TOP_RIGHT, ""));
    let (page, report) = ppen_sheet(&body, "Kurz", as_ppen);
    let d = result(&report);
    assert_eq!(d.course, "Kurz");
    assert_eq!(d.cell_mm, 6.0);
    assert!(d.auto && !d.fallback);
    assert!(close_to(size(d.rect), (48.3, 36.3)), "{:?}", d.rect);
    // On the page inside its edge, and on one side of the frame line (0.25 mm by default).
    let edge = DESCRIPTION_PAGE_EDGE_MM;
    let paper = PaperBox {
        min: (edge, edge),
        max: (page.page_mm.0 - edge, page.page_mm.1 - edge),
    };
    assert!(inside(d.rect, paper), "{:?}", d.rect);
    assert!(clear_of_the_frame_line(&page, d.rect, 0.25), "{:?}", d.rect);
    // Drawn there, once, as the element of the layout.
    assert!(
        white_boxes(&page)
            .iter()
            .any(|b| close_to(b.min, d.rect.min) && close_to(b.max, d.rect.max))
    );
    let own: Vec<&(String, PaperBox)> = report
        .elements
        .iter()
        .filter(|(id, _)| id == "descriptions")
        .collect();
    assert_eq!(own, [&("descriptions".to_string(), d.rect)]);
    for (id, r) in &report.elements {
        assert!(id == "descriptions" || !overlap(d.rect, *r), "{id} {r:?}");
    }
    assert!(!has(&report, |n| matches!(
        n,
        SheetNote::ElementCoversCourse { .. }
            | SheetNote::DescriptionBelowStandard { .. }
            | SheetNote::NoDescriptionBox { .. }
            | SheetNote::DescriptionCoversElement { .. }
    )));
    for (code, (x, y)) in &report.numbers {
        let off = *x < d.rect.min.0 || *x > d.rect.max.0 || *y < d.rect.min.1 || *y > d.rect.max.1;
        assert!(off, "number {code}");
    }
    // The texts of the box are on the sheet.
    assert!(sheet_texts(&page).contains(&"580 m".to_string()));
}

#[test]
fn auto_never_covers_a_logo() {
    // Where the automatic put the box first, a logo stands now: the box goes elsewhere.
    let body = format!("{A4}{KURZ_AUTO}");
    let (_, report) = ppen_sheet(&body, "Kurz", as_ppen);
    let first = result(&report).rect;
    let (_dir, svg) = black_svg(100, 100);
    let anchor = format!(
        "{{ to = \"page\", corner = \"top_left\", offset_mm = [{:?}, {:?}] }}",
        first.min.0, first.min.1
    );
    let body = format!("{A4}{}{KURZ_AUTO}", logo("logo", &svg, 40.0, &anchor));
    let (_, report) = ppen_sheet(&body, "Kurz", as_ppen);
    let second = result(&report).rect;
    let logo_box = report
        .elements
        .iter()
        .find(|(id, _)| id == "logo")
        .unwrap()
        .1;
    assert!(overlap(first, logo_box));
    assert!(!overlap(second, logo_box), "{second:?} {logo_box:?}");
    assert_eq!(result(&report).cell_mm, 6.0);
}

#[test]
fn auto_repeats() {
    let body = format!("{A4}{KURZ_AUTO}");
    let (page, report) = ppen_sheet(&body, "Kurz", as_ppen);
    let (again, again_report) = ppen_sheet(&body, "Kurz", as_ppen);
    assert_eq!(result(&report).rect, result(&again_report).rect);
    assert_eq!(page, again);
    assert_eq!(report, again_report);
}

#[test]
fn a_row_works_without_an_element() {
    let (page, report) = ppen_sheet(&format!("{A4}{KURZ_AUTO}"), "Kurz", as_ppen);
    assert!(sheet_texts(&page).contains(&"580 m".to_string()));
    assert!(!has(&report, |n| matches!(
        n,
        SheetNote::NoDescriptionBox { .. }
    )));
    assert!(
        report
            .elements
            .iter()
            .any(|(id, r)| id == DESCRIPTION_ID && *r == result(&report).rect)
    );
    // A fixed row too.
    let body = format!("{A4}[[description_placements]]\ncourse = \"Kurz\"\nat = {TOP_RIGHT}\n");
    let (page, report) = ppen_sheet(&body, "Kurz", as_ppen);
    let d = result(&report);
    assert!(!d.auto && !d.fallback);
    assert!(sheet_texts(&page).contains(&"580 m".to_string()));
    assert!(!has(&report, |n| matches!(
        n,
        SheetNote::NoDescriptionBox { .. }
    )));
    assert!(
        (d.rect.max.0 - (page.clip.max.0 - 2.0)).abs() < 1e-9,
        "{d:?}"
    );
    assert!(
        (d.rect.min.1 - (page.clip.min.1 + 2.0)).abs() < 1e-9,
        "{d:?}"
    );
}

#[test]
fn fixed_row_over_a_logo_warns_and_keeps_its_size() {
    let (_dir, svg) = black_svg(100, 100);
    let body = format!(
        "{}{}[[description_placements]]\ncourse = \"Kurz\"\nat = {TOP_RIGHT}\n",
        with_box(
            "{ to = \"page\", corner = \"bottom_right\", offset_mm = [10.0, 10.0] }",
            ""
        ),
        logo("logo", &svg, 30.0, TOP_RIGHT)
    );
    let (page, report) = ppen_sheet(&body, "Kurz", as_ppen);
    let d = result(&report);
    assert_eq!(d.cell_mm, 6.0);
    assert!(!d.auto);
    assert!(close_to(size(d.rect), (48.3, 36.3)), "{:?}", d.rect);
    assert!(report.notes.contains(&SheetNote::DescriptionCoversElement {
        course: "Kurz".into(),
        id: "logo".into(),
    }));
    // The row replaces the element's anchor: one box, at the row's corner.
    let boxes: Vec<_> = white_boxes(&page)
        .into_iter()
        .filter(|b| close_to(size(*b), (48.3, 36.3)))
        .collect();
    assert_eq!(boxes.len(), 1, "{boxes:?}");
    assert!(
        (d.rect.max.0 - (page.clip.max.0 - 2.0)).abs() < 1e-9,
        "{d:?}"
    );
    // Over the default footer: named by its id.
    let corner = "{ to = \"page\", corner = \"bottom_left\", offset_mm = [0.0, 0.0] }";
    let body = format!("{A4}[[description_placements]]\ncourse = \"Kurz\"\nat = {corner}\n");
    let (_, report) = ppen_sheet(&body, "Kurz", as_ppen);
    assert!(report.notes.contains(&SheetNote::DescriptionCoversElement {
        course: "Kurz".into(),
        id: crate::sheet::FOOTER_ID.into(),
    }));
}

#[test]
fn fixed_row_sizes_and_edges() {
    // The row's cell size wins over the element's, and is never shrunk; under 5 mm it warns.
    let body = format!(
        "{}[[description_placements]]\ncourse = \"Kurz\"\nat = {TOP_RIGHT}\ncell_mm = 4.5\n",
        with_box(TOP_RIGHT, "cell_mm = 7.0\n")
    );
    let (_, report) = ppen_sheet(&body, "Kurz", as_ppen);
    assert_eq!(result(&report).cell_mm, 4.5);
    assert!(report.notes.contains(&SheetNote::DescriptionBelowStandard {
        course: "Kurz".into(),
        cell_mm: 4.5,
    }));
    // Without a size in the row, the element's.
    let body = format!(
        "{}[[description_placements]]\ncourse = \"Kurz\"\nat = {TOP_RIGHT}\n",
        with_box(TOP_RIGHT, "cell_mm = 7.0\n")
    );
    let (_, report) = ppen_sheet(&body, "Kurz", as_ppen);
    assert_eq!(result(&report).cell_mm, 7.0);
    // Past the page edge: left out, as an element's box is.
    let off = "{ to = \"page\", corner = \"top_right\", offset_mm = [-30.0, 20.0] }";
    let body = format!("{A4}[[description_placements]]\ncourse = \"Kurz\"\nat = {off}\n");
    let (page, report) = ppen_sheet(&body, "Kurz", as_ppen);
    assert_eq!(report.description, None);
    assert!(report.notes.contains(&SheetNote::NoDescriptionBox {
        course: "Kurz".into(),
        reason: NoBoxReason::OutsidePage,
    }));
    assert!(!sheet_texts(&page).contains(&"580 m".to_string()));
    // Over the course: as today.
    let centre = "{ to = \"map_frame\", corner = \"centre\" }";
    let body = format!(
        "{}[[description_placements]]\ncourse = \"Kurz\"\nat = {centre}\n",
        with_box(TOP_RIGHT, "")
    );
    let (_, report) = ppen_sheet(&body, "Kurz", as_ppen);
    assert!(
        has(&report, |n| matches!(
            n,
            SheetNote::ElementCoversCourse { element, controls } if element == "descriptions" && controls.contains(&"31".to_string())
        )),
        "{:?}",
        report.notes
    );
}

/// A4 with the map far from the course, so that nothing but the logos takes room: the frame is free except a
/// slot `w` × `h` mm in its top-left corner. The passe-partout is the default 8 mm, too narrow for any size of the
/// ladder. The grid starts 2 mm from the page edge, so inside the frame the first spot is (10, 10): a box fits the
/// slot when its side is at most `w - 2` and `h - 2`. `extra` goes before the layout.
fn slot_body(w: f64, h: f64, extra: &str, rows: &str) -> (Vec<tempfile::TempDir>, String) {
    let (wide_dir, wide) = black_svg(10, 20);
    let (tall_dir, tall) = black_svg(10, 100);
    // The frame is (8, 8) to (202, 289).
    let right = logo(
        "right",
        &wide,
        194.0 - w,
        &format!("{{ to = \"map_frame\", corner = \"top_left\", offset_mm = [{w:?}, 0.0] }}"),
    );
    let below = logo(
        "below",
        &tall,
        w + 1.0,
        &format!("{{ to = \"map_frame\", corner = \"top_left\", offset_mm = [0.0, {h:?}] }}"),
    );
    let body = format!(
        "{extra}[[layouts]]\nid = \"a4\"\norientation = \"portrait\"\nnorth_lines = \"never\"\n\
         map_frame = {{ centre_map_mm = [5000.0, 5000.0] }}\n{right}{below}{rows}"
    );
    (vec![wide_dir, tall_dir], body)
}

#[test]
fn tight_space_steps_down_the_ladder() {
    // Room for 5 mm cells (40.25 × 30.25 mm), not for 5.5 mm (44.275 × 33.275 mm): 5 mm, no warning.
    let (_dirs, body) = slot_body(44.0, 34.0, "", KURZ_AUTO);
    let (_, report) = ppen_sheet(&body, "Kurz", as_ppen);
    let d = result(&report);
    assert_eq!(d.cell_mm, 5.0);
    assert!(d.auto);
    assert!(!has(&report, |n| matches!(
        n,
        SheetNote::DescriptionBelowStandard { .. } | SheetNote::DescriptionBelowMinimum { .. }
    )));
    // Room for 4 mm only (32.2 × 24.2 mm): 4 mm with the warning.
    let (_dirs, body) = slot_body(36.0, 28.0, "", KURZ_AUTO);
    let (_, report) = ppen_sheet(&body, "Kurz", as_ppen);
    assert_eq!(result(&report).cell_mm, 4.0);
    assert!(report.notes.contains(&SheetNote::DescriptionBelowStandard {
        course: "Kurz".into(),
        cell_mm: 4.0,
    }));
    // With a minimum of 5 mm the ladder stops there and the fallback decides.
    let rows = format!("{KURZ_AUTO}fallback = \"omit\"\n");
    let (_dirs, body) = slot_body(36.0, 28.0, "[print]\nmin_cell_mm = 5.0\n", &rows);
    let (page, report) = ppen_sheet(&body, "Kurz", as_ppen);
    assert_eq!(report.description, None);
    assert!(report.notes.contains(&SheetNote::DescriptionOmitted {
        course: "Kurz".into()
    }));
    assert!(!sheet_texts(&page).contains(&"580 m".to_string()));
}

/// A page of 70 × 60 mm around the middle of Kurz: control 31 sits at the centre of the frame, so a box of any
/// size of the ladder inside the frame covers it. The passe-partout is 8 mm, less the 2 mm page edge 6 mm: too
/// narrow for the smallest box (24.2 mm high at 4 mm), so the white paper outside the frame offers no room either.
fn crowded(rows: &str) -> String {
    format!(
        "[[layouts]]\nid = \"small\"\npage_mm = [60.0, 70.0]\norientation = \"landscape\"\nnorth_lines = \"never\"\n\
         map_frame = {{ margin_mm = 8.0 }}\n{rows}"
    )
}

#[test]
fn warn_keeps_the_box_and_warns() {
    let (page, report) = ppen_sheet(&crowded(KURZ_AUTO), "Kurz", as_ppen);
    assert_eq!(page.page_mm, (70.0, 60.0));
    let d = result(&report);
    assert!(d.auto && d.fallback);
    assert_eq!(d.cell_mm, 6.0);
    // The frame line still applies: the box lies inside the frame, the only place it fits.
    assert!(inside(d.rect, page.clip));
    assert!(clear_of_the_frame_line(&page, d.rect, 0.25));
    assert!(sheet_texts(&page).contains(&"580 m".to_string()));
    assert!(
        has(&report, |n| matches!(
            n,
            SheetNote::ElementCoversCourse { element, controls } if element == DESCRIPTION_ID && controls.contains(&"31".to_string())
        )),
        "{:?}",
        report.notes
    );
    // Every number whose centre lies under the box is named; the numbers were placed before the box.
    let under: Vec<String> = report
        .numbers
        .iter()
        .filter(|(_, c)| inside(PaperBox { min: *c, max: *c }, d.rect))
        .map(|(code, _)| code.clone())
        .collect();
    assert!(!under.is_empty(), "{:?}", report.numbers);
    let named = report
        .notes
        .iter()
        .find_map(|n| match n {
            SheetNote::DescriptionCoversNumber {
                course,
                controls,
                back_taken: false,
            } if course == "Kurz" => Some(controls.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{:?}", report.notes));
    assert!(
        under.iter().all(|c| named.contains(c)),
        "{under:?} {named:?}"
    );
    assert!(!report.back_page);
}

#[test]
fn omit_leaves_the_box_out() {
    let rows = format!("{KURZ_AUTO}fallback = \"omit\"\n");
    let (page, report) = ppen_sheet(&crowded(&rows), "Kurz", as_ppen);
    assert_eq!(report.description, None);
    assert!(!report.back_page);
    assert!(report.notes.contains(&SheetNote::DescriptionOmitted {
        course: "Kurz".into()
    }));
    assert!(!has(&report, |n| matches!(
        n,
        SheetNote::ElementCoversCourse { .. } | SheetNote::DescriptionCoversNumber { .. }
    )));
    assert!(!sheet_texts(&page).contains(&"580 m".to_string()));
    assert!(!report.elements.iter().any(|(id, _)| id == DESCRIPTION_ID));
}

#[test]
fn back_moves_the_box_to_a_back_page() {
    let rows = format!("{KURZ_AUTO}fallback = \"back\"\n");
    let (page, report) = ppen_sheet(&crowded(&rows), "Kurz", as_ppen);
    assert_eq!(report.description, None);
    assert!(report.back_page);
    assert!(report.notes.contains(&SheetNote::DescriptionOnBackPage {
        course: "Kurz".into()
    }));
    assert!(!has(&report, |n| matches!(
        n,
        SheetNote::ElementCoversCourse { .. }
    )));
    assert!(!sheet_texts(&page).contains(&"580 m".to_string()));
}

#[test]
fn two_courses_on_one_layout_get_their_own_spots() {
    let fixed = "{ to = \"map_frame\", corner = \"bottom_left\", offset_mm = [2.0, 2.0] }";
    let element_only = with_box(TOP_RIGHT, "");
    let both = format!(
        "{element_only}{KURZ_AUTO}[[description_placements]]\ncourse = \"D/H 12\"\nat = {fixed}\n"
    );
    let (_, kurz) = ppen_sheet(&both, "Kurz", as_ppen);
    let (page, dh) = ppen_sheet(&both, "D/H 12", as_ppen);
    // Kurz's automatic spot is the same without D/H 12's row: the other course's box does not move it.
    let (_, alone) = ppen_sheet(&format!("{element_only}{KURZ_AUTO}"), "Kurz", as_ppen);
    assert_eq!(result(&kurz).rect, result(&alone).rect);
    // And D/H 12 without a row of its own still prints at the element's corner: Kurz's row leaves the layout's
    // element where it is.
    let (dh_page, dh_alone) = ppen_sheet(&format!("{element_only}{KURZ_AUTO}"), "D/H 12", as_ppen);
    assert_eq!(dh_alone.description, None);
    let element_box = white_boxes(&dh_page)
        .into_iter()
        .find(|b| (b.max.0 - (dh_page.clip.max.0 - 2.0)).abs() < 1e-9)
        .unwrap_or_else(|| panic!("{:?}", white_boxes(&dh_page)));
    assert!((element_box.min.1 - (dh_page.clip.min.1 + 2.0)).abs() < 1e-9);
    let (kurz, dh) = (result(&kurz), result(&dh));
    assert!(kurz.auto && !dh.auto);
    assert_ne!(kurz.rect, dh.rect);
    assert!(
        (dh.rect.min.0 - (page.clip.min.0 + 2.0)).abs() < 1e-9,
        "{dh:?}"
    );
    assert!(
        (dh.rect.max.1 - (page.clip.max.1 - 2.0)).abs() < 1e-9,
        "{dh:?}"
    );
    // A course without a row still prints the box at the element's corner.
    let only_dh =
        format!("{element_only}[[description_placements]]\ncourse = \"D/H 12\"\nat = {fixed}\n");
    let (page, report) = ppen_sheet(&only_dh, "Kurz", as_ppen);
    assert_eq!(report.description, None);
    let (plain, _) = ppen_sheet(&element_only, "Kurz", as_ppen);
    assert_eq!(white_boxes(&page), white_boxes(&plain));
    let b = white_boxes(&page)
        .into_iter()
        .find(|b| close_to(size(*b), (48.3, 36.3)))
        .unwrap();
    assert!((b.max.0 - (page.clip.max.0 - 2.0)).abs() < 1e-9, "{b:?}");
}

#[test]
fn a_row_for_a_course_without_descriptions_is_ignored() {
    // IOF XML: the note of today, with and without the element.
    for body in [
        format!("{}{KURZ_AUTO}", with_box(TOP_RIGHT, "")),
        format!("{A4}{KURZ_AUTO}"),
        format!("{A4}[[description_placements]]\ncourse = \"Kurz\"\nat = {TOP_RIGHT}\n"),
    ] {
        let (page, report, _) = sheet(&body, "Kurz");
        assert_eq!(
            box_notes(&report),
            vec![&SheetNote::NoDescriptionBox {
                course: "Kurz".into(),
                reason: NoBoxReason::IofXml,
            }],
            "{body}"
        );
        assert_eq!(report.description, None);
        assert!(!sheet_texts(&page).iter().any(|t| t == "580 m"));
    }
    // A .ppen course without any descriptions.
    let body = format!("{}{KURZ_AUTO}", with_box(TOP_RIGHT, ""));
    let (_, report) = ppen_sheet(&body, "Kurz", |c| {
        as_ppen(c);
        for control in &mut c.event.controls {
            control.description = None;
        }
    });
    assert_eq!(
        box_notes(&report),
        vec![&SheetNote::NoDescriptionBox {
            course: "Kurz".into(),
            reason: NoBoxReason::NoDescriptions,
        }]
    );
    assert_eq!(report.description, None);
}

#[test]
fn auto_prefers_less_map_ink() {
    // The frame's top-left corner is free of the course and of elements, and the tie-break prefers it; but the
    // map is drawn there, while it ends above the bottom of the frame. The box goes where no map is.
    let body = format!("{A4}{KURZ_AUTO}");
    let (page, report) = ppen_sheet(&body, "Kurz", as_ppen);
    let d = result(&report);
    let (_dir, project, _, _) = course_project(A4);
    let ink = super::super::super::description_ink::map_ink(
        &page,
        page.clip,
        &project.rules.placement_weights(),
    );
    let corner = PaperBox {
        min: (8.125, 8.125),
        max: (8.125 + 48.3, 8.125 + 36.3),
    };
    assert!(ink.ink(corner) > 100.0, "{}", ink.ink(corner));
    assert_eq!(ink.ink(d.rect), 0.0);
    let fixed = "{ to = \"map_frame\", corner = \"top_left\", offset_mm = [0.125, 0.125] }";
    let body = format!("{A4}[[description_placements]]\ncourse = \"Kurz\"\nat = {fixed}\n");
    let (_, report) = ppen_sheet(&body, "Kurz", as_ppen);
    assert_eq!(result(&report).rect, corner);
    assert!(!has(&report, |n| matches!(
        n,
        SheetNote::ElementCoversCourse { .. } | SheetNote::DescriptionCoversElement { .. }
    )));
}

#[test]
fn a_row_without_an_element_for_a_course_without_descriptions_says_so() {
    // The row asks for a box; the layout has no element, and the course has nothing to put in it. The note names
    // the missing descriptions, not the missing element.
    let (page, report) = ppen_sheet(&format!("{A4}{KURZ_AUTO}"), "Kurz", |c| {
        as_ppen(c);
        for control in &mut c.event.controls {
            control.description = None;
        }
    });
    assert_eq!(
        box_notes(&report),
        vec![&SheetNote::NoDescriptionBox {
            course: "Kurz".into(),
            reason: NoBoxReason::NoDescriptions,
        }]
    );
    assert_eq!(report.description, None);
    assert!(!sheet_texts(&page).iter().any(|t| t == "580 m"));
    // Without the row the layout's missing element is the reason, as before.
    let (_, report) = ppen_sheet(A4, "Kurz", |c| {
        as_ppen(c);
        for control in &mut c.event.controls {
            control.description = None;
        }
    });
    assert_eq!(
        box_notes(&report),
        vec![&SheetNote::NoDescriptionBox {
            course: "Kurz".into(),
            reason: NoBoxReason::NoElement,
        }]
    );
}

#[test]
fn a_wide_passe_partout_takes_the_box() {
    // A 40 mm passe-partout around a frame full of map (A4 landscape, centred on the middle of the Lübeck map,
    // which reaches past the frame on all sides): the white paper beside the map has no ink, so the box goes there
    // at the standard size, without a fallback.
    let body = "[[layouts]]\nid = \"a4\"\norientation = \"landscape\"\nnorth_lines = \"never\"\n\
                map_frame = { margin_mm = 40.0, centre_map_mm = [0.0, 0.0] }\n";
    let (page, report) = ppen_sheet(&format!("{body}{KURZ_AUTO}"), "Kurz", as_ppen);
    let d = result(&report);
    assert_eq!(d.cell_mm, 6.0);
    assert!(d.auto && !d.fallback);
    assert!(!overlap(d.rect, page.clip), "{:?} {:?}", d.rect, page.clip);
    assert!(clear_of_the_frame_line(&page, d.rect, 0.25));
    let edge = DESCRIPTION_PAGE_EDGE_MM;
    assert!(d.rect.min.0 >= edge && d.rect.min.1 >= edge, "{d:?}");
    assert!(d.rect.max.0 <= page.page_mm.0 - edge && d.rect.max.1 <= page.page_mm.1 - edge);
    for (id, r) in &report.elements {
        assert!(id == DESCRIPTION_ID || !overlap(d.rect, *r), "{id} {r:?}");
    }
    assert!(!has(&report, |n| matches!(
        n,
        SheetNote::DescriptionOmitted { .. }
            | SheetNote::DescriptionOnBackPage { .. }
            | SheetNote::DescriptionBelowStandard { .. }
            | SheetNote::DescriptionCoversElement { .. }
            | SheetNote::ElementCoversCourse { .. }
    )));
    // The frame is full of map: every spot of the box's size inside it holds ink.
    let (_dir, project, _, _) = course_project(A4);
    let ink = super::super::super::description_ink::map_ink(
        &page,
        page.clip,
        &project.rules.placement_weights(),
    );
    let (w, h) = size(d.rect);
    let f = page.clip;
    let mut y = f.min.1 + 0.125;
    while y + h <= f.max.1 - 0.125 {
        let mut x = f.min.0 + 0.125;
        while x + w <= f.max.0 - 0.125 {
            let b = PaperBox {
                min: (x, y),
                max: (x + w, y + h),
            };
            assert!(ink.ink(b) > 0.0, "{b:?}");
            x += 2.0;
        }
        y += 2.0;
    }
}

#[test]
fn an_unknown_symbol_is_noted_only_when_the_box_is_on_the_sheet() {
    let unknown = |c: &mut LoadedCourses| {
        as_ppen(c);
        let d = c.event.controls[1].description.as_mut().unwrap();
        d.columns[1] = Some("99.9".into());
    };
    let count = |report: &SheetReport| {
        report
            .notes
            .iter()
            .filter(|n| matches!(n, SheetNote::UnknownDescriptionSymbol { id, .. } if id == "99.9"))
            .count()
    };
    // The automatic and `warn` draw the box once for every size of the ladder, and name the symbol once.
    let body = format!("{}{KURZ_AUTO}", with_box(TOP_RIGHT, ""));
    let (_, report) = ppen_sheet(&body, "Kurz", unknown);
    assert!(report.description.is_some());
    assert_eq!(count(&report), 1, "{:?}", report.notes);
    let (_, report) = ppen_sheet(&crowded(KURZ_AUTO), "Kurz", unknown);
    assert!(report.description.as_ref().is_some_and(|d| d.fallback));
    assert_eq!(count(&report), 1, "{:?}", report.notes);
    // Left out, or moved to the back page (which notes it itself): the front says nothing about the symbol.
    for fallback in ["omit", "back"] {
        let rows = format!("{KURZ_AUTO}fallback = \"{fallback}\"\n");
        let (_, report) = ppen_sheet(&crowded(&rows), "Kurz", unknown);
        assert_eq!(report.description, None);
        assert_eq!(count(&report), 0, "{fallback}: {:?}", report.notes);
    }
}

#[test]
fn a_warn_box_stays_under_the_credit_line() {
    // A 3 mm passe-partout puts the footer inside the frame at the bottom left; the crowded page leaves `warn` no
    // spot but over the course, the numbers or the footer.
    let body = crowded(KURZ_AUTO).replace("margin_mm = 8.0", "margin_mm = 3.0");
    let (page, report) = ppen_sheet(&body, "Kurz", as_ppen);
    let d = result(&report);
    assert!(d.fallback, "{d:?}");
    let footer = report
        .elements
        .iter()
        .find(|(id, _)| id == FOOTER_ID)
        .map(|(_, r)| *r)
        .unwrap_or_else(|| panic!("{:?}", report.elements));
    let texts = sheet_texts(&page);
    let credit = crate::credit_line(SheetLang::De);
    let last_box = texts.iter().rposition(|t| t == "580 m").unwrap();
    let first_credit = texts
        .iter()
        .position(|t| t.contains(credit))
        .unwrap_or_else(|| panic!("{texts:?}"));
    // The credit line is drawn after the box, so the box can never hide it.
    assert!(first_credit > last_box, "{texts:?}");
    // The box lies over the footer, and the note says so.
    assert!(overlap(d.rect, footer), "{:?} {footer:?}", d.rect);
    assert!(report.notes.contains(&SheetNote::DescriptionCoversElement {
        course: "Kurz".into(),
        id: FOOTER_ID.into(),
    }));
}
