// SPDX-License-Identifier: AGPL-3.0-or-later

//! Course variations on the print side: which variations of a variation course print, the notes about that
//! choice, and how a selection of courses and variants on the command line or over MCP reads.
//!
//! A variation course is a Purple Pen course with forks or loops ([`crate::course::VariationCourse`]); one path
//! through it is a course variation, named `<course> <code>` by its variation code. The variations that print
//! come from the project file's `variations` on the course's assignment row, the team table that
//! `[sources] assignments` names, and the selection of the run. [`crate::courses::fit_course_file`] expands them
//! into ordinary courses before the fit. Codes compare case-sensitively, as Purple Pen's do.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::course::{
    Course, RawPoint, TeamAssignments, VariationCourse, VariationError, part_count,
};
use crate::courses::CourseFile;
use crate::parts::MAX_PARTS_PER_COURSE;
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
/// Most variations that print in one run, over all courses together. More are [`VariationNote::TooManyInAll`]
/// and none prints, so that the expansion and the sheets stay bounded whatever the project file and the team table
/// choose.
pub const MAX_PRINTED_VARIATIONS: usize = 2_000;
/// Most names a note about the team table lists; it counts the rest.
pub const LISTED_TEAM_NAMES: usize = 10;

/// A variation course of the course file and what of it prints, in course order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CourseVariations {
    /// The course's name.
    pub course: String,
    /// How many variations it has (saturated at `u64::MAX`).
    pub count: u64,
    /// The count reached `u64::MAX`, so it stands for more variations than can be counted.
    pub count_saturated: bool,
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
    /// The team table names course families that are no variation course of the course file: the first
    /// [`LISTED_TEAM_NAMES`] in file order, and how many more there are. One note per run.
    FamilyUnknown { families: Vec<String>, more: usize },
    /// `rows` rows of the team table give no variation code: the course name does not start with its family and a
    /// space, or a row without a family names no plain course and no `<course> <code>` of a variation course.
    /// `courses` are the first [`LISTED_TEAM_NAMES`] distinct course names of those rows.
    TeamRowsUnmatched { rows: usize, courses: Vec<String> },
    /// More than `max` variations are chosen over all courses together (`chosen`); none of them prints.
    TooManyInAll { chosen: usize, max: usize },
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
            Self::Unknown { .. }
                | Self::TooMany { .. }
                | Self::NameTaken { .. }
                | Self::TooManyInAll { .. }
        )
    }

    /// Information only: it does not count for `check`'s exit code.
    pub fn is_info(&self) -> bool {
        matches!(
            self,
            Self::FamilyUnknown { .. } | Self::ControlNotVisited { .. }
        )
    }

    /// The course the note is about; `None` for the notes about the team table as a whole and the total cap.
    pub fn course(&self) -> Option<&str> {
        match self {
            Self::Unchosen { course, .. }
            | Self::Unreadable { course, .. }
            | Self::Unknown { course, .. }
            | Self::TooMany { course, .. }
            | Self::AssignmentsUnmatched { course, .. }
            | Self::NameTaken { course, .. }
            | Self::ControlNotVisited { course, .. } => Some(course),
            Self::FamilyUnknown { .. }
            | Self::TeamRowsUnmatched { .. }
            | Self::TooManyInAll { .. } => None,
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
    /// The course names to select, as given, or the variation names that `--variant` makes. Another course may have the
    /// name of such a variation, so [`crate::export::select_for_run`] selects by `request.replace` instead.
    pub names: Vec<String>,
    pub request: VariantRequest,
}

/// Why a selection of courses and variants cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SelectionError {
    #[error("variants need exactly one course")]
    VariantNeedsOneCourse,
    #[error("a variation code is empty")]
    EmptyCode,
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
    #[error("{code} is a part of a variant of course {course}; as a course it is {name}")]
    PartAsVariant {
        course: String,
        /// The code given, with the number of the part.
        code: String,
        /// The code of the variation.
        whole: String,
        /// The name that selects the part.
        name: String,
    },
    #[error("{name} is one sheet or variation, and variants need a course with forks or loops")]
    VariantOnSheet {
        /// The name given: a part, or a variation or one of its parts.
        name: String,
        /// The course with forks or loops, when `name` is a variation of it or part of one.
        course: Option<String>,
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

/// `name` without the `-<n>` that part `n` of a course adds to its name; also for the code at the end of a name.
fn strip_part(name: &str) -> Option<&str> {
    let (whole, number) = name.rsplit_once('-')?;
    let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    digits.then_some(whole)
}

fn unknown_variant(course: &VariationCourse, code: &str) -> SelectionError {
    SelectionError::UnknownVariant {
        course: course.name.clone(),
        code: shown_code(code),
        valid: course.first_codes(FIRST_CODES),
    }
}

/// `code` without the number of a part, when it is `<code>-<n>` and the variation prints a part `n`.
fn code_of_part<'a>(file: &CourseFile, course: &VariationCourse, code: &'a str) -> Option<&'a str> {
    let whole = strip_part(code).filter(|whole| has_code(course, whole))?;
    let printed = course.expand(whole).ok()?;
    prints_part(file, &course.name, &printed, &code[whole.len() + 1..]).then_some(whole)
}

/// Whether `course`, to which the project rows of `settings` apply, prints a part with the number `number`.
fn prints_part(file: &CourseFile, settings: &str, course: &Course<RawPoint>, number: &str) -> bool {
    let parts = part_count(course, &file.raw.controls);
    let cut = (2..=MAX_PARTS_PER_COURSE).contains(&parts) && !file.unsplit.contains(settings);
    // As the names of the parts write it, so without a zero in front.
    cut && (1..=parts).any(|n| n.to_string() == number)
}

/// The refusal of variants for `name`, which is no course of the file: [`SelectionError::VariantOnSheet`] for a
/// variation or a part, the error of `name` itself when its code is wrong, `None` for any other name.
fn variant_on_sheet(file: &CourseFile, name: &str) -> Option<SelectionError> {
    let of_plain = strip_part(name).is_some_and(|uncut| {
        let number = &name[uncut.len() + 1..];
        let mut courses = file.raw.courses.iter().filter(|c| c.name == uncut);
        courses.any(|c| prints_part(file, uncut, c, number))
    });
    let course = match resolve_selection(file, &[name.to_string()], &[]) {
        Err(error) => return Some(error),
        Ok(_) if of_plain => None,
        Ok(selection) => {
            let (course, _) = selection.request.add.into_iter().next()?;
            let (vc, code) = split_variation_name(&file.variations.courses, name)?;
            if !has_code(vc, code) && code_of_part(file, vc, code).is_none() {
                return None;
            }
            Some(course)
        }
    };
    Some(SelectionError::VariantOnSheet {
        name: name.to_string(),
        course,
    })
}

/// The refusal of `code` as a variant when it is `<code>-<n>` and `<course> <code>-<n>` selects that part of the
/// variation; `None` when that name stands for something else or for nothing.
fn part_as_variant(
    file: &CourseFile,
    course: &VariationCourse,
    code: &str,
) -> Option<SelectionError> {
    let whole = code_of_part(file, course, code)?;
    let name = crate::course::variation_name(&course.name, code);
    let selection = resolve_selection(file, std::slice::from_ref(&name), &[]).ok()?;
    let selects = [(course.name.clone(), vec![whole.to_string()])];
    (shown_code(code) == code && selection.request.add == selects).then(|| {
        SelectionError::PartAsVariant {
            course: course.name.clone(),
            code: code.to_string(),
            whole: whole.to_string(),
            name,
        }
    })
}

/// Reads the course names and variants of a run against the course file.
///
/// With `variants`, `courses` must hold exactly one name, of a variation course, and each code must exist; the codes
/// replace the choice of the project file and the team table for that course, and `names` are the variation names in
/// the order given (each once). A plain course is [`SelectionError::VariantOnPlainCourse`], a course with forks or
/// loops the reader refused [`SelectionError::VariantOnRefusedCourse`], the name of a part or of a variation
/// [`SelectionError::VariantOnSheet`], and a name the file does not have stays as given, without variants, for the
/// selection to report as unknown. Without `variants`, every name stays as given: a plain course's name selects it
/// (also when it looks like `<course> <code>`), a variation course's name selects its chosen variations, and `<course>
/// <code>` of a variation course adds `code` to its choice after checking it, and so does `<course> <code>-<n>`, part
/// `n` of the variation, unless `<course> <code>` is a plain course, whose part it is then. Any other name is left for
/// the selection to report as unknown.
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
        if variants.iter().any(|v| v.trim().is_empty()) {
            return Err(SelectionError::EmptyCode);
        }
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
            if let Some(error) = variant_on_sheet(file, course) {
                return Err(error);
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
                let part = part_as_variant(file, vc, code);
                return Err(part.unwrap_or_else(|| unknown_variant(vc, code)));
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
        // The course that `name` would be a part of.
        let uncut = strip_part(name);
        let code = match strip_part(code) {
            _ if has_code(vc, code) => code,
            // Part `n` of a plain course, whose name can begin like that of the variation course or be that of a
            // variation, which then cannot print. The selection reports a part the course lacks.
            _ if uncut.is_some_and(|uncut| file.raw.courses.iter().any(|c| c.name == uncut)) => {
                continue;
            }
            Some(whole) if has_code(vc, whole) => whole,
            // A course with forks or loops has parts under the names of its variations only.
            _ if uncut.is_some_and(|uncut| variation(uncut).is_some()) => continue,
            _ => return Err(unknown_variant(vc, code)),
        };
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
/// each once, and the rows that give no code. A row with a family takes the part of its course name after
/// `<family> `, as [`TeamAssignments::codes_by_family`] does; a row without one is matched against `<course> <code>`
/// of the variation courses, the longest course name first. A row that gives no code adds nothing; it counts in
/// [`TeamCodes::unmatched`] unless its course name is a course of `known` (a plain course or one the reader
/// refused). One pass over the rows, with families and course names looked up in hash maps, so a table of
/// `MAX_TEAM_LEGS` rows takes linear time.
struct TeamCodes {
    /// Per family its codes, in the order of the first row.
    families: Vec<(String, Vec<String>)>,
    /// The position of each family in `families`.
    index: HashMap<String, usize>,
    /// How many rows gave no code.
    unmatched: usize,
    /// The first [`LISTED_TEAM_NAMES`] distinct course names of those rows.
    unmatched_names: Vec<String>,
}

impl TeamCodes {
    /// The codes of `family`, empty when the table assigns none.
    fn of(&self, family: &str) -> &[String] {
        self.index
            .get(family)
            .map_or(&[], |&i| self.families[i].1.as_slice())
    }
}

fn team_codes(
    teams: &TeamAssignments,
    courses: &[VariationCourse],
    known: &HashSet<&str>,
) -> TeamCodes {
    let by_name: HashSet<&str> = courses.iter().map(|c| c.name.as_str()).collect();
    let mut out = TeamCodes {
        families: Vec::new(),
        index: HashMap::new(),
        unmatched: 0,
        unmatched_names: Vec::new(),
    };
    let mut seen: HashSet<(&str, &str)> = HashSet::new();
    for leg in &teams.legs {
        let found = match leg.family.as_deref() {
            Some(family) => leg
                .course
                .strip_prefix(family)
                .and_then(|rest| rest.strip_prefix(' '))
                .map(|code| (family, code.trim())),
            None => split_known_name(&by_name, &leg.course),
        };
        let Some((family, code)) = found.filter(|(_, code)| !code.is_empty()) else {
            if !known.contains(leg.course.as_str()) {
                out.unmatched += 1;
                if out.unmatched_names.len() < LISTED_TEAM_NAMES
                    && !out.unmatched_names.contains(&leg.course)
                {
                    out.unmatched_names.push(leg.course.clone());
                }
            }
            continue;
        };
        if !seen.insert((family, code)) {
            continue;
        }
        match out.index.get(family) {
            Some(&i) => out.families[i].1.push(code.to_string()),
            None => {
                out.index.insert(family.to_string(), out.families.len());
                out.families
                    .push((family.to_string(), vec![code.to_string()]));
            }
        }
    }
    out
}

/// [`split_variation_name`] over a set of course names: the longest name in `names` that `name` starts with,
/// followed by a space and a code that is not empty. A code past [`MAX_CODE_CHARS`] is never looked up, so it
/// tries only the spaces within the last `MAX_CODE_CHARS + 1` characters of `name`: at most that many hashes of a
/// prefix, so the time is linear in the length of `name`, not in the number of courses.
fn split_known_name<'a>(names: &HashSet<&str>, name: &'a str) -> Option<(&'a str, &'a str)> {
    name.char_indices()
        .rev()
        .take(MAX_CODE_CHARS + 1)
        .filter(|(_, c)| *c == ' ')
        .find_map(|(at, _)| {
            let (course, code) = (&name[..at], &name[at + 1..]);
            (!code.is_empty() && names.contains(course)).then_some((course, code))
        })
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
/// chosen, families of the team table the course file lacks, team rows without a code, the courses the reader
/// refused, and more than [`MAX_PRINTED_VARIATIONS`] in all.
///
/// A course that `request.replace` names takes those codes only. Any other takes the codes of its assignment row
/// in `rows`, then the team table's of its family, then `request.add`'s, each once, the first one winning.
pub(crate) fn choose(
    rows: &[Assignment],
    file: &CourseFile,
    request: &VariantRequest,
) -> (Vec<Vec<String>>, Vec<VariationNote>) {
    choose_capped(rows, file, request, MAX_PRINTED_VARIATIONS)
}

/// [`choose`] with `max_total` in place of [`MAX_PRINTED_VARIATIONS`]. Past it no variation prints, and the one
/// note [`VariationNote::TooManyInAll`] says why; the courses that had a choice get no `Unchosen` note.
fn choose_capped(
    rows: &[Assignment],
    file: &CourseFile,
    request: &VariantRequest,
    max_total: usize,
) -> (Vec<Vec<String>>, Vec<VariationNote>) {
    let courses = &file.variations.courses;
    let refused: HashSet<&str> = file
        .variations
        .refused
        .iter()
        .map(|r| r.name.as_str())
        .collect();
    let known: HashSet<&str> = file
        .raw
        .courses
        .iter()
        .map(|c| c.name.as_str())
        .chain(refused.iter().copied())
        .collect();
    let teams = file.teams.as_ref().map(|t| team_codes(t, courses, &known));
    let rows_by_course: HashMap<&str, &Assignment> =
        // `variations` stands on the row of the course, never on the row of a part.
        rows.iter()
            .rev()
            .filter(|a| a.part.is_none())
            .map(|a| (a.course.as_str(), a))
            .collect();
    let mut notes = Vec::new();
    let mut choice: Vec<Vec<String>> = courses
        .iter()
        .map(|vc| {
            choose_one(
                vc,
                rows_by_course.get(vc.name.as_str()).copied(),
                teams.as_ref(),
                request,
                &mut notes,
            )
        })
        .collect();
    if let Some(teams) = &teams {
        // A refused course has its `Unreadable` note already.
        let names: HashSet<&str> = courses.iter().map(|c| c.name.as_str()).collect();
        let mut unknown = teams
            .families
            .iter()
            .map(|(family, _)| family)
            .filter(|f| !refused.contains(f.as_str()) && !names.contains(f.as_str()));
        let families: Vec<String> = unknown.by_ref().take(LISTED_TEAM_NAMES).cloned().collect();
        if !families.is_empty() {
            notes.push(VariationNote::FamilyUnknown {
                families,
                more: unknown.count(),
            });
        }
        if teams.unmatched > 0 {
            notes.push(VariationNote::TeamRowsUnmatched {
                rows: teams.unmatched,
                courses: teams.unmatched_names.clone(),
            });
        }
    }
    for refused in &file.variations.refused {
        notes.push(VariationNote::Unreadable {
            course: refused.name.clone(),
            reason: refused.error.clone(),
        });
    }
    let total: usize = choice.iter().map(Vec::len).sum();
    if total > max_total {
        choice.iter_mut().for_each(Vec::clear);
        notes.push(VariationNote::TooManyInAll {
            chosen: total,
            max: max_total,
        });
    }
    (choice, notes)
}

fn choose_one(
    vc: &VariationCourse,
    row: Option<&Assignment>,
    teams: Option<&TeamCodes>,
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
        if let Some(row) = row {
            asked.extend(row.variations.iter().map(|c| (c.clone(), Origin::Asked)));
        }
        if let Some(teams) = teams {
            asked.extend(teams.of(&vc.name).iter().map(|c| (c.clone(), Origin::Team)));
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::TeamLeg;

    /// The variation fixture (`Kurz`, `Gabel` with A and B, `Schleife` with six codes) read, with `teams`.
    fn file_with(teams: Option<TeamAssignments>) -> CourseFile {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/courses/luebeck-variations.ppen"
        );
        let (raw, variations) =
            crate::course::read_ppen_with_variations(&std::fs::read(path).unwrap()).unwrap();
        CourseFile {
            styles: Default::default(),
            appearance: Default::default(),
            descriptions: Ok(Default::default()),
            parts: Default::default(),
            unsplit: Default::default(),
            file: "c.ppen".into(),
            raw,
            variations,
            teams,
        }
    }

    fn row(course: &str, codes: &[&str]) -> Assignment {
        Assignment {
            course: course.into(),
            layout: "a4".into(),
            mask: None,
            part: None,
            no_mask: false,
            split: true,
            variations: codes.iter().map(|c| c.to_string()).collect(),
        }
    }

    fn leg(family: Option<&str>, course: &str) -> TeamLeg {
        TeamLeg {
            team: None,
            leg: None,
            course: course.into(),
            family: family.map(str::to_string),
        }
    }

    #[test]
    fn more_than_the_total_cap_prints_no_variation() {
        let rows = [row("Gabel", &["A", "B"]), row("Schleife", &["ABC"])];
        let file = file_with(None);
        let request = VariantRequest::default();
        let (choice, notes) = choose_capped(&rows, &file, &request, 3);
        assert_eq!(choice, [vec!["A", "B"], vec!["ABC"]]);
        assert!(notes.is_empty(), "{notes:?}");
        let (choice, notes) = choose_capped(&rows, &file, &request, 2);
        assert!(choice.iter().all(Vec::is_empty), "{choice:?}");
        let note = VariationNote::TooManyInAll { chosen: 3, max: 2 };
        assert!(note.is_error() && note.course().is_none());
        // The one note; the courses that had a choice are not reported as unchosen.
        assert_eq!(notes, [note]);
    }

    #[test]
    fn a_large_team_table_gives_one_family_note() {
        const ROWS: usize = 20_000;
        let mut legs: Vec<TeamLeg> = (0..ROWS)
            .map(|i| leg(Some(&format!("F{i:06}")), &format!("F{i:06} A")))
            .collect();
        legs.push(leg(Some("Gabel"), "Gabel B"));
        let file = file_with(Some(TeamAssignments { legs }));
        let (choice, notes) = choose(&[], &file, &VariantRequest::default());
        assert_eq!(choice[0], ["B"]);
        let families: Vec<&VariationNote> = notes
            .iter()
            .filter(|n| matches!(n, VariationNote::FamilyUnknown { .. }))
            .collect();
        assert_eq!(families.len(), 1, "{:?}", &notes[..notes.len().min(3)]);
        let VariationNote::FamilyUnknown { families, more } = families[0] else {
            unreachable!()
        };
        assert_eq!(families.len(), LISTED_TEAM_NAMES);
        assert_eq!(families[0], "F000000");
        assert_eq!(*more, ROWS - LISTED_TEAM_NAMES);
    }

    #[test]
    fn team_rows_without_a_code_are_counted_unless_they_name_a_plain_course() {
        let legs = vec![
            leg(Some("Gabel"), "Gabel"),
            leg(Some("Gabel"), "Kurz"),
            leg(None, "Unbekannt X"),
            leg(None, "Unbekannt X"),
            leg(None, "Kurz"),
            leg(None, "Gabel A"),
        ];
        let file = file_with(Some(TeamAssignments { legs }));
        let (choice, notes) = choose(&[], &file, &VariantRequest::default());
        assert_eq!(choice[0], ["A"]);
        let note = VariationNote::TeamRowsUnmatched {
            rows: 3,
            courses: vec!["Gabel".into(), "Unbekannt X".into()],
        };
        assert!(!note.is_error() && !note.is_info() && note.course().is_none());
        assert!(notes.contains(&note), "{notes:?}");
    }

    #[test]
    fn split_known_name_takes_the_longest_course_name() {
        let names: HashSet<&str> = ["C", "C X"].into_iter().collect();
        assert_eq!(split_known_name(&names, "C X AB"), Some(("C X", "AB")));
        assert_eq!(split_known_name(&names, "C AB"), Some(("C", "AB")));
        assert_eq!(split_known_name(&names, "C "), None);
        assert_eq!(split_known_name(&names, "D AB"), None);
        // A code past the cap is never looked up, so a long name full of spaces costs a bounded number of tries.
        let long = format!("C {}", "x".repeat(MAX_CODE_CHARS + 1));
        assert_eq!(split_known_name(&names, &long), None);
        let at_cap = format!("C {}", "x".repeat(MAX_CODE_CHARS));
        assert!(split_known_name(&names, &at_cap).is_some());
    }

    #[test]
    fn an_empty_variant_is_refused() {
        let file = file_with(None);
        assert_eq!(
            resolve_selection(&file, &["Gabel".into()], &["A".into(), String::new()]),
            Err(SelectionError::EmptyCode)
        );
        assert_eq!(
            resolve_selection(&file, &["Gabel".into()], &["A".into(), " ".into()]),
            Err(SelectionError::EmptyCode)
        );
    }
}
