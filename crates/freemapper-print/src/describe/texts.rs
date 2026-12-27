// SPDX-License-Identifier: AGPL-3.0-or-later

//! The description texts of the course file, looked up for one course of the event, variations included (ADR 0097).

use std::collections::BTreeMap;

use crate::course::extras::StopExtras;
use crate::course::{ControlTexts, Course, DescriptionKind, DescriptionTexts};
use crate::project::DescriptionContent;

/// The description texts of the course file; empty for a file without any, and for every IOF XML file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FileDescriptions {
    pub texts: DescriptionTexts,
    /// The course-control of each stop of a printed variation, by the variation's name. A course without forks or
    /// loops has its own in `texts`.
    pub variations: BTreeMap<String, Vec<i64>>,
    /// Why the texts could not be read; then the rest is empty.
    pub not_read: Option<String>,
}

impl FileDescriptions {
    /// What the course file wants the description of `course` to show.
    pub fn kind<C>(&self, course: &Course<C>) -> DescriptionKind {
        course
            .id
            .and_then(|id| self.texts.kinds.get(&id))
            .copied()
            .unwrap_or_default()
    }

    /// Whether the file has any text for a control or a visit; Purple Pen can write empty ones, which say nothing.
    pub fn any(&self) -> bool {
        self.texts
            .controls
            .keys()
            .any(|code| self.has_control(code))
            || self.texts.visits.values().any(says_something)
    }

    /// Whether the control `code` has a text of its own that is not empty.
    pub fn has_control(&self, code: &str) -> bool {
        self.control(code)
            .is_some_and(|t| filled(&t.description) || filled(&t.before) || filled(&t.after))
    }

    /// Whether the visit at stop `stop` of `course` has a text line that is not empty.
    pub fn has_visit<C>(&self, course: &Course<C>, stop: usize) -> bool {
        self.visit(course, stop).is_some_and(says_something)
    }

    /// The own texts of the control `code`.
    pub fn control(&self, code: &str) -> Option<&ControlTexts> {
        self.texts.controls.get(code)
    }

    /// The text lines of the visit at stop `stop` of `course`. A part looks them up in the course it was cut from.
    pub fn visit<C>(&self, course: &Course<C>, stop: usize) -> Option<&StopExtras> {
        let (uncut, stop) = match &course.part {
            Some(part) => (&part.course, part.first_stop + stop),
            None => (&course.name, stop),
        };
        let visits = course
            .id
            .and_then(|id| self.texts.stops.get(&id))
            .or_else(|| self.variations.get(uncut))?;
        self.texts.visits.get(visits.get(stop)?)
    }
}

fn filled(text: &Option<String>) -> bool {
    text.as_ref().is_some_and(|t| !t.is_empty())
}

fn says_something(visit: &StopExtras) -> bool {
    filled(&visit.text_before) || filled(&visit.text_after)
}

/// The form of a description box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoxShape {
    pub kind: DescriptionKind,
    /// Columns the rows are spread over, at least 1.
    pub columns: u8,
}

impl Default for BoxShape {
    fn default() -> Self {
        BoxShape {
            kind: DescriptionKind::Symbols,
            columns: 1,
        }
    }
}

impl DescriptionContent {
    /// The form to print when the course file asks for `file`.
    pub fn kind(self, file: DescriptionKind) -> DescriptionKind {
        match self {
            DescriptionContent::CourseFile => file,
            DescriptionContent::Symbols => DescriptionKind::Symbols,
            DescriptionContent::Text => DescriptionKind::Text,
            DescriptionContent::SymbolsAndText => DescriptionKind::SymbolsAndText,
        }
    }
}
