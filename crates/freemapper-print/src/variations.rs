// SPDX-License-Identifier: AGPL-3.0-or-later

//! Course variations on the print side: which variations of a variation course print, the notes about that
//! choice, and how a selection of courses and variants on the command line or over MCP reads.
//!
//! A variation course is a Purple Pen course with forks or loops ([`crate::course::VariationCourse`]); one path
//! through it is a course variation, named `<course> <code>` by its variation code. The variations that print
//! come from the project file's `variations` on the course's assignment row, the team table that
//! `[sources] assignments` names, and the selection of the run. [`crate::courses::fit_course_file`] expands them
//! into ordinary courses before the fit. Codes compare case-sensitively, as Purple Pen's do.

use std::collections::HashSet;

use serde::Serialize;

use crate::course::{TeamAssignments, VariationCourse, VariationError};
use crate::courses::CourseFile;
use crate::project::Assignment;

/// Most variations of one course that print in one run.
pub const MAX_CHOSEN_VARIATIONS: usize = 500;
/// Most codes the note about an unchosen course lists; a course with more lists none.
pub const LISTED_CODES: usize = 50;
/// How many codes a message shows as examples of valid ones.
pub const FIRST_CODES: usize = 10;
/// Longest code, in characters, that is looked up in a course. A typed code that is longer cannot exist (a
/// course has at most 52 branch starts) and is unknown without a walk; messages show it cut to this length.
pub const MAX_CODE_CHARS: usize = 64;

/// A variation course of the course file and what of it prints, in course order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CourseVariations {
    /// The course's name.
    pub course: String,
    /// How many variations it has (saturated at `u64::MAX`).
    pub count: u64,
    /// The first codes in letter order, at most [`FIRST_CODES`].
    pub first_codes: Vec<String>,
    /// The codes that print, in the order chosen; each is an event course `<course> <code>`.
    pub chosen: Vec<String>,
    /// The code of every control any variation visits, each once.
    #[serde(skip)]
    pub controls: Vec<String>,
    /// The course's print scale in the course file.
    #[serde(skip)]
    pub print_scale_hint: Option<u32>,
}

/// A remark about the variations of the course file.
#[derive(Debug, Clone, PartialEq)]
pub enum VariationNote {
    /// No variation of `course` is chosen, so it does not print. `codes` lists every code when there are at
    /// most [`LISTED_CODES`], else nothing.
    Unchosen {
        course: String,
        count: u64,
        codes: Vec<String>,
    },
    /// The course has forks or loops the reader cannot walk; it does not print. `reason` is the reader's.
    Unreadable {
        course: String,
        reason: VariationError,
    },
    /// The project file chooses `code` (or the run asks for it), which the course does not have. `valid` are the
    /// first [`FIRST_CODES`] codes. A code longer than [`MAX_CODE_CHARS`] is cut, with `…`.
    Unknown {
        course: String,
        code: String,
        valid: Vec<String>,
    },
    /// More than `max` variations of `course` are chosen; none of them prints.
    TooMany {
        course: String,
        chosen: usize,
        max: usize,
    },
    /// The team table assigns codes the course does not have; the other variations print.
    AssignmentsUnmatched { course: String, codes: Vec<String> },
    /// The team table names a course family that is no variation course of the course file.
    FamilyUnknown { family: String },
    /// The variation `name` of `course` has the name of a course already in the event: a plain course, or the same
    /// variation of an earlier variation course of the same name. That one prints, this variation does not.
    NameTaken { course: String, name: String },
    /// A number correction of the base course names a control that the printed variation `course` does not
    /// visit; it has no effect there.
    ControlNotVisited { course: String, control: String },
}

impl VariationNote {
    /// The project asks for something that cannot print as asked: the export stops.
    pub fn is_error(&self) -> bool {
        matches!(
            self,
            Self::Unknown { .. } | Self::TooMany { .. } | Self::NameTaken { .. }
        )
    }

    /// Information only: it does not count for `check`'s exit code.
    pub fn is_info(&self) -> bool {
        matches!(
            self,
            Self::FamilyUnknown { .. } | Self::ControlNotVisited { .. }
        )
    }

    /// The course the note is about; `None` for a team family the course file lacks.
    pub fn course(&self) -> Option<&str> {
        match self {
            Self::Unchosen { course, .. }
            | Self::Unreadable { course, .. }
            | Self::Unknown { course, .. }
            | Self::TooMany { course, .. }
            | Self::AssignmentsUnmatched { course, .. }
            | Self::NameTaken { course, .. }
            | Self::ControlNotVisited { course, .. } => Some(course),
            Self::FamilyUnknown { .. } => None,
        }
    }
}

/// What a run asks for besides the project file: per variation course, codes that replace the project's and the
/// team table's choice (`--variant`), or codes added to it (the shorthand `--course "<course> <code>"`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VariantRequest {
    pub replace: Vec<(String, Vec<String>)>,
    pub add: Vec<(String, Vec<String>)>,
}

/// The courses a run selects, and what it asks of the variations.
#[derive(Debug, Clone, PartialEq)]
pub struct Selection {
    /// The course names to select, as given, or the variation names that `--variant` makes.
    pub names: Vec<String>,
    pub request: VariantRequest,
}

/// Why a selection of courses and variants cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SelectionError {
    #[error("variants need exactly one course")]
    VariantNeedsOneCourse,
    #[error("course {course} has no forks or loops, so it has no variants")]
    VariantOnPlainCourse { course: String },
    #[error(
        "course {course} has forks or loops that cannot be read, so none of its variants can print"
    )]
    VariantOnRefusedCourse { course: String },
    #[error("course {course} has no variant {code}; valid ones include {}", valid.join(", "))]
    UnknownVariant {
        course: String,
        code: String,
        valid: Vec<String>,
    },
    #[error("{given} variants of course {course} are asked for; at most {max} print in one run")]
    TooManyVariants {
        course: String,
        given: usize,
        max: usize,
    },
}

/// `code` as messages show it: at most [`MAX_CODE_CHARS`] characters, a cut one ending in `…`.
pub fn shown_code(code: &str) -> String {
    match code.char_indices().nth(MAX_CODE_CHARS) {
        Some((at, _)) => format!("{}…", &code[..at]),
        None => code.to_string(),
    }
}

/// Whether `course` has the variation `code`. A code past [`MAX_CODE_CHARS`] is not looked up.
pub fn has_code(course: &VariationCourse, code: &str) -> bool {
    code.chars().count() <= MAX_CODE_CHARS && course.variation_path(code).is_ok()
}

/// The variation course and code that `name` (`<course> <code>`) stands for: the longest course name that
/// `name` starts with, followed by a space and a code that is not empty. The code is not checked. A shorter
/// course name that also matches would leave a code with a space in it (the one after the longer name), and
/// codes are letters only, so trying it when the code is wrong for the longer one could never find a variation.
pub fn split_variation_name<'a>(
    courses: &'a [VariationCourse],
    name: &'a str,
) -> Option<(&'a VariationCourse, &'a str)> {
    courses
        .iter()
        .filter_map(|c| {
            let code = name.strip_prefix(c.name.as_str())?.strip_prefix(' ')?;
            (!code.is_empty()).then_some((c, code))
        })
        .max_by_key(|(c, _)| c.name.len())
}

fn unknown_variant(course: &VariationCourse, code: &str) -> SelectionError {
    SelectionError::UnknownVariant {
        course: course.name.clone(),
        code: shown_code(code),
        valid: course.first_codes(FIRST_CODES),
    }
}

/// Reads the course names and variants of a run against the course file.
///
/// With `variants`, `courses` must hold exactly one name, of a variation course, and each code must exist; the
/// codes replace the choice of the project file and the team table for that course, and `names` are the
/// variation names in the order given (each once). A plain course is [`SelectionError::VariantOnPlainCourse`], a
/// course with forks or loops the reader refused [`SelectionError::VariantOnRefusedCourse`], and a name the file
/// does not have stays as given, without variants, for the selection to report as unknown. Without `variants`, every name stays as given: a plain
/// course's name selects it (also when it looks like `<course> <code>`), a variation course's name selects its
/// chosen variations, and `<course> <code>` of a variation course adds `code` to its choice after checking it.
/// Any other name is left for the selection to report as unknown.
pub fn resolve_selection(
    file: &CourseFile,
    courses: &[String],
    variants: &[String],
) -> Result<Selection, SelectionError> {
    let variation = |name: &str| file.variations.courses.iter().find(|c| c.name == name);
    if !variants.is_empty() {
        let [course] = courses else {
            return Err(SelectionError::VariantNeedsOneCourse);
        };
        let Some(vc) = variation(course) else {
            if file.variations.refused.iter().any(|r| &r.name == course) {
                return Err(SelectionError::VariantOnRefusedCourse {
                    course: course.clone(),
                });
            }
            if file.raw.courses.iter().any(|c| &c.name == course) {
                return Err(SelectionError::VariantOnPlainCourse {
                    course: course.clone(),
                });
            }
            // A course the file does not have: the selection reports it as unknown.
            return Ok(Selection {
                names: courses.to_vec(),
                request: VariantRequest::default(),
            });
        };
        if variants.len() > MAX_CHOSEN_VARIATIONS {
            return Err(SelectionError::TooManyVariants {
                course: course.clone(),
                given: variants.len(),
                max: MAX_CHOSEN_VARIATIONS,
            });
        }
        let mut codes: Vec<String> = Vec::new();
        for code in variants {
            if !has_code(vc, code) {
                return Err(unknown_variant(vc, code));
            }
            if !codes.contains(code) {
                codes.push(code.clone());
            }
        }
        return Ok(Selection {
            names: codes
                .iter()
                .map(|c| crate::course::variation_name(course, c))
                .collect(),
            request: VariantRequest {
                replace: vec![(course.clone(), codes)],
                add: Vec::new(),
            },
        });
    }
    let mut request = VariantRequest::default();
    for name in courses {
        let plain = file.raw.courses.iter().any(|c| &c.name == name);
        if plain || variation(name).is_some() {
            continue;
        }
        let Some((vc, code)) = split_variation_name(&file.variations.courses, name) else {
            continue;
        };
        if !has_code(vc, code) {
            return Err(unknown_variant(vc, code));
        }
        match request.add.iter_mut().find(|(c, _)| *c == vc.name) {
            Some((_, codes)) => {
                if !codes.iter().any(|c| c == code) {
                    codes.push(code.to_string());
                }
            }
            None => request.add.push((vc.name.clone(), vec![code.to_string()])),
        }
    }
    Ok(Selection {
        names: courses.to_vec(),
        request,
    })
}

/// The codes the team table assigns, per course family, families and codes in the order of their first row,
/// each once. A row with a family takes the part of its course name after `<family> `, as
/// [`TeamAssignments::codes_by_family`] does; a row without one is matched against `<course> <code>` of the
/// variation courses, the longest course name first. A row that gives no code adds nothing.
fn team_codes(teams: &TeamAssignments, courses: &[VariationCourse]) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut seen: HashSet<(&str, &str)> = HashSet::new();
    for leg in &teams.legs {
        let found = match leg.family.as_deref() {
            Some(family) => leg
                .course
                .strip_prefix(family)
                .and_then(|rest| rest.strip_prefix(' '))
                .map(|code| (family, code.trim())),
            None => split_variation_name(courses, &leg.course)
                .map(|(c, code)| (c.name.as_str(), code.trim())),
        };
        let Some((family, code)) = found.filter(|(_, code)| !code.is_empty()) else {
            continue;
        };
        if !seen.insert((family, code)) {
            continue;
        }
        match out.iter_mut().find(|(f, _)| f == family) {
            Some((_, codes)) => codes.push(code.to_string()),
            None => out.push((family.to_string(), vec![code.to_string()])),
        }
    }
    out
}

/// Where a chosen code came from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// The project file or the run: a code the course lacks is an error.
    Asked,
    /// The team table: a code the course lacks is a warning.
    Team,
}

/// The codes that print for each variation course of `file`, in course order, each list in the order chosen and
/// checked against its course, with the notes about the choice: the codes the course lacks, too many, nothing
/// chosen, families of the team table the course file lacks and the courses the reader refused.
///
/// A course that `request.replace` names takes those codes only. Any other takes the codes of its assignment row
/// in `rows`, then the team table's of its family, then `request.add`'s, each once, the first one winning.
pub(crate) fn choose(
    rows: &[Assignment],
    file: &CourseFile,
    request: &VariantRequest,
) -> (Vec<Vec<String>>, Vec<VariationNote>) {
    let courses = &file.variations.courses;
    let teams = file
        .teams
        .as_ref()
        .map(|t| team_codes(t, courses))
        .unwrap_or_default();
    let mut notes = Vec::new();
    let choice = courses
        .iter()
        .map(|vc| choose_one(vc, rows, &teams, request, &mut notes))
        .collect();
    // A refused course has its `Unreadable` note already.
    for (family, _) in &teams {
        let refused = file.variations.refused.iter().any(|r| &r.name == family);
        if !refused && !courses.iter().any(|c| &c.name == family) {
            notes.push(VariationNote::FamilyUnknown {
                family: family.clone(),
            });
        }
    }
    for refused in &file.variations.refused {
        notes.push(VariationNote::Unreadable {
            course: refused.name.clone(),
            reason: refused.error.clone(),
        });
    }
    (choice, notes)
}

fn choose_one(
    vc: &VariationCourse,
    rows: &[Assignment],
    teams: &[(String, Vec<String>)],
    request: &VariantRequest,
    notes: &mut Vec<VariationNote>,
) -> Vec<String> {
    let codes_of = |list: &'_ [(String, Vec<String>)]| -> Vec<String> {
        list.iter()
            .filter(|(course, _)| *course == vc.name)
            .flat_map(|(_, codes)| codes.iter().cloned())
            .collect()
    };
    let mut asked: Vec<(String, Origin)> = Vec::new();
    if request.replace.iter().any(|(course, _)| *course == vc.name) {
        asked.extend(
            codes_of(&request.replace)
                .into_iter()
                .map(|c| (c, Origin::Asked)),
        );
    } else {
        if let Some(row) = rows.iter().find(|a| a.course == vc.name) {
            asked.extend(row.variations.iter().map(|c| (c.clone(), Origin::Asked)));
        }
        asked.extend(codes_of(teams).into_iter().map(|c| (c, Origin::Team)));
        asked.extend(
            codes_of(&request.add)
                .into_iter()
                .map(|c| (c, Origin::Asked)),
        );
    }
    let mut seen = HashSet::new();
    asked.retain(|(code, _)| seen.insert(code.clone()));
    if asked.len() > MAX_CHOSEN_VARIATIONS {
        notes.push(VariationNote::TooMany {
            course: vc.name.clone(),
            chosen: asked.len(),
            max: MAX_CHOSEN_VARIATIONS,
        });
        return Vec::new();
    }
    let mut chosen = Vec::new();
    let mut unmatched = Vec::new();
    for (code, origin) in asked {
        if has_code(vc, &code) {
            chosen.push(code);
        } else if origin == Origin::Team {
            unmatched.push(shown_code(&code));
        } else {
            notes.push(VariationNote::Unknown {
                course: vc.name.clone(),
                code: shown_code(&code),
                valid: vc.first_codes(FIRST_CODES),
            });
        }
    }
    if !unmatched.is_empty() {
        notes.push(VariationNote::AssignmentsUnmatched {
            course: vc.name.clone(),
            codes: unmatched,
        });
    }
    if chosen.is_empty() {
        let count = vc.count();
        let codes = if count <= LISTED_CODES as u64 {
            vc.codes().unwrap_or_default()
        } else {
            Vec::new()
        };
        notes.push(VariationNote::Unchosen {
            course: vc.name.clone(),
            count,
            codes,
        });
    }
    chosen
}
