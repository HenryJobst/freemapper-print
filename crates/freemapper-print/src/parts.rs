// SPDX-License-Identifier: AGPL-3.0-or-later

//! Course parts on the print side: a course with map exchanges prints as one sheet per part. The cutting is
//! [`crate::course::course_parts`]; this module decides which courses are cut, bounds the copies, and finds the
//! courses of the event by name. A part is an ordinary [`Course`] whose [`Course::part`] is set, named
//! `<course>-<n>`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Range;

use crate::course::model::{MAX_TOTAL_POINTS, MAX_TOTAL_TEXT_BYTES};
use crate::course::{
    Control, ControlKind, Course, CourseError, CourseFilter, FittedEvent, PartData, SourceFormat,
    Special, Stop, course_parts, part_count, share_part_specials, variation_name,
};
use crate::courses::{LoadedCourses, RowTable, base_course, row_key_in};
use crate::numbers::sheet_budget;
use crate::omap::MapCoord;
use crate::overprint::control_count;
use crate::project::{Project, RowKey};
use crate::sheet::course_sheet::length_by_position;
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
    /// `course` prints in `parts` parts, in these files. The rows of `settings` apply to it: the course itself, or the
    /// course with forks or loops for a printed variation.
    Parts {
        course: String,
        settings: String,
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
    /// A row of `table` is for `part` of `course`, which prints no such part, so the row has no effect. `last` is the
    /// last part that prints, `None` when the course prints whole. `control` tells the rows of `[[numbers]]` apart.
    StaleRow {
        table: RowTable,
        course: String,
        part: u32,
        last: Option<u32>,
        control: Option<String>,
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
    let controls = ControlIndex::new(&event.controls);
    let unsplit = |course: &Course<MapCoord>| {
        let settings = row_key_in(variations, course).course;
        let row = project.own_assignment(RowKey::whole(settings));
        row.is_some_and(|a| !a.split)
    };
    let to_cut: HashSet<String> = event
        .courses
        .iter()
        .filter(|c| controls.has_exchange(c) && !unsplit(c))
        .map(|c| c.name.clone())
        .collect();
    if to_cut.is_empty() {
        return Ok((split, notes));
    }
    let mut objects = Objects::new(std::mem::take(&mut event.specials), &to_cut);
    let mut printed = Vec::with_capacity(event.courses.len());
    for course in std::mem::take(&mut event.courses) {
        if !to_cut.contains(&course.name) || !controls.has_exchange(&course) {
            printed.push(course);
            continue;
        }
        let own = controls.of(&course);
        let count = part_count(&course, &own);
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
        let length_m = length_by_position(&course, map_scale, |code| controls.position(code));
        let mut parts = course_parts(&course, &own, &shown);
        for part in &mut parts {
            part.length_m = length_m;
            left.points = left
                .points
                .checked_sub(part.points())
                .ok_or_else(too_many_points)?;
        }
        let settings = row_key_in(variations, &course).course;
        objects.share(&parts, data, settings, &mut left.text)?;
        split.push(SplitCourse {
            settings: settings.to_string(),
            parts: parts.iter().map(|p| p.name.clone()).collect(),
            course: course.name,
        });
        printed.extend(parts);
    }
    event.courses = printed;
    event.specials = objects.into_specials();
    Ok((split, notes))
}

/// The controls of an event by code. The cutting functions of core go through all controls they get, so each course
/// brings only its own.
struct ControlIndex<'a> {
    controls: &'a [Control<MapCoord>],
    /// The first and the last control with each code.
    by_code: HashMap<&'a str, (usize, usize)>,
}

impl<'a> ControlIndex<'a> {
    fn new(controls: &'a [Control<MapCoord>]) -> Self {
        let mut by_code: HashMap<&str, (usize, usize)> = HashMap::with_capacity(controls.len());
        for (i, c) in controls.iter().enumerate() {
            by_code.entry(&c.code).or_insert((i, i)).1 = i;
        }
        ControlIndex { controls, by_code }
    }

    /// The position of the first control with `code`, as [`crate::sheet::course_length_m`] takes it.
    fn position(&self, code: &str) -> Option<MapCoord> {
        self.controls[self.by_code.get(code)?.0].position
    }

    /// Whether a stop between the first and the last of `course` is a map exchange, so that it may have parts. The
    /// last control with a code counts, as in [`part_count`].
    fn has_exchange(&self, course: &Course<MapCoord>) -> bool {
        let last = course.stops.len().saturating_sub(1);
        let mut inner = course.stops.iter().take(last).skip(1);
        inner.any(|s| {
            let of_control = || Some(self.controls[self.by_code.get(s.control.as_str())?.1].kind);
            s.kind.or_else(of_control) == Some(ControlKind::MapExchange)
        })
    }

    /// The controls `course` visits: of each code the first and the last one, in that order, so that it does not
    /// matter which of them a reader takes.
    fn of(&self, course: &Course<MapCoord>) -> Vec<Control<MapCoord>> {
        let mut seen = HashSet::new();
        let codes = course.stops.iter().map(|s| s.control.as_str());
        let places = codes
            .filter(|code| seen.insert(*code))
            .filter_map(|code| self.by_code.get(code));
        places
            .flat_map(|&(first, last)| [Some(first), (last != first).then_some(last)])
            .flatten()
            .map(|i| self.controls[i].clone())
            .collect()
    }
}

/// The special objects of an event while its courses are cut. [`share_part_specials`] goes through every name of every
/// object it gets, so each part brings only the objects that will name it.
struct Objects {
    /// An object is missing only while [`Self::share`] works on it.
    specials: Vec<Option<Special<MapCoord>>>,
    /// The objects that name each course to cut, in order.
    naming: HashMap<String, Vec<usize>>,
}

impl Objects {
    fn new(specials: Vec<Special<MapCoord>>, courses: &HashSet<String>) -> Self {
        let mut naming: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, special) in specials.iter().enumerate() {
            let CourseFilter::Only(names) = special.courses() else {
                continue;
            };
            for name in names.iter().filter(|n| courses.contains(*n)) {
                let of_course = naming.entry(name.clone()).or_default();
                if of_course.last() != Some(&i) {
                    of_course.push(i);
                }
            }
        }
        let specials = specials.into_iter().map(Some).collect();
        Objects { specials, naming }
    }

    /// Lets the objects that name the course of `parts` apply to each of them, unless `data` limits them to other
    /// parts ([`share_part_specials`]). `limits` is the name under which `data` lists the course.
    fn share(
        &mut self,
        parts: &[Course<MapCoord>],
        data: &PartData,
        limits: &str,
        text_left: &mut usize,
    ) -> Result<(), CourseError> {
        let course = parts.first().and_then(|p| p.part.as_ref());
        let Some(naming) = course.and_then(|p| self.naming.get(&p.course)) else {
            return Ok(());
        };
        let limited: Vec<(usize, Option<&BTreeSet<u32>>)> = naming
            .iter()
            .map(|&i| (i, data.specials.get(&i).and_then(|c| c.get(limits))))
            .collect();
        // The limits are applied here, because core looks them up by the place in the list of all objects.
        let no_limits = PartData::default();
        for part in parts {
            let number = part.part.as_ref().map_or(0, |p| p.number);
            let (places, mut own): (Vec<usize>, Vec<_>) = limited
                .iter()
                .filter(|(_, only)| only.is_none_or(|numbers| numbers.contains(&number)))
                .filter_map(|&(i, _)| Some((i, self.specials[i].take()?)))
                .unzip();
            let shared = share_part_specials(&mut own, &no_limits, limits, part, text_left);
            for (i, special) in places.into_iter().zip(own) {
                self.specials[i] = Some(special);
            }
            shared?;
        }
        Ok(())
    }

    /// All objects in their order.
    fn into_specials(self) -> Vec<Special<MapCoord>> {
        self.specials.into_iter().flatten().collect()
    }
}

/// What a name stands for ([`LoadedCourses::named`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Named<'a> {
    /// A course that prints whole, or a printed variation that does.
    Whole(&'a Course<MapCoord>),
    /// A course that prints in parts, or a printed variation that does.
    Split(&'a SplitCourse),
    /// A course with forks or loops.
    Variations(&'a CourseVariations),
    /// A part.
    Part(&'a Course<MapCoord>),
}

impl LoadedCourses {
    /// What `name` stands for. Several things may share a name; the first of these wins: a course that prints whole, a
    /// course that prints in parts, a course with forks or loops, a printed variation, a part. Every lookup of a name
    /// that someone typed goes through here.
    pub fn named(&self, name: &str) -> Option<Named<'_>> {
        let courses = &self.event.courses;
        let whole = courses
            .iter()
            .find(|c| c.part.is_none() && c.name == name)
            .map(Named::Whole);
        let sheets = whole.or_else(|| {
            let split = self.split.iter().find(|s| s.course == name);
            split.map(Named::Split)
        });
        let forked = self.variations.iter().find(|v| v.course == name);
        let forked = forked.map(Named::Variations);
        // A printed variation never has the name of another course of the event.
        let is_variation = base_course(&self.variations, name) != name;
        let found = if is_variation {
            forked.or(sheets)
        } else {
            sheets.or(forked)
        };
        let part = || {
            let part = courses.iter().find(|c| c.part.is_some() && c.name == name);
            part.map(Named::Part)
        };
        found.or_else(part)
    }

    /// The names a selection may use, each once: those of the event in order, each course that prints in parts in front
    /// of its parts, then the courses with forks or loops.
    pub fn known_names(&self) -> Vec<String> {
        let printed = self.event.courses.iter().flat_map(|c| {
            let uncut = c.part.as_ref().map(|p| &p.course);
            uncut.into_iter().chain([&c.name])
        });
        let forked = self.variations.iter().map(|v| &v.course);
        let mut seen = HashSet::new();
        let names = printed.chain(forked).filter(|name| seen.insert(*name));
        names.cloned().collect()
    }

    /// The sheet `name` stands for: a whole course, a printed variation or a part. `None` for a name of several sheets
    /// (a course that prints in parts or has forks or loops), also when a part has that name too.
    pub fn course(&self, name: &str) -> Option<&Course<MapCoord>> {
        match self.named(name)? {
            Named::Whole(course) | Named::Part(course) => Some(course),
            Named::Split(_) | Named::Variations(_) => None,
        }
    }

    /// The sheets that `name` stands for: one for a whole course or a part, all parts of a course that prints in
    /// parts, and for a course with forks or loops those of its printed variations in the order chosen. Empty for any
    /// other name.
    pub fn sheets_of(&self, name: &str) -> Vec<&Course<MapCoord>> {
        match self.named(name) {
            Some(Named::Whole(course) | Named::Part(course)) => vec![course],
            Some(Named::Split(split)) => self.printed_as(&split.course),
            Some(Named::Variations(v)) => {
                let names = v.chosen.iter().map(|code| variation_name(&v.course, code));
                names.flat_map(|name| self.printed_as(&name)).collect()
            }
            None => Vec::new(),
        }
    }

    /// The sheets of the printed variation `code` of the course with forks or loops `course`: one, or all its parts.
    /// Empty when it does not print. Another course may have the name `<course> <code>`, so a caller that knows the
    /// course and the code comes here and not to [`Self::named`].
    pub fn variation_sheets(&self, course: &str, code: &str) -> Vec<&Course<MapCoord>> {
        let mut of_course = self.variations.iter().filter(|v| v.course == course);
        if !of_course.any(|v| v.chosen.iter().any(|c| c == code)) {
            return Vec::new();
        }
        self.printed_as(&variation_name(course, code))
    }

    /// The sheets of the event by the paper they print on, in event order: each range holds one sheet, or the front and
    /// the back of a map flip. The parts of a course stand together and in order ([`split_courses`]).
    pub(crate) fn papers(&self) -> Vec<Range<usize>> {
        let courses = &self.event.courses;
        let mut papers = Vec::with_capacity(courses.len());
        let mut at = 0;
        while let Some(course) = courses.get(at) {
            let parts = course.part.as_ref().map_or(1, |p| p.count.max(1) as usize);
            let end = at.saturating_add(parts).min(courses.len());
            papers.extend(papers_of(&courses[at..end], at));
            at = end;
        }
        papers
    }

    /// The front and the back of the sheet of paper that a map flip joins `course`, one of the courses of the event,
    /// with. `None` when it has a sheet of its own.
    pub fn flip_pair(
        &self,
        course: &Course<MapCoord>,
    ) -> Option<(&Course<MapCoord>, &Course<MapCoord>)> {
        let parts = self.parts_with(course);
        let at = parts.iter().position(|c| std::ptr::eq(c, course))?;
        let papers = papers_of(parts, 0);
        let paper = papers.into_iter().find(|p| p.contains(&at))?;
        match &parts[paper] {
            [front, back] => Some((front, back)),
            _ => None,
        }
    }

    /// All parts of the course that `course`, one of the courses of the event, was cut from, in running order. Empty
    /// for a whole course.
    pub(crate) fn parts_with(&self, course: &Course<MapCoord>) -> &[Course<MapCoord>] {
        let courses = &self.event.courses;
        let range = || {
            let part = course.part.as_ref()?;
            let at = courses.iter().position(|c| std::ptr::eq(c, course))?;
            let start = at.checked_sub(part.number.checked_sub(1)? as usize)?;
            courses.get(start..start.checked_add(part.count as usize)?)
        };
        range().unwrap_or_default()
    }

    /// The course `name` of the event, or its parts.
    fn printed_as(&self, name: &str) -> Vec<&Course<MapCoord>> {
        let uncut = |c: &Course<MapCoord>| match &c.part {
            Some(part) => part.course == name,
            None => c.name == name,
        };
        self.event.courses.iter().filter(|c| uncut(c)).collect()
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

/// What the project rows with a `part` are compared with: the parts that print, by the rows that apply to them.
pub(crate) struct PrintedParts<'a> {
    /// The last part of each course that prints, 0 when it prints whole. Of a course with forks or loops the highest of
    /// its printed variations; without one it is missing, as is a course the file does not have.
    last: HashMap<&'a str, u32>,
    /// The parts that print.
    keys: HashSet<RowKey<'a>>,
    /// The controls that the parts with a number correction visit.
    visits: HashSet<(RowKey<'a>, &'a str)>,
}

impl<'a> PrintedParts<'a> {
    pub(crate) fn new(
        project: &'a Project,
        event: &'a FittedEvent,
        variations: &'a [CourseVariations],
    ) -> Self {
        let corrected: HashSet<RowKey<'_>> =
            project.numbers.iter().filter_map(|n| n.key()).collect();
        let mut printed = PrintedParts {
            last: HashMap::new(),
            keys: HashSet::new(),
            visits: HashSet::new(),
        };
        for course in &event.courses {
            let key = row_key_in(variations, course);
            let last = printed.last.entry(key.course).or_default();
            *last = (*last).max(key.part.unwrap_or_default());
            if key.part.is_none() {
                continue;
            }
            printed.keys.insert(key);
            if corrected.contains(&key) {
                let controls = course.stops.iter().map(|s| (key, s.control.as_str()));
                printed.visits.extend(controls);
            }
        }
        printed
    }

    /// Whether `key` is a part of a course that prints, so that [`Self::stale_row`] and [`Self::visits`] can judge its
    /// row.
    pub(crate) fn judges(&self, key: RowKey<'_>) -> bool {
        key.part.is_some() && self.last.contains_key(key.course)
    }

    /// The note about the row of `table` for `key` when its course prints without that part.
    pub(crate) fn stale_row(
        &self,
        table: RowTable,
        key: RowKey<'_>,
        control: Option<&str>,
    ) -> Option<PartNote> {
        let (part, &last) = (key.part?, self.last.get(key.course)?);
        (!self.keys.contains(&key)).then(|| PartNote::StaleRow {
            table,
            course: key.course.to_string(),
            part,
            last: (last > 0).then_some(last),
            control: control.map(str::to_string),
        })
    }

    /// Whether the part `key`, which has a number correction, visits `control`; for a part of a course with forks or
    /// loops, whether it does so in some printed variation.
    pub(crate) fn visits(&self, key: RowKey<'_>, control: &str) -> bool {
        self.visits.contains(&(key, control))
    }
}

/// Which parts share a sheet of paper, from the cuts in order (true: map flip). Pairs form from the front.
pub fn part_groups(flips: &[bool]) -> Vec<Vec<u32>> {
    let mut groups = vec![vec![1]];
    for (part, &flip) in (2..).zip(flips) {
        match groups.last_mut() {
            Some(paper) if flip && paper.len() == 1 => paper.push(part),
            _ => groups.push(vec![part]),
        }
    }
    groups
}

/// The groups of `parts`, all parts of one course in running order, as ranges of positions counted from `start`.
fn papers_of(parts: &[Course<MapCoord>], start: usize) -> Vec<Range<usize>> {
    let ends_with_flip = |c: &Course<MapCoord>| c.part.as_ref().is_some_and(|p| p.ends_with_flip);
    let cuts = parts.split_last().map_or(&[][..], |(_, before)| before);
    let flips: Vec<bool> = cuts.iter().map(ends_with_flip).collect();
    let mut next = start;
    let papers = part_groups(&flips).into_iter().map(|group| {
        let paper = next..next + group.len();
        next = paper.end;
        paper
    });
    papers.collect()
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
    use crate::sheet::course_length_m;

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

    /// The fixture where every control has a twin with the same code before and after it: another place, and at an
    /// exchange another kind.
    fn with_twins(event: &mut FittedEvent) {
        let twin = |c: &Control<MapCoord>, dx: i32, kind: ControlKind| {
            let mut c = c.clone();
            c.position = c.position.map(|p| MapCoord { x: p.x + dx, ..p });
            c.kind = kind;
            c
        };
        let own = std::mem::take(&mut event.controls);
        let before = own.iter().map(|c| twin(c, 7_000, ControlKind::MapExchange));
        let after = own.iter().map(|c| twin(c, -9_000, c.kind));
        event.controls = before.chain(own.iter().cloned()).chain(after).collect();
    }

    /// What cutting gives when core gets all controls and all special objects for every course and part.
    fn cut_by_core(event: &mut FittedEvent, data: &PartData) {
        let mut text = usize::MAX;
        for course in std::mem::take(&mut event.courses) {
            if part_count(&course, &event.controls) == 1 {
                event.courses.push(course);
                continue;
            }
            let length_m = course_length_m(&course, event, 4000);
            let shown = course.id.and_then(|id| data.show_finish.get(&id)).cloned();
            for mut part in course_parts(&course, &event.controls, &shown.unwrap_or_default()) {
                part.length_m = length_m;
                share_part_specials(&mut event.specials, data, &course.name, &part, &mut text)
                    .unwrap();
                event.courses.push(part);
            }
        }
    }

    #[test]
    fn the_short_lists_give_what_all_controls_and_objects_give() {
        let text = std::fs::read_to_string(FIXTURE).unwrap();
        for twins in [false, true] {
            let (project, mut event, data) = uncut(&text);
            if twins {
                with_twins(&mut event);
            }
            let mut expected = event.clone();
            cut_by_core(&mut expected, &data);
            split_courses(&project, &mut event, &[], &data, 4000).unwrap();
            assert!(event.courses.len() > 6);
            assert_eq!(event, expected, "twins: {twins}");
        }
    }

    #[test]
    fn a_course_is_cut_with_its_own_controls_only() {
        // A file may have 10,000 controls and 1,000 courses, so a list of all controls per course takes a minute.
        let text = std::fs::read_to_string(FIXTURE).unwrap();
        let (_, mut event, _) = uncut(&text);
        with_twins(&mut event);
        let pattern = event.controls[0].clone();
        event.controls.extend((0..10_000).map(|i| {
            let mut c = pattern.clone();
            c.code = format!("X{}", i % 5_000);
            c
        }));
        let index = ControlIndex::new(&event.controls);
        for course in &event.courses {
            let own = index.of(course);
            let codes: HashSet<&str> = course.stops.iter().map(|s| s.control.as_str()).collect();
            assert!(own.len() <= 2 * codes.len(), "{}", course.name);
            assert!(own.iter().all(|c| codes.contains(c.code.as_str())));
        }
    }

    #[test]
    fn a_part_meets_only_the_objects_that_name_its_course() {
        // 10,000 objects with 200 names each and 2,000 parts: every name per part takes ten seconds.
        let text = std::fs::read_to_string(FIXTURE).unwrap();
        let (_, mut event, _) = uncut(&text);
        let of_other = event.specials[2].clone();
        event.specials.splice(0..0, vec![of_other; 100]);
        let courses = ["Wechsel", "Wende"].map(String::from).into();
        let objects = Objects::new(std::mem::take(&mut event.specials), &courses);
        assert_eq!(objects.naming["Wechsel"], [100, 101]);
        assert!(!objects.naming.contains_key("Wende"));
        assert!(!objects.naming.contains_key("Wechsel-2"));
        assert_eq!(objects.into_specials().len(), 103);
    }
}
