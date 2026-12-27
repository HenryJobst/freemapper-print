// SPDX-License-Identifier: AGPL-3.0-or-later

//! The placeholders `$(…)` in the text objects of a Purple Pen file, filled for one course sheet as
//! `CourseFormatter.ExpandText` does (ADR 0098). The `{…}` placeholders of the sheet elements are
//! [`super::placeholders`].

use std::borrow::Cow;
use std::path::Path;

use super::SheetNote;
use super::placeholders::group_thousands;
use crate::course::Special;
use crate::course::model::{Course, FittedEvent};
use crate::courses::LoadedCourses;
use crate::describe::DescriptionHeader;
use crate::omap::MapCoord;
use crate::overprint::applies;
use crate::project::LoadedProject;

/// What a placeholder starts with; it ends with `)`.
const OPEN: &str = "$(";
/// Longest name between the parentheses that counts as a placeholder.
const MAX_NAME_CHARS: usize = 40;
/// Most bytes of values one sheet inserts; a placeholder whose value no longer fits stays as written.
const MAX_INSERTED_BYTES: usize = 100_000;
/// Most names one note lists.
const MAX_NAMES: usize = 50;

/// What is wrong with the placeholders a [`SheetNote::CourseTextPlaceholder`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceholderProblem {
    /// Purple Pen has no such placeholder; it prints as written.
    Unknown,
    /// The course file has no value, so it prints empty. Informs only.
    NoValue,
    /// Team or leg of a relay: a sheet belongs to a variation, so dashes print. Informs only.
    Relay,
}

/// What the placeholders stand for on one course sheet. An empty string is a value the file does not give.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct CourseTextValues {
    pub event_title: String,
    /// The course, for a printed variation without its code.
    pub course_name: String,
    pub variation: String,
    /// The number of the part; empty for a whole course.
    pub part: String,
    pub length_km: String,
    pub climb_m: String,
    pub class_list: String,
    pub print_scale: String,
    pub file_name: String,
    pub map_file_name: String,
}

/// What prints for one placeholder.
enum Filling<'a> {
    Value(&'a str),
    /// Prints this instead of a value, and the note says so.
    Noted(&'a str, PlaceholderProblem),
}

/// `value`, noted when it is empty.
fn needed(value: &str) -> Filling<'_> {
    if value.is_empty() {
        Filling::Noted("", PlaceholderProblem::NoValue)
    } else {
        Filling::Value(value)
    }
}

impl CourseTextValues {
    /// The values of the sheet of `course` at the scale 1:`print_scale`. `header` has the length and climb of the
    /// control description.
    pub(super) fn new(
        project: &LoadedProject,
        courses: &LoadedCourses,
        course: &Course<MapCoord>,
        header: &DescriptionHeader,
        print_scale: u32,
    ) -> Self {
        // `|` breaks the line in a title of Purple Pen; in a text it is a space.
        let one_line = |t: &Option<String>| t.as_deref().unwrap_or_default().replace('|', " ");
        let file_name = |p: &Path| {
            p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let base = courses.row_key(course).course;
        let part = course.part.as_ref();
        let uncut = part.map_or(&course.name, |p| &p.course);
        let sources = &project.project.sources;
        CourseTextValues {
            event_title: one_line(&courses.event.source.event_name),
            course_name: base.to_string(),
            variation: uncut
                .strip_prefix(base)
                .map(|code| code.trim_start().to_string())
                .unwrap_or_default(),
            part: part.map(|p| p.number.to_string()).unwrap_or_default(),
            length_km: header.length_km.clone(),
            climb_m: header.climb_m.clone(),
            class_list: one_line(&course.secondary_title),
            print_scale: format!("1:{}", group_thousands(print_scale)),
            file_name: sources
                .courses
                .as_deref()
                .map(file_name)
                .unwrap_or_default(),
            map_file_name: file_name(&sources.map),
        }
    }

    /// What prints for the placeholder `name`; `None` when Purple Pen has none of that name.
    fn get(&self, name: &str) -> Option<Filling<'_>> {
        Some(match name {
            "EventTitle" => needed(&self.event_title),
            "CourseName" => Filling::Value(&self.course_name),
            "Variation" => Filling::Value(&self.variation),
            "CourseLength" => needed(&self.length_km),
            "CourseClimb" => needed(&self.climb_m),
            "ClassList" => needed(&self.class_list),
            "PrintScale" => Filling::Value(&self.print_scale),
            "CoursePart" => Filling::Value(&self.part),
            "FileName" => Filling::Value(&self.file_name),
            "MapFileName" => Filling::Value(&self.map_file_name),
            "RelayTeam" => Filling::Noted("--", PlaceholderProblem::Relay),
            "RelayLeg" => Filling::Noted("-", PlaceholderProblem::Relay),
            _ => return None,
        })
    }
}

/// The placeholders of one sheet that are noted, each once in order of appearance, and the bytes left for values.
struct Tally {
    names: [(PlaceholderProblem, Vec<String>); 3],
    bytes_left: usize,
}

impl Tally {
    fn new() -> Self {
        use PlaceholderProblem::{NoValue, Relay, Unknown};
        Tally {
            names: [Unknown, NoValue, Relay].map(|p| (p, Vec::new())),
            bytes_left: MAX_INSERTED_BYTES,
        }
    }

    fn note(&mut self, problem: PlaceholderProblem, name: &str) {
        for (p, names) in &mut self.names {
            let written = || format!("$({name})");
            if *p == problem && names.len() < MAX_NAMES && !names.contains(&written()) {
                names.push(written());
            }
        }
    }

    /// `text` with its placeholders filled.
    fn fill(&mut self, text: &str, values: &CourseTextValues) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find(OPEN) {
            out.push_str(&rest[..at]);
            let after = &rest[at + OPEN.len()..];
            let Some(name) = placeholder_name(after) else {
                out.push_str(OPEN);
                rest = after;
                continue;
            };
            let value = match values.get(name) {
                Some(Filling::Value(value)) => Some(value),
                Some(Filling::Noted(value, problem)) => {
                    self.note(problem, name);
                    Some(value)
                }
                None => {
                    self.note(PlaceholderProblem::Unknown, name);
                    None
                }
            };
            match value.filter(|v| v.len() <= self.bytes_left) {
                Some(value) => {
                    self.bytes_left -= value.len();
                    out.push_str(value);
                }
                None => {
                    out.push_str(OPEN);
                    out.push_str(name);
                    out.push(')');
                }
            }
            rest = &after[name.len() + 1..];
        }
        out.push_str(rest);
        out
    }
}

/// The name at the start of `after`, the text behind `$(`: up to the next `)`, without whitespace or another `(`.
fn placeholder_name(after: &str) -> Option<&str> {
    let mut chars = after.char_indices();
    let (end, _) = chars
        .by_ref()
        .take(MAX_NAME_CHARS + 1)
        .find(|(_, c)| *c == ')' || *c == '(' || c.is_whitespace())?;
    (end > 0 && after[end..].starts_with(')')).then(|| &after[..end])
}

/// `event` with the placeholders of the texts on the sheet of `course` filled, and what could not be filled. The texts
/// are those that apply to `filter`, the course's [`Course::filter_name`]. A value is not searched for placeholders
/// again. Without a placeholder the event is not copied.
pub(super) fn fill_course_texts<'a>(
    event: &'a FittedEvent,
    course: &str,
    filter: &str,
    values: &CourseTextValues,
) -> (Cow<'a, FittedEvent>, Vec<SheetNote>) {
    let mut event = Cow::Borrowed(event);
    let mut tally = Tally::new();
    for i in 0..event.specials.len() {
        let filled = match &event.specials[i] {
            Special::Text { text, courses, .. }
                if text.contains(OPEN) && applies(courses, filter) =>
            {
                tally.fill(text, values)
            }
            _ => continue,
        };
        if let Special::Text { text, .. } = &mut event.to_mut().specials[i] {
            *text = filled;
        }
    }
    let notes = tally
        .names
        .into_iter()
        .filter(|(_, names)| !names.is_empty())
        .map(|(problem, names)| SheetNote::CourseTextPlaceholder {
            course: course.to_string(),
            problem,
            names,
        })
        .collect();
    (event, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::CourseFilter;
    use crate::course::model::{CourseSource, SourceFormat};

    fn values() -> CourseTextValues {
        CourseTextValues {
            event_title: "Stadt-OL".into(),
            course_name: "Gabel".into(),
            variation: "AB".into(),
            part: "2".into(),
            length_km: "3,4".into(),
            climb_m: "85".into(),
            class_list: "D21 H21".into(),
            print_scale: "1:4000".into(),
            file_name: "bahnen.ppen".into(),
            map_file_name: "karte.omap".into(),
        }
    }

    fn event(texts: &[(&str, CourseFilter)]) -> FittedEvent {
        FittedEvent {
            controls: Vec::new(),
            courses: Vec::new(),
            specials: texts
                .iter()
                .map(|(text, courses)| Special::Text {
                    id: None,
                    pt: MapCoord::new(0, 0),
                    text: (*text).to_string(),
                    size_mm: 3.0,
                    courses: courses.clone(),
                })
                .collect(),
            source: CourseSource {
                format: SourceFormat::PurplePen,
                event_name: None,
                event_date: None,
                organiser: None,
                map_scale: None,
                item_scaling: None,
            },
            notes: Vec::new(),
        }
    }

    fn texts(event: &FittedEvent) -> Vec<&str> {
        event
            .specials
            .iter()
            .filter_map(|s| match s {
                Special::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// `text` on the sheet of Gabel AB, and the problems noted with their names.
    fn filled(
        text: &str,
        values: &CourseTextValues,
    ) -> (String, Vec<(PlaceholderProblem, String)>) {
        let e = event(&[(text, CourseFilter::All)]);
        let (e, notes) = fill_course_texts(&e, "Gabel AB", "Gabel AB", values);
        let notes = notes
            .into_iter()
            .map(|n| match n {
                SheetNote::CourseTextPlaceholder {
                    course,
                    problem,
                    names,
                } => {
                    assert_eq!(course, "Gabel AB");
                    (problem, names.join(" "))
                }
                other => panic!("{other:?}"),
            })
            .collect();
        (texts(&e)[0].to_string(), notes)
    }

    #[test]
    fn every_placeholder_of_purple_pen_is_filled() {
        for (name, value) in [
            ("EventTitle", "Stadt-OL"),
            ("CourseName", "Gabel"),
            ("Variation", "AB"),
            ("CourseLength", "3,4"),
            ("CourseClimb", "85"),
            ("ClassList", "D21 H21"),
            ("PrintScale", "1:4000"),
            ("CoursePart", "2"),
            ("FileName", "bahnen.ppen"),
            ("MapFileName", "karte.omap"),
        ] {
            let (text, notes) = filled(&format!("<$({name})>\n$({name})"), &values());
            assert_eq!(text, format!("<{value}>\n{value}"), "{name}");
            assert!(notes.is_empty(), "{name}: {notes:?}");
        }
    }

    #[test]
    fn relay_placeholders_print_dashes_and_are_noted() {
        let (text, notes) = filled("$(RelayTeam).$(RelayLeg) $(RelayTeam)", &values());
        assert_eq!(text, "--.- --");
        let names = "$(RelayTeam) $(RelayLeg)".to_string();
        assert_eq!(notes, [(PlaceholderProblem::Relay, names)]);
    }

    #[test]
    fn a_missing_value_prints_empty_and_is_noted() {
        let none = CourseTextValues::default();
        let (text, notes) = filled(
            "[$(EventTitle)$(CourseLength)$(CourseClimb)$(ClassList)]",
            &none,
        );
        assert_eq!(text, "[]");
        let names = "$(EventTitle) $(CourseLength) $(CourseClimb) $(ClassList)".to_string();
        assert_eq!(notes, [(PlaceholderProblem::NoValue, names)]);
        // No variation and no part are what the sheet shows.
        let (text, notes) = filled("[$(Variation)$(CoursePart)]", &none);
        assert_eq!((text.as_str(), notes.len()), ("[]", 0));
    }

    #[test]
    fn an_unknown_placeholder_stays_and_is_noted_once() {
        let (text, notes) = filled("$(Foo) $(coursename) $(Foo) $(CourseName)", &values());
        assert_eq!(text, "$(Foo) $(coursename) $(Foo) Gabel");
        let names = "$(Foo) $(coursename)".to_string();
        assert_eq!(notes, [(PlaceholderProblem::Unknown, names)]);
    }

    #[test]
    fn what_is_no_placeholder_stays_as_text() {
        let long = format!("$({})", "ä".repeat(41));
        for text in [
            "$(",
            "$()",
            "$(a b)",
            "$ (CourseName)",
            "$(CourseName",
            "5 $",
            &long,
        ] {
            assert_eq!(filled(text, &values()), (text.to_string(), Vec::new()));
        }
        assert_eq!(filled("$($(CourseName)", &values()).0, "$(Gabel");
    }

    #[test]
    fn a_value_is_not_filled_again() {
        let mut v = values();
        v.event_title = "$(CourseName) $(Foo)".into();
        let (text, notes) = filled("$(EventTitle)", &v);
        assert_eq!(text, "$(CourseName) $(Foo)");
        assert!(notes.is_empty(), "{notes:?}");
    }

    #[test]
    fn texts_of_other_courses_are_left_alone() {
        let only = |c: &str| CourseFilter::Only(vec![c.to_string()]);
        let e = event(&[
            ("$(Foo) $(CourseName)", only("Kurz")),
            ("$(CourseName)", only("Gabel AB")),
        ]);
        let (e, notes) = fill_course_texts(&e, "Gabel AB", "Gabel AB", &values());
        assert_eq!(texts(&e), ["$(Foo) $(CourseName)", "Gabel"]);
        assert!(notes.is_empty(), "{notes:?}");
    }

    #[test]
    fn nothing_is_copied_without_a_placeholder() {
        let e = event(&[("Wasser 5 $", CourseFilter::All)]);
        let (same, _) = fill_course_texts(&e, "Kurz", "Kurz", &values());
        assert!(matches!(same, Cow::Borrowed(_)));
    }

    #[test]
    fn the_values_of_a_sheet_are_bounded() {
        let mut v = values();
        v.event_title = "x".repeat(200);
        let many = "$(EventTitle)".repeat(10_000);
        let e = event(&[(&many, CourseFilter::All), (&many, CourseFilter::All)]);
        let (e, _) = fill_course_texts(&e, "Kurz", "Kurz", &v);
        let all: usize = texts(&e).iter().map(|t| t.len()).sum();
        assert!(all <= 2 * many.len() + MAX_INSERTED_BYTES, "{all}");
        assert!(texts(&e)[1].ends_with("$(EventTitle)"));
        let unknown: String = (0..200).map(|i| format!("$(x{i})")).collect();
        let (_, notes) = filled(&unknown, &v);
        assert_eq!(notes[0].1.split(' ').count(), MAX_NAMES);
    }
}
