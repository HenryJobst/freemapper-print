// SPDX-License-Identifier: AGPL-3.0-or-later

//! The back page of a course sheet whose description box found no spot (`fallback = "back"`): a white page of
//! the front's size with the box at the top left and the credit line.

use super::course_sheet::{BoxPlan, DESCRIPTION_ID, DescriptionSource, box_plan};
use super::course_sheet::{description_header, draw_box};
use super::description_size::{size_ladder, size_notes};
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

use super::course_sheet::course_length_m;

/// The back page of `course` on `layout`: the description box with cells of the start size of the course's row
/// (the ladder down to `[print] min_cell_mm` when it does not fit), its upper left corner at the layout's
/// `map_frame.margin_mm`, and the credit line. `front` is the report of the course's front sheet: its page size is
/// the back page's, and its print report is the back page's too. The report holds the notes of the back page only:
/// [`SheetNote::UnknownDescriptionSymbol`], the notes of the box size, and [`SheetNote::ElementOutsidePage`] for a
/// box that does not fit the page even at the smallest size.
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
    let plan = box_plan(project, layout, course, event);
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
    let mut notes = Vec::new();
    // The largest size of the ladder that fits inside the margin; the smallest when none does.
    let mut chosen = None;
    for cell in size_ladder(start_mm, min) {
        let drawn = draw_box(
            project,
            &source,
            map.georef.scale_denominator,
            cell,
            &mut notes,
        );
        let fits = drawn.rect.max.0 <= free.max.0 - free.min.0 + 1e-9
            && drawn.rect.max.1 <= free.max.1 - free.min.1 + 1e-9;
        chosen = Some((cell, drawn));
        if fits {
            break;
        }
    }
    let (cell, drawn) = chosen.expect("a ladder has at least one size");
    let placed = moved(drawn, free.min);
    let mut report_notes = notes;
    report_notes.extend(size_notes(&course.name, cell, min));
    if placed.rect.max.0 > page_mm.0 + 1e-9 || placed.rect.max.1 > page_mm.1 + 1e-9 {
        report_notes.push(SheetNote::ElementOutsidePage {
            id: DESCRIPTION_ID.to_string(),
        });
    }
    let mut sheet = placed.items;
    let mut elements = vec![(DESCRIPTION_ID.to_string(), placed.rect)];
    let credit = vec![crate::credit_line(project.project.event.lang).to_string()];
    if let Some(footer) = footer_block(&credit, page_box, free, 0.0) {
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
        // The box on a 70 x 60 page at 6 mm cells does not fit inside both margins, so the ladder shrinks it.
        let d = report.description.as_ref().unwrap();
        assert!(d.rect.max.0 <= 70.0 && d.rect.max.1 <= 60.0, "{:?}", d.rect);
        assert!(
            !report
                .notes
                .iter()
                .any(|n| matches!(n, SheetNote::ElementOutsidePage { .. })),
            "{:?}",
            report.notes
        );
    }
}
