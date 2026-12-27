// SPDX-License-Identifier: AGPL-3.0-or-later

//! `check`: every sheet the project prints, drawn in memory, with its notes.

use std::path::PathBuf;

use freemapper_print::courses::{LoadedCourses, layout_for};
use freemapper_print::export::{course_sheet_reports, sheet_report};
use freemapper_print::omap::MapDocument;
use freemapper_print::project::{LayoutSpec, LoadedProject};
use freemapper_print::sheet::{LogoCache, SheetNote, course_event_notes};
use freemapper_print::variations::CourseVariations;
use serde::Serialize;

use super::{Notice, OpError, Sheet, load_project, part_fields, read_courses, read_map};

/// What to check.
#[derive(Debug, Clone)]
pub struct CheckArgs {
    /// The project file or its folder.
    pub project: PathBuf,
}

/// The sheets of a project and their notes.
#[derive(Debug, Serialize)]
pub struct CheckResult {
    /// The scale of the map file (the `1:n` the sheets are measured against).
    pub map_scale: u32,
    /// What the import of the map file left out (an OCAD file); empty for an `.omap`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub map_file: Vec<Notice>,
    /// The notes of the course file as a whole; `None` when the project names no course file.
    pub course_file: Option<Vec<Notice>>,
    /// One sheet per course of the course file, in file order; empty without a course file.
    pub courses: Vec<SheetCheck>,
    /// One sheet per layout without a course, as `export --layout` writes it, in file order.
    pub layouts: Vec<SheetCheck>,
    /// The courses with forks or loops the reader can walk, in file order: how many variations each has, the first
    /// codes and the codes that print. Empty without a course file.
    pub variations: Vec<CourseVariations>,
}

impl CheckResult {
    /// A note of the course file asks the user to look.
    pub fn course_file_needs_attention(&self) -> bool {
        self.course_file
            .iter()
            .flatten()
            .any(|n| n.severity() != super::note::Severity::Info)
    }

    /// A note of the import of the map file asks the user to look (an info note does not).
    pub fn map_file_needs_attention(&self) -> bool {
        self.map_file
            .iter()
            .any(|n| n.severity() != super::note::Severity::Info)
    }
}

/// One sheet of `check`: drawn with its notes, or the error that stopped it.
#[derive(Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum SheetCheck {
    Drawn(Sheet),
    Failed {
        course: Option<String>,
        /// As in [`Sheet`].
        #[serde(skip_serializing_if = "Option::is_none")]
        base_course: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        part: Option<u32>,
        layout: String,
        /// A note of kind `sheet_failed` that says why.
        error: Notice,
    },
}

impl SheetCheck {
    /// A sheet that cannot be drawn needs a look too.
    pub fn needs_attention(&self) -> bool {
        match self {
            SheetCheck::Drawn(sheet) => sheet.needs_attention,
            SheetCheck::Failed { .. } => true,
        }
    }
}

/// Checks the project: with a course file every course on its layout, then every layout sheet without a
/// course; without one, every layout. A sheet that cannot be drawn does not stop the others.
pub fn check(args: &CheckArgs) -> Result<CheckResult, OpError> {
    let loaded = load_project(&args.project)?;
    let map = read_map(&loaded.map_path())?;
    let courses = read_courses(&loaded, &map)?;
    // One logo cache for all sheets: each logo file is decoded once.
    let logos = LogoCache::new();
    let mut result = CheckResult {
        map_scale: map.georef.scale_denominator,
        map_file: Notice::map_file(&map, &loaded.map_path(), loaded.project.map.kind),
        course_file: None,
        courses: Vec::new(),
        layouts: Vec::new(),
        variations: Vec::new(),
    };
    if let Some(courses) = &courses {
        result.course_file = Some(course_file_notes(courses));
        result.variations = courses.variations.clone();
        result.courses = check_courses(&loaded, &map, courses, &logos);
    }
    result.layouts = loaded
        .project
        .layouts
        .iter()
        .map(|layout| check_layout(&loaded, &map, layout, &logos))
        .collect();
    Ok(result)
}

/// The notes of the course file as a whole.
pub fn course_file_notes(courses: &LoadedCourses) -> Vec<Notice> {
    file_notices(course_event_notes(courses))
}

/// `notes` of the course file as a whole.
pub(super) fn file_notices(notes: Vec<SheetNote>) -> Vec<Notice> {
    notes.into_iter().map(|n| Notice::sheet(None, n)).collect()
}

/// The sheet of `layout` without a course. The PDF is made in memory only: the font check needs it.
pub fn check_layout(
    loaded: &LoadedProject,
    map: &MapDocument,
    layout: &LayoutSpec,
    logos: &LogoCache,
) -> SheetCheck {
    match sheet_report(loaded, map, layout, logos) {
        Ok(report) => SheetCheck::Drawn(Sheet::new(
            None,
            layout,
            report,
            loaded.project.map.kind,
            map.georef.scale_denominator,
        )),
        Err(error) => SheetCheck::Failed {
            course: None,
            base_course: None,
            part: None,
            layout: layout.id.clone(),
            error: Notice::failed(None, error),
        },
    }
}

/// The sheet of each course on its layout.
fn check_courses(
    loaded: &LoadedProject,
    map: &MapDocument,
    courses: &LoadedCourses,
    logos: &LogoCache,
) -> Vec<SheetCheck> {
    let all: Vec<_> = courses.event.courses.iter().collect();
    course_sheet_reports(loaded, map, courses, &all, logos)
        .map(|(course, sheet)| {
            let key = courses.row_key(course);
            match sheet {
                Ok((layout, report)) => SheetCheck::Drawn(Sheet::new(
                    Some((&course.name, key)),
                    layout,
                    report,
                    loaded.project.map.kind,
                    map.georef.scale_denominator,
                )),
                Err(error) => {
                    let (base_course, part) = part_fields(key);
                    SheetCheck::Failed {
                        course: Some(course.name.clone()),
                        base_course,
                        part,
                        layout: layout_for(&loaded.project, key).0.id.clone(),
                        error: Notice::failed(Some(&course.name), error),
                    }
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::viktoriapark;

    fn kinds(sheet: &SheetCheck) -> Vec<&'static str> {
        match sheet {
            SheetCheck::Drawn(s) => s.notes.iter().map(Notice::kind).collect(),
            SheetCheck::Failed { .. } => vec!["failed"],
        }
    }

    #[test]
    fn check_lists_the_variation_courses_with_their_choice() {
        use crate::ops::testing::{variations_copy, variations_row};
        let dir = variations_copy(
            "luebeck-variations.ppen",
            false,
            &variations_row("Gabel", &["B"]),
        );
        let result = check(&CheckArgs {
            project: dir.path().to_path_buf(),
        })
        .unwrap();
        let summary: Vec<_> = result
            .variations
            .iter()
            .map(|v| {
                (
                    v.course.as_str(),
                    v.count,
                    v.first_codes.len(),
                    v.chosen.clone(),
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                ("Gabel", 2, 2, vec!["B".to_string()]),
                ("Schleife", 6, 6, Vec::new())
            ]
        );
        let sheets: Vec<_> = result
            .courses
            .iter()
            .map(|s| match s {
                SheetCheck::Drawn(s) => s.course.clone().unwrap(),
                SheetCheck::Failed { course, .. } => course.clone().unwrap(),
            })
            .collect();
        assert_eq!(sheets, ["Kurz", "Gabel B"]);
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["variations"][0]["chosen"], serde_json::json!(["B"]));
        assert!(json["variations"][0].get("controls").is_none());
    }

    #[test]
    fn viktoriapark_has_one_course_and_one_layout_sheet_without_notes_that_count() {
        let result = check(&CheckArgs {
            project: viktoriapark(),
        })
        .unwrap();
        assert_eq!(result.map_scale, 4000);
        let file: Vec<_> = result
            .course_file
            .as_ref()
            .unwrap()
            .iter()
            .map(Notice::kind)
            .collect();
        assert_eq!(file, ["fit_georef_skipped"]);
        assert!(!result.course_file_needs_attention());
        assert_eq!(result.courses.len(), 1);
        let SheetCheck::Drawn(course) = &result.courses[0] else {
            panic!("the course sheet is drawn");
        };
        assert_eq!(course.course.as_deref(), Some("Training"));
        assert_eq!(course.layout, "a4-4000");
        assert_eq!(kinds(&result.courses[0]), ["map_cropped"]);
        assert_eq!(
            kinds(&result.layouts[0]),
            [
                "map_cropped",
                "course_placeholder_not_filled",
                "course_placeholder_not_filled"
            ]
        );
        assert!(
            result
                .courses
                .iter()
                .chain(&result.layouts)
                .all(|s| !s.needs_attention())
        );
        // Serialised: the outcome as a tag, the notes as kind, severity and course.
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["courses"][0]["outcome"], "drawn");
        assert_eq!(json["courses"][0]["notes"][0]["kind"], "map_cropped");
        assert_eq!(json["courses"][0]["notes"][0]["severity"], "info");
        assert_eq!(json["courses"][0]["notes"][0]["course"], "Training");
        assert_eq!(
            json["layouts"][0]["notes"][0]["course"],
            serde_json::Value::Null
        );
    }
}
