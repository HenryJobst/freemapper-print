// SPDX-License-Identifier: AGPL-3.0-or-later

//! Which course an op works on: a name someone typed, which may stand for several things
//! ([`freemapper_print::parts::Named`]), or the key of one sheet, as the editor sends it.

use std::collections::HashMap;

use freemapper_print::course::{Course, variation_name};
use freemapper_print::courses::LoadedCourses;
use freemapper_print::omap::{MapCoord, MapDocument};
use freemapper_print::project::LoadedProject;
use serde::{Deserialize, Serialize};

use super::{OpError, OwnedRowKey, read_courses, read_courses_for, settings_course, sheet_course};

/// One course sheet of the project, by what it is. Its printed name does not say that: part 2 of `Wechsel` and a
/// course `Wechsel-2` share a name, and so do variation A of `Gabel` and a course with forks named `Gabel A`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SheetKey {
    /// The course in the course file, whose project rows apply; for a printed variation its course with forks or loops.
    pub course: String,
    /// The code of a printed variation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The part, from 1; `None` for a course that prints whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<u32>,
    /// A course file may hold several courses of one name: how many sheets with the three values above come before
    /// this one.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub twin: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl SheetKey {
    /// The names of the fields, as a request of the editor has them.
    pub const FIELDS: [&str; 4] = ["course", "code", "part", "twin"];

    /// The keys of the courses of the event, in its order. No two are equal.
    pub fn all(courses: &LoadedCourses) -> Vec<SheetKey> {
        let mut seen: HashMap<SheetKey, u32> = HashMap::new();
        let keys = courses.event.courses.iter().map(|sheet| {
            let row = courses.row_key(sheet);
            let uncut = sheet.part.as_ref().map_or(&sheet.name, |p| &p.course);
            let code = uncut
                .strip_prefix(row.course)
                .and_then(|rest| rest.strip_prefix(' '));
            let mut key = SheetKey {
                course: row.course.to_string(),
                code: code.map(str::to_string),
                part: row.part,
                twin: 0,
            };
            let before = seen.entry(key.clone()).or_default();
            key.twin = *before;
            *before += 1;
            key
        });
        keys.collect()
    }

    /// The course of the event with this key. A key without one is [`OpError::NoSheet`]: the course file or the
    /// project's choice of variations and parts has changed, or the key never named a sheet.
    pub fn find<'a>(&self, courses: &'a LoadedCourses) -> Result<&'a Course<MapCoord>, OpError> {
        let at = Self::all(courses).iter().position(|key| key == self);
        at.map(|at| &courses.event.courses[at])
            .ok_or_else(|| self.missing())
    }

    /// The error for a key without a sheet.
    pub fn missing(&self) -> OpError {
        OpError::NoSheet { name: self.name() }
    }

    /// The name the sheet prints under.
    pub fn name(&self) -> String {
        let uncut = match &self.code {
            Some(code) => variation_name(&self.course, code),
            None => self.course.clone(),
        };
        match self.part {
            Some(part) => format!("{uncut}-{part}"),
            None => uncut,
        }
    }
}

/// The course an op is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CourseRef {
    /// A name from a command line or a tool call; [`LoadedCourses::named`] says what it stands for.
    Named(String),
    /// Exactly this sheet.
    Sheet(SheetKey),
}

impl Default for CourseRef {
    fn default() -> Self {
        CourseRef::Named(String::new())
    }
}

impl From<String> for CourseRef {
    fn from(name: String) -> Self {
        CourseRef::Named(name)
    }
}

impl From<&str> for CourseRef {
    fn from(name: &str) -> Self {
        CourseRef::Named(name.to_string())
    }
}

impl From<SheetKey> for CourseRef {
    fn from(key: SheetKey) -> Self {
        CourseRef::Sheet(key)
    }
}

impl CourseRef {
    /// The course file of the project; a name may ask for a variation the project does not choose
    /// ([`read_courses_for`]), a key is always one of a sheet that the project prints.
    pub fn read(
        &self,
        loaded: &LoadedProject,
        map: &MapDocument,
    ) -> Result<Option<LoadedCourses>, OpError> {
        match self {
            CourseRef::Named(name) => read_courses_for(loaded, map, name),
            CourseRef::Sheet(_) => read_courses(loaded, map),
        }
    }

    /// The one sheet meant ([`sheet_course`]).
    pub fn sheet<'a>(&self, courses: &'a LoadedCourses) -> Result<&'a Course<MapCoord>, OpError> {
        match self {
            CourseRef::Named(name) => sheet_course(courses, name),
            CourseRef::Sheet(key) => key.find(courses),
        }
    }

    /// The project rows to write ([`settings_course`]).
    pub fn rows(&self, courses: &LoadedCourses) -> Result<OwnedRowKey, OpError> {
        match self {
            CourseRef::Named(name) => settings_course(courses, name),
            CourseRef::Sheet(key) => Ok(courses.row_key(key.find(courses)?).into()),
        }
    }
}
