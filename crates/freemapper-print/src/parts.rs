// SPDX-License-Identifier: AGPL-3.0-or-later

//! Course parts on the print side: a course with map exchanges prints as one sheet per part. The cutting is
//! [`crate::course::course_parts`]; this module decides which courses are cut, bounds the copies, and finds the
//! courses of the event by name. A part is an ordinary [`Course`] whose [`Course::part`] is set, named
//! `<course>-<n>`.

use crate::course::model::{MAX_TOTAL_POINTS, MAX_TOTAL_TEXT_BYTES};
use crate::course::{
    Control, ControlKind, Course, CourseError, FittedEvent, PartData, SourceFormat, Stop,
    course_parts, part_count, share_part_specials,
};
use crate::courses::{LoadedCourses, RowTable, row_key_in};
use crate::numbers::sheet_budget;
use crate::omap::MapCoord;
use crate::overprint::control_count;
use crate::project::{Project, RowKey};
use crate::sheet::course_length_m;
use crate::variations::CourseVariations;

/// Most parts of one course that print; a course with more prints whole ([`PartNote::TooMany`]).
pub const MAX_PARTS_PER_COURSE: usize = 50;
/// Most parts that print in one run, over all courses together. A course whose parts no longer fit prints whole
/// ([`PartNote::TooMany`]); the courses are taken in event order.
pub const MAX_PRINTED_PARTS: usize = 2_000;

/// A course that prints in parts.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitCourse {
    /// The course that was cut (`X`, or the variation `Gabel A`).
    pub course: String,
    /// The course whose project rows apply (`X`, or `Gabel`).
    pub settings: String,
    /// The names of the parts in running order (`X-1`, `X-2`).
    pub parts: Vec<String>,
}

/// A remark about the parts of the courses.
#[derive(Debug, Clone, PartialEq)]
pub enum PartNote {
    /// `course` prints in `parts` parts, in these files.
    Parts {
        course: String,
        parts: usize,
        files: Vec<String>,
    },
    /// `course` has `parts` parts, more than [`MAX_PARTS_PER_COURSE`], or more than [`MAX_PRINTED_PARTS`] leaves; it
    /// prints whole.
    TooMany { course: String, parts: usize },
    /// The parts `front` and `back` of `course` share a sheet of paper and have different pages.
    FlipPageDiffers {
        course: String,
        front: u32,
        back: u32,
    },
    /// The map flip before `part` follows another one, so `part` begins a new sheet of paper.
    FlipThirdSide { course: String, part: u32 },
    /// A row of `table` names a part that `course` does not print.
    StaleRow {
        table: RowTable,
        course: String,
        part: Option<u32>,
    },
}

impl PartNote {
    /// Information only: it does not count for `check`'s exit code.
    pub fn is_info(&self) -> bool {
        matches!(self, Self::Parts { .. })
    }

    /// The course the note is about.
    pub fn course(&self) -> &str {
        match self {
            Self::Parts { course, .. }
            | Self::TooMany { course, .. }
            | Self::FlipPageDiffers { course, .. }
            | Self::FlipThirdSide { course, .. }
            | Self::StaleRow { course, .. } => course,
        }
    }
}

/// What the parts of one run may take.
struct Limits {
    /// Parts that print.
    parts: usize,
    /// Points of the event and of all parts together, as [`crate::course::model::CourseEvent::points`] counts them.
    points: usize,
    /// Bytes of part names in the special objects.
    text: usize,
}

/// Puts the parts of every course that has map exchanges in the place of the course, unless its assignment says
/// `split = false`, and lets the special objects apply to them. Courses from IOF XML are not cut. Each part has the
/// length of its whole course, measured at 1:`map_scale` when the file gives none.
///
/// The points of the parts are paid from what `event` leaves of `MAX_TOTAL_POINTS`, their names in the special
/// objects from one `MAX_TOTAL_TEXT_BYTES`; an overrun is [`CourseError::Limit`], and `event` is then unusable.
pub(crate) fn split_courses(
    project: &Project,
    event: &mut FittedEvent,
    variations: &[CourseVariations],
    data: &PartData,
    map_scale: u32,
) -> Result<(Vec<SplitCourse>, Vec<PartNote>), CourseError> {
    let limits = Limits {
        parts: MAX_PRINTED_PARTS,
        points: MAX_TOTAL_POINTS,
        text: MAX_TOTAL_TEXT_BYTES,
    };
    split_within(project, event, variations, data, map_scale, limits)
}

fn split_within(
    project: &Project,
    event: &mut FittedEvent,
    variations: &[CourseVariations],
    data: &PartData,
    map_scale: u32,
    mut left: Limits,
) -> Result<(Vec<SplitCourse>, Vec<PartNote>), CourseError> {
    let (mut split, mut notes) = (Vec::new(), Vec::new());
    if event.source.format != SourceFormat::PurplePen {
        return Ok((split, notes));
    }
    let max_points = left.points;
    left.points = max_points.saturating_sub(event.points());
    let too_many_points = || {
        CourseError::Limit(format!(
            "more than {max_points} points, gaps and special points in all courses and their parts together"
        ))
    };
    let mut printed = Vec::with_capacity(event.courses.len());
    for course in std::mem::take(&mut event.courses) {
        let settings = row_key_in(variations, &course).course;
        let whole = project
            .own_assignment(RowKey::whole(settings))
            .is_some_and(|a| !a.split);
        let count = if whole {
            1
        } else {
            part_count(&course, &event.controls)
        };
        if count == 1 {
            printed.push(course);
            continue;
        }
        if count > MAX_PARTS_PER_COURSE || count > left.parts {
            notes.push(PartNote::TooMany {
                course: course.name.clone(),
                parts: count,
            });
            printed.push(course);
            continue;
        }
        left.parts -= count;
        let shown = course
            .id
            .and_then(|id| data.show_finish.get(&id))
            .cloned()
            .unwrap_or_default();
        // Each part that shows the finish copies its gaps, so they are counted before the copies are made. All else a
        // cut copies at most twice.
        let gaps = course.stops.last().map_or(0, |s| s.circle_gaps.len());
        if gaps.saturating_mul(shown.len().min(count)) > left.points {
            return Err(too_many_points());
        }
        let length_m = course_length_m(&course, event, map_scale);
        let mut parts = course_parts(&course, &event.controls, &shown);
        for part in &mut parts {
            part.length_m = length_m;
            left.points = left
                .points
                .checked_sub(part.points())
                .ok_or_else(too_many_points)?;
            share_part_specials(&mut event.specials, data, settings, part, &mut left.text)?;
        }
        split.push(SplitCourse {
            settings: settings.to_string(),
            parts: parts.iter().map(|p| p.name.clone()).collect(),
            course: course.name,
        });
        printed.extend(parts);
    }
    event.courses = printed;
    Ok((split, notes))
}

impl LoadedCourses {
    /// The event course `name`; a whole course wins over a part of the same name.
    pub fn course(&self, name: &str) -> Option<&Course<MapCoord>> {
        let named = || self.event.courses.iter().filter(|c| c.name == name);
        named()
            .find(|c| c.part.is_none())
            .or_else(|| named().next())
    }

    /// The sheets that `name` stands for: the whole course of that name, else all parts of the course of that name,
    /// else the part of that name. Empty for any other name, that of a variation course included.
    pub fn sheets_of(&self, name: &str) -> Vec<&Course<MapCoord>> {
        let whole = self.course(name);
        if whole.is_none_or(|c| c.part.is_some()) {
            let is_part = |c: &&Course<MapCoord>| c.part.as_ref().is_some_and(|p| p.course == name);
            let parts: Vec<_> = self.event.courses.iter().filter(is_part).collect();
            if !parts.is_empty() {
                return parts;
            }
        }
        whole.into_iter().collect()
    }

    /// The most candidate evaluations the number searches on the sheet of `course` may take ([`sheet_budget`]). A
    /// whole course gets the share it would get if no course were cut, so that its sheet does not depend on the
    /// parts of other courses.
    pub(crate) fn number_budget(&self, course: &Course<MapCoord>) -> usize {
        let sheets = self.event.courses.len();
        if course.part.is_some() {
            return sheet_budget(sheets);
        }
        let added: usize = self
            .split
            .iter()
            .map(|s| s.parts.len().saturating_sub(1))
            .sum();
        sheet_budget(sheets.saturating_sub(added))
    }
}

/// The number of controls the sheet of `course` names: for a part those of its whole course.
pub(crate) fn total_controls(course: &Course<MapCoord>, event: &FittedEvent) -> usize {
    match &course.part {
        Some(part) => part.controls,
        None => control_count(course, event),
    }
}

/// The finish a part shows besides its own stops. It has no leg, no number and no description row.
pub(crate) fn shown_finish<P>(course: &Course<P>) -> Option<&Stop> {
    course.part.as_ref()?.finish.as_ref()
}

/// Whether stop `i` of `course` at `control` is an exchange point of its own that ends a part. Nothing is drawn
/// there but the end of the route to it.
pub(crate) fn is_hidden_end<P>(course: &Course<P>, i: usize, control: &Control<P>) -> bool {
    let ends = |p: &crate::course::CoursePart| p.ends_at_exchange && i + 1 == course.stops.len();
    course.part.as_ref().is_some_and(ends) && control.kind != ControlKind::Control
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::fit::FitOptions;
    use crate::course::{fit, read_ppen, read_ppen_parts};
    use crate::numbers::{MAX_EVALUATIONS_PER_FILE, MAX_EVALUATIONS_PER_SHEET};
    use crate::project::{SheetLang, starter};
    use crate::scale::MapKind;

    const FIXTURE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/courses/luebeck-parts.ppen"
    );

    /// The fixture `text` read and fitted, its part data, and a project without rows.
    fn uncut(text: &str) -> (Project, FittedEvent, PartData) {
        let map = crate::omap::read::read_map_file(std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/maps/luebeck.omap"
        )))
        .unwrap();
        let options = FitOptions {
            y_axis: None,
            check_georef: true,
        };
        let raw = read_ppen(text.as_bytes()).unwrap();
        let event = fit(raw, &map, &options).unwrap().event;
        let data = read_ppen_parts(text.as_bytes()).unwrap();
        let project = starter("T", "m.omap".into(), MapKind::Sprint, 4000, SheetLang::En);
        (project, event, data)
    }

    /// Cuts the fixture `text` within `limits`; the courses of the event after it, or the error.
    fn cut(text: &str, limits: Limits) -> Result<(Vec<String>, Vec<PartNote>), String> {
        let (project, mut event, data) = uncut(text);
        let (_, notes) = split_within(&project, &mut event, &[], &data, 4000, limits)
            .map_err(|e| e.to_string())?;
        Ok((event.courses.into_iter().map(|c| c.name).collect(), notes))
    }

    fn limits(parts: usize, points: usize, text: usize) -> Limits {
        Limits {
            parts,
            points,
            text,
        }
    }

    #[test]
    fn a_course_whose_parts_no_longer_fit_prints_whole() {
        let text = std::fs::read_to_string(FIXTURE).unwrap();
        // Wechsel and Wende take 4 of 6, Dreifach has 3, Doppelwende too.
        let (names, notes) = cut(&text, limits(6, usize::MAX, usize::MAX)).unwrap();
        assert_eq!(
            names,
            [
                "Wechsel-1",
                "Wechsel-2",
                "Wende-1",
                "Wende-2",
                "Dreifach",
                "Doppelwende",
                "Wechsel-2"
            ]
        );
        let too_many = |course: &str| PartNote::TooMany {
            course: course.into(),
            parts: 3,
        };
        assert_eq!(notes, [too_many("Dreifach"), too_many("Doppelwende")]);
        // Exactly enough for Dreifach.
        let (names, notes) = cut(&text, limits(7, usize::MAX, usize::MAX)).unwrap();
        assert_eq!(
            names[4..],
            [
                "Dreifach-1",
                "Dreifach-2",
                "Dreifach-3",
                "Doppelwende",
                "Wechsel-2"
            ]
        );
        assert_eq!(notes, [too_many("Doppelwende")]);
    }

    #[test]
    fn the_parts_are_paid_from_the_points_that_are_left() {
        // Wende with a bend on the leg 31 to 36, which its first part runs.
        let text = std::fs::read_to_string(FIXTURE).unwrap().replace(
            "  <special-object id=\"1\"",
            "  <leg id=\"1\" start-control=\"2\" end-control=\"8\">\n    <bends>\n      \
             <location x=\"0\" y=\"-50\" />\n    </bends>\n  </leg>\n  <special-object id=\"1\"",
        );
        let (_, event, _) = uncut(&text);
        let whole = event.points();
        assert!(cut(&text, limits(99, whole + 1, usize::MAX)).is_ok());
        let err = cut(&text, limits(99, whole, usize::MAX)).unwrap_err();
        assert!(err.contains(&format!("more than {whole} points")), "{err}");
    }

    #[test]
    fn the_gaps_of_a_shown_finish_are_counted_before_the_copies() {
        let from = "<name>Dreifach</name>";
        let text = std::fs::read_to_string(FIXTURE).unwrap().replace(
            from,
            &format!(
                "{from}<part-options part=\"0\" show-finish=\"true\" />\
                 <part-options part=\"1\" show-finish=\"true\" />"
            ),
        );
        let (project, mut event, data) = uncut(&text);
        let dreifach = event.courses.iter_mut().find(|c| c.name == "Dreifach");
        dreifach.unwrap().stops.last_mut().unwrap().circle_gaps = vec![(0.0, 10.0); 5];
        // Each of the three parts has the gaps: two as the shown finish, the last as its stop.
        let enough = event.points() + 15;
        let run = |points| {
            let mut event = event.clone();
            split_within(
                &project,
                &mut event,
                &[],
                &data,
                4000,
                limits(99, points, usize::MAX),
            )
            .is_ok()
        };
        assert!(run(enough));
        assert!(!run(enough - 1));
        assert!(!run(enough - 6));
    }

    #[test]
    fn the_names_in_the_special_objects_are_paid_for() {
        let text = std::fs::read_to_string(FIXTURE).unwrap();
        // Both objects of Wechsel are limited to one part, so two names are added.
        let cost = 2 * ("Wechsel\u{1F}1".len() + size_of::<String>());
        assert!(cut(&text, limits(99, usize::MAX, cost)).is_ok());
        let err = cut(&text, limits(99, usize::MAX, cost - 1)).unwrap_err();
        assert!(err.contains("part names"), "{err}");
    }

    #[test]
    fn a_course_from_iof_xml_is_not_cut() {
        let text = std::fs::read_to_string(FIXTURE).unwrap();
        let (project, mut event, data) = uncut(&text);
        event.source.format = SourceFormat::IofXml;
        let before = event.clone();
        let (split, notes) = split_courses(&project, &mut event, &[], &data, 4000).unwrap();
        assert!(split.is_empty() && notes.is_empty());
        assert_eq!(event, before);
    }

    #[test]
    fn a_whole_course_searches_as_much_as_without_parts() {
        let (_dir, _project, _map, mut courses) =
            crate::sheet::course_sheet::course_project("[[layouts]]\nid = \"a\"\n");
        let whole = courses.event.courses[0].clone();
        let mut part = whole.clone();
        part.part = Some(crate::course::CoursePart {
            course: whole.name.clone(),
            number: 1,
            count: 50,
            first_stop: 0,
            controls: 0,
            ends_at_exchange: false,
            ends_with_flip: false,
            finish: None,
        });
        // 100 courses, of which four print in 50 parts each.
        courses.event.courses = vec![whole.clone(); 96 + 200];
        courses.split = vec![
            SplitCourse {
                course: "X".into(),
                settings: "X".into(),
                parts: vec![String::new(); 50],
            };
            4
        ];
        assert_eq!(courses.number_budget(&whole), MAX_EVALUATIONS_PER_SHEET);
        assert_eq!(courses.number_budget(&part), MAX_EVALUATIONS_PER_FILE / 296);
    }
}
