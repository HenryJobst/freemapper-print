// SPDX-License-Identifier: AGPL-3.0-or-later

//! The back page of a course sheet whose description box found no spot (`fallback = "back"`): a white page of
//! the front's size with the box at the top left and the credit line.

use super::course_sheet::{
    BoxPlan, DESCRIPTION_ID, DescriptionSource, box_plan, course_length_m, description_header,
    draw_box,
};
use super::description_size::{size_ladder, size_notes};
use super::layout::overlap;
use super::placeholders::CourseValues;
use super::text::footer_block;
use super::{DescriptionResult, FOOTER_ID, SheetError, SheetNote, SheetReport};
use crate::course::Course;
use crate::courses::LoadedCourses;
use crate::describe::moved;
use crate::omap::{MapCoord, MapDocument};
use crate::overprint::control_count;
use crate::project::{LayoutSpec, LoadedProject};
use crate::render::page::{Overprint, PaperBox, RenderedPage};

/// The back page of `course` on `layout`: the description box with cells of the start size of the course's row
/// (the ladder down to `[print] min_cell_mm` when it does not fit inside the margin and above the credit line), its
/// upper left corner at the layout's `map_frame.margin_mm`, and the credit line. `front` is the report of the course's front sheet: its page size is
/// the back page's, and its print report is the back page's too. The report holds the notes of the back page only:
/// [`SheetNote::UnknownDescriptionSymbol`], the notes of the box size, [`SheetNote::ElementOutsidePage`] for a
/// box that does not fit the page even at the smallest size, and [`SheetNote::DescriptionCoversElement`] for the
/// credit line when the box covers it even at the smallest size.
pub fn render_description_back(
    project: &LoadedProject,
    map: &MapDocument,
    courses: &LoadedCourses,
    course: &Course<MapCoord>,
    layout: &LayoutSpec,
    front: &SheetReport,
) -> Result<(RenderedPage, SheetReport), SheetError> {
    let event = &courses.event;
    let values = CourseValues::new(
        &course.name,
        course_length_m(course, event, map.georef.scale_denominator),
        course.climb_m,
        control_count(course, event),
        project.project.event.lang,
    );
    let plan = box_plan(
        project,
        layout,
        course,
        courses.settings_name(&course.name),
        event,
    );
    let start_mm = match plan {
        BoxPlan::Auto { start_mm, .. }
        | BoxPlan::Fixed {
            cell_mm: start_mm, ..
        } => start_mm,
        BoxPlan::Element => project.rules.description_cell_mm(project.project.map.kind),
    };
    let source = DescriptionSource {
        course,
        event,
        header: description_header(project, course, &values),
        plan,
    };
    let page_mm = front.print.page_mm;
    let page_box = PaperBox {
        min: (0.0, 0.0),
        max: page_mm,
    };
    let margin = layout.map_frame.margin_mm;
    let free = PaperBox {
        min: (margin, margin),
        max: (page_mm.0 - margin, page_mm.1 - margin),
    };
    let min = project.project.print.min_cell_mm();
    // The credit line first: when the margin is too narrow for it below `free`, it sits inside `free` at the bottom,
    // and the box must stay above it.
    let credit = vec![crate::credit_line(project.project.event.lang).to_string()];
    let footer = footer_block(&credit, page_box, free, 0.0);
    let bottom = footer
        .as_ref()
        .filter(|f| overlap(f.rect, free))
        .map_or(free.max.1, |f| f.rect.min.1);
    // The largest size of the ladder that fits inside the margin and above the credit line; the smallest when none
    // does. Each size is drawn with notes of its own, and the chosen one's count.
    let mut chosen = None;
    for cell in size_ladder(start_mm, min) {
        let mut notes = Vec::new();
        let drawn = draw_box(
            project,
            &source,
            map.georef.scale_denominator,
            cell,
            &mut notes,
        );
        let fits = drawn.rect.max.0 <= free.max.0 - free.min.0 + 1e-9
            && drawn.rect.max.1 <= bottom - free.min.1 + 1e-9;
        chosen = Some((cell, drawn, notes));
        if fits {
            break;
        }
    }
    let (cell, drawn, mut report_notes) = chosen.expect("a ladder has at least one size");
    let placed = moved(drawn, free.min);
    report_notes.extend(size_notes(&course.name, cell, min));
    if placed.rect.max.0 > page_mm.0 + 1e-9 || placed.rect.max.1 > page_mm.1 + 1e-9 {
        report_notes.push(SheetNote::ElementOutsidePage {
            id: DESCRIPTION_ID.to_string(),
        });
    }
    let mut sheet = placed.items;
    let mut elements = vec![(DESCRIPTION_ID.to_string(), placed.rect)];
    if let Some(footer) = footer {
        if overlap(placed.rect, footer.rect) {
            report_notes.push(SheetNote::DescriptionCoversElement {
                course: course.name.clone(),
                id: FOOTER_ID.to_string(),
            });
        }
        elements.push((FOOTER_ID.to_string(), footer.rect));
        sheet.extend(footer.items);
    }
    let page = RenderedPage {
        primitives: Vec::new(),
        clip: free,
        page_mm,
        centre_mm: (page_mm.0 / 2.0, page_mm.1 / 2.0),
        colours: Vec::new(),
        sheet,
        overprint: Overprint::default(),
        map_clips: Vec::new(),
    };
    let report = SheetReport {
        print: front.print.clone(),
        notes: report_notes,
        elements,
        numbers: Vec::new(),
        number_anchors: Vec::new(),
        mask_ids: Vec::new(),
        description: Some(DescriptionResult {
            course: course.name.clone(),
            rect: placed.rect,
            cell_mm: cell,
            auto: false,
            fallback: false,
        }),
        back_page: false,
    };
    Ok((page, report))
}

#[cfg(test)]
mod tests {
    use super::super::course_sheet::tests::as_ppen;
    use super::super::course_sheet::{course_project, render_course_sheet};
    use super::*;
    use crate::courses::layout_for;
    use crate::sheet::LogoCache;

    /// A layout too small for the box next to the course (as in the placement tests), with `rows`.
    fn crowded(rows: &str) -> String {
        format!(
            "[[layouts]]\nid = \"small\"\npage_mm = [60.0, 70.0]\norientation = \"landscape\"\nnorth_lines = \"never\"\n\
             map_frame = {{ margin_mm = 8.0 }}\n{rows}"
        )
    }

    const BACK_ROW: &str =
        "[[description_placements]]\ncourse = \"Kurz\"\nat = \"auto\"\nfallback = \"back\"\n";

    fn pair(body: &str) -> (RenderedPage, SheetReport, RenderedPage, SheetReport) {
        let (_dir, project, map, mut courses) = course_project(body);
        as_ppen(&mut courses);
        let course = courses
            .event
            .courses
            .iter()
            .find(|c| c.name == "Kurz")
            .unwrap();
        let layout = layout_for(&project.project, "Kurz").0;
        let (front, front_report) =
            render_course_sheet(&project, &map, &courses, course, layout, &LogoCache::new())
                .unwrap();
        let (back, back_report) =
            render_description_back(&project, &map, &courses, course, layout, &front_report)
                .unwrap();
        (front, front_report, back, back_report)
    }

    #[test]
    fn the_back_page_holds_the_box_and_the_credit_line() {
        let (front, front_report, back, report) = pair(&crowded(BACK_ROW));
        assert!(front_report.back_page);
        assert_eq!(back.page_mm, front.page_mm);
        assert!(back.primitives.is_empty());
        assert!(!back.sheet.is_empty());
        let d = report.description.as_ref().unwrap();
        // Upper left inside the layout's margin, at the standard size.
        assert_eq!(d.rect.min, (8.0, 8.0));
        assert_eq!(d.cell_mm, 6.0);
        let ids: Vec<&str> = report.elements.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, [DESCRIPTION_ID, FOOTER_ID]);
        assert!(!report.back_page);
    }

    #[test]
    fn the_front_has_no_box_and_the_box_is_not_cut_off() {
        let (_front, front_report, back, report) = pair(&crowded(BACK_ROW));
        assert!(front_report.description.is_none());
        assert!(back.sheet.len() > 1);
        // On the 70 x 60 mm page the box keeps its 6 mm cells and stays inside the 8 mm margin on every side.
        let d = report.description.as_ref().unwrap();
        assert!(
            d.rect.max.0 <= 70.0 - 8.0 && d.rect.max.1 <= 60.0 - 8.0,
            "{:?}",
            d.rect
        );
        assert!(
            !report
                .notes
                .iter()
                .any(|n| matches!(n, SheetNote::ElementOutsidePage { .. })),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn a_tall_box_stays_above_a_credit_line_inside_the_margin() {
        // A 4 mm margin is too narrow for the credit line below it, so the line sits inside at the bottom. On a page
        // 40 mm high the 6 mm box does not fit above it; the ladder goes down until one does.
        let rows = format!("[print]\nmin_cell_mm = 4.0\n{BACK_ROW}");
        let body = format!(
            "{rows}[[layouts]]\nid = \"small\"\npage_mm = [40.0, 70.0]\norientation = \"landscape\"\n\
             north_lines = \"never\"\nmap_frame = {{ margin_mm = 4.0 }}\n"
        );
        let (_, front_report, _, report) = pair(&body);
        assert!(front_report.back_page, "{:?}", front_report.notes);
        let d = report.description.as_ref().unwrap();
        let footer = report
            .elements
            .iter()
            .find(|(id, _)| id == FOOTER_ID)
            .unwrap()
            .1;
        assert!(footer.min.1 < 40.0 - 4.0, "{footer:?}");
        assert!(d.cell_mm < 6.0, "{d:?}");
        assert!(!overlap(d.rect, footer), "{:?} {footer:?}", d.rect);
        assert!(
            !report
                .notes
                .iter()
                .any(|n| matches!(n, SheetNote::DescriptionCoversElement { .. })),
            "{:?}",
            report.notes
        );
        // Too low even for 4 mm cells: the box keeps the smallest size, and the note names the credit line.
        let low = body.replace("[40.0, 70.0]", "[30.0, 70.0]");
        let (_, _, _, report) = pair(&low);
        assert_eq!(report.description.as_ref().unwrap().cell_mm, 4.0);
        assert!(
            report.notes.contains(&SheetNote::DescriptionCoversElement {
                course: "Kurz".into(),
                id: FOOTER_ID.into(),
            }),
            "{:?}",
            report.notes
        );
    }
}
