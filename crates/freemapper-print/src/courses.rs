// SPDX-License-Identifier: AGPL-3.0-or-later

//! The project's courses: loading the course file the project names, fitting it to the map and comparing it
//! with the project file (ADR 0025). Assignments and number corrections that no longer match the course file
//! are reported, never dropped. This module sits above [`crate::course`], which knows nothing of the project
//! file, so that `course` can move into a crate of its own (ADR 0039).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use crate::appearance::{Appearance, AppearanceNote, FileAppearance};
use crate::course::fit::{FitError, FitNote, FitOptions};
use crate::course::model::{
    ControlKind, Course, FittedEvent, MAX_COURSE_FILE_BYTES, MAX_TOTAL_POINTS,
    MAX_TOTAL_TEXT_BYTES, NumberPlacement,
};
use crate::course::{
    CourseError, CourseNote, DescriptionTexts, PartData, fit, read_iof_xml, read_ppen_descriptions,
    read_ppen_parts, read_ppen_with_appearance, read_ppen_with_variations,
};
use crate::course::{CourseFilter, RawEvent, Special, SpecialStyles};
use crate::course::{TeamAssignments, Variations, read_team_assignments, variation_name};
use crate::describe::FileDescriptions;
use crate::export::uncut_name;
use crate::mask::{Mask, MaskPolygon};
use crate::omap::MapCoord;
use crate::omap::MapDocument;
use crate::overprint::applies;
use crate::parts::{PartNote, PrintedParts, SplitCourse, split_courses};
use crate::project::{
    CourseAppearance, LayoutSpec, LoadedProject, NumberCorrection, Project, RowKey, white_out_id,
};
use crate::render::page::RasterImage;
use crate::variations::{
    CourseVariations, FIRST_CODES, VariantRequest, VariationNote, has_code, split_variation_name,
};

/// Largest difference in direction (degrees) after which a course file's number placement counts as moved.
pub const BASE_TOLERANCE_DEG: f64 = 0.5;
/// Largest difference in gap (print mm) after which a course file's number placement counts as moved.
pub const BASE_TOLERANCE_MM: f64 = 0.05;

/// The course file, read and fitted to the map, with what the project file says that does not match.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedCourses {
    pub event: FittedEvent,
    /// What the reader found but does not support.
    pub notes: Vec<CourseNote>,
    /// What the fit found out.
    pub fit_notes: Vec<FitNote>,
    /// Entries of the project file that name courses or controls the course file does not have.
    pub stale: Vec<Stale>,
    /// The white-outs of the course file as mask variants `whiteout-<n>`, n = Purple Pen id (ADR 0048).
    pub white_outs: Vec<WhiteOut>,
    /// Masks that no course uses, and the white-outs the project file names by number.
    pub mask_notes: Vec<MaskNote>,
    /// The variation courses the reader can walk and what of each prints, in course order.
    pub variations: Vec<CourseVariations>,
    /// What the choice of variations found.
    pub variation_notes: Vec<VariationNote>,
    /// The courses that print in parts; the parts stand in `event` in their place.
    pub split: Vec<SplitCourse>,
    /// What cutting the courses into parts found, and which files the parts go to.
    pub part_notes: Vec<PartNote>,
    /// The look of the special objects of `event` and their images.
    pub looks: SpecialLook,
    /// How the courses look compared with the standard, from the settings of the course file.
    pub appearance: Appearance,
    /// What the appearance settings of the course file do.
    pub appearance_notes: Vec<AppearanceNote>,
    /// The description texts of the course file.
    pub descriptions: FileDescriptions,
}

/// What the special objects of a course file look like, keyed by their index in `FittedEvent::specials`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpecialLook {
    pub styles: SpecialStyles,
    /// The images that could be decoded.
    pub images: BTreeMap<usize, Arc<RasterImage>>,
}

impl SpecialLook {
    /// Decodes the images of `event`, at most [`MAX_SPECIAL_IMAGE_PIXELS`] pixels in all.
    fn new(event: &FittedEvent, styles: SpecialStyles) -> Self {
        let mut left = MAX_SPECIAL_IMAGE_PIXELS;
        let images = event
            .specials
            .iter()
            .enumerate()
            .filter_map(|(i, special)| {
                let Special::Image { data_base64, .. } = special else {
                    return None;
                };
                let image = crate::sheet::logo::embedded_image(data_base64, &mut left)?;
                Some((i, Arc::new(image)))
            })
            .collect();
        SpecialLook { styles, images }
    }

    /// The fonts of the texts on the sheet of the course whose [`Course::filter_name`] is `course` that the embedded
    /// font replaces, sorted.
    pub(crate) fn replaced_fonts(&self, event: &FittedEvent, course: &str) -> BTreeSet<String> {
        self.styles
            .texts
            .iter()
            .filter(|(i, look)| {
                event.specials.get(**i).is_some_and(
                    |s| matches!(s, Special::Text { courses, .. } if applies(courses, course)),
                ) && crate::render::fonts::substituted(&look.font)
            })
            .map(|(_, look)| look.font.clone())
            .collect()
    }
}

/// Most pixels the images of one course file may have together: two of the largest logos.
const MAX_SPECIAL_IMAGE_PIXELS: u64 = 50_000_000;

/// Where a number correction applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorrectionScope {
    Layout(String),
    Course(String),
    /// Part `part` of `course`.
    Part {
        course: String,
        part: u32,
    },
}

impl std::fmt::Display for CorrectionScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Layout(l) => write!(f, "layout {l}"),
            Self::Course(c) => write!(f, "course {c}"),
            Self::Part { course, part } => write!(f, "part {part} of course {course}"),
        }
    }
}

/// An entry of the project file that no longer matches the course file. The entry stays in the file.
#[derive(Debug, Clone, PartialEq)]
pub enum Stale {
    /// The assignment's course is not in the course file (renamed or removed).
    Assignment { course: String },
    /// The correction's control is not in the course file, or not in the course it names.
    Correction {
        control: String,
        scope: CorrectionScope,
    },
    /// A correction overrides a placement that the course file has changed since the correction was made.
    CorrectionOverridesChangedBase { control: String },
    /// The assignment of `course` names the white-out `mask` (`whiteout-<n>`), which the course file does not
    /// have; the course prints without a mask. Other unknown mask ids are refused when the project loads.
    Mask { course: String, mask: String },
    /// A row of `table` names `course`, a variation `<base> <code>` of the variation course `base`. A variation has
    /// no rows of its own, so the row has no effect; the rows of `base` apply.
    VariationRow {
        table: RowTable,
        course: String,
        base: String,
    },
    /// The assignment of `course` lists `variations`, and the course has no forks or loops; they have no effect.
    VariationsOnPlainCourse { course: String },
}

/// The table of the project file a row is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowTable {
    /// `[[assignments]]`
    Assignment,
    /// `[[numbers]]`
    Correction,
    /// `[[description_placements]]`
    DescriptionPlacement,
}

impl std::fmt::Display for RowTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Assignment => "[[assignments]]",
            Self::Correction => "[[numbers]]",
            Self::DescriptionPlacement => "[[description_placements]]",
        })
    }
}

impl std::fmt::Display for Stale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Assignment { course } => write!(
                f,
                "the assignment for course {course} names a course the course file does not have"
            ),
            Self::Correction { control, scope } => write!(
                f,
                "the number correction for control {control} ({scope}) names a control the course file does not have there"
            ),
            Self::CorrectionOverridesChangedBase { control } => write!(
                f,
                "the number correction for control {control} overrides a placement that has changed in the course file since"
            ),
            Self::Mask { course, mask } => write!(
                f,
                "the assignment for course {course} names the white-out {mask}, which the course file does not have"
            ),
            Self::VariationRow {
                table,
                course,
                base,
            } => write!(
                f,
                "the {table} row for {course} is ignored: it is a variation of course {base}, whose rows apply"
            ),
            Self::VariationsOnPlainCourse { course } => write!(
                f,
                "the variations of course {course} are ignored: it has no forks or loops"
            ),
        }
    }
}

impl Stale {
    /// Stale data is always a warning: `check` exits with 1.
    pub fn is_warning(&self) -> bool {
        true
    }
}

/// Whether the course file's placement `now` differs from the `seen` one a correction was made against.
pub fn base_changed(seen: &NumberPlacement, now: &NumberPlacement) -> bool {
    let turn = (seen.direction - now.direction).rem_euclid(360.0);
    let turn = turn.min(360.0 - turn);
    turn > BASE_TOLERANCE_DEG || (seen.gap_mm - now.gap_mm).abs() > BASE_TOLERANCE_MM
}

/// Why the course file could not be loaded. Every message names the file.
#[derive(Debug, thiserror::Error)]
pub enum CourseLoadError {
    #[error("cannot read course file {file}")]
    Io {
        file: String,
        source: std::io::Error,
    },
    #[error("course file {file} is not a regular file")]
    NotAFile { file: String },
    #[error("course file {file} is {bytes} bytes; at most {max} are read")]
    TooLarge {
        file: String,
        bytes: u64,
        max: usize,
    },
    #[error(
        "course file {file}: unknown file type; use `.ppen` (Purple Pen) or `.xml` (IOF XML 3.0)"
    )]
    UnknownType { file: String },
    /// The reader's error is the `source`, not part of the message, so that a chain prints it once.
    #[error("course file {file}")]
    Read { file: String, source: CourseError },
    /// The fit's error is the `source`, not part of the message.
    #[error("course file {file}")]
    Fit { file: String, source: FitError },
    /// The team table of `[sources] assignments` cannot be read; the reader's error is the `source`. `Io`,
    /// `NotAFile` and `TooLarge` name the team table when it is the file that fails.
    #[error("team table {file}")]
    Teams { file: String, source: CourseError },
}

/// The course file `[sources] courses` names, read but not yet fitted: the event, the variation courses of a
/// `.ppen` (none for IOF XML) and the team table `[sources] assignments` names.
#[derive(Debug, Clone)]
pub struct CourseFile {
    /// The course file's path as messages name it.
    pub file: String,
    pub raw: RawEvent,
    pub variations: Variations,
    /// The look of the special objects of `raw`; empty for an IOF XML file.
    pub styles: SpecialStyles,
    /// The appearance settings of the file.
    pub appearance: FileAppearance,
    /// The description texts of the file, or why they could not be read.
    pub descriptions: Result<DescriptionTexts, String>,
    /// What the file says about single parts of its courses; empty for an IOF XML file.
    pub parts: PartData,
    /// The courses that the project file prints whole (`split = false`).
    pub unsplit: BTreeSet<String>,
    pub teams: Option<TeamAssignments>,
}

/// Reads the course file `[sources] courses` names, chooses the reader by extension (`.ppen`, `.xml`, any
/// case), and the team table of `[sources] assignments`. `None` without a course source.
pub fn read_course_file(project: &LoadedProject) -> Result<Option<CourseFile>, CourseLoadError> {
    let sources = &project.project.sources;
    let Some(rel) = &sources.courses else {
        return Ok(None);
    };
    let path = project.resolve(rel);
    let file = path.display().to_string();
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    let ppen = match ext.as_deref() {
        Some("ppen") => true,
        Some("xml") => false,
        _ => return Err(CourseLoadError::UnknownType { file }),
    };
    let bytes = read_capped(&path, &file)?;
    let read = if ppen {
        // All readers give the same event, so the styles fit the special objects of the first.
        read_ppen_with_variations(&bytes).and_then(|(raw, variations)| {
            let (styles, look) = styles_and_appearance(&bytes)?;
            // The texts cost the file nothing else when they cannot be read.
            let texts = read_ppen_descriptions(&bytes).map_err(|e| e.to_string());
            let parts = read_ppen_parts(&bytes)?;
            Ok((raw, variations, styles, look, texts, parts))
        })
    } else {
        read_iof_xml(&bytes).map(|raw| {
            let (variations, styles, look, parts) = Default::default();
            (raw, variations, styles, look, Ok(Default::default()), parts)
        })
    };
    let (raw, variations, styles, appearance, descriptions, parts) =
        read.map_err(|source| CourseLoadError::Read {
            file: file.clone(),
            source,
        })?;
    let teams = match &sources.assignments {
        Some(rel) => {
            let path = project.resolve(rel);
            let file = path.display().to_string();
            let bytes = read_capped(&path, &file)?;
            Some(
                read_team_assignments(&bytes)
                    .map_err(|source| CourseLoadError::Teams { file, source })?,
            )
        }
        None => None,
    };
    let rows = project.project.assignments.iter();
    let unsplit = rows.filter(|a| a.part.is_none() && !a.split);
    Ok(Some(CourseFile {
        file,
        raw,
        variations,
        styles,
        appearance,
        descriptions,
        parts,
        unsplit: unsplit.map(|a| a.course.clone()).collect(),
        teams,
    }))
}

/// The look of the special objects and the appearance settings of a `.ppen`. A setting without a usable value costs the
/// file its settings and nothing else.
fn styles_and_appearance(bytes: &[u8]) -> Result<(SpecialStyles, FileAppearance), CourseError> {
    let (_, styles, appearance) = read_ppen_with_appearance(bytes)?;
    let appearance = appearance.map_or_else(
        |e| FileAppearance::NotRead(e.to_string()),
        FileAppearance::Read,
    );
    Ok((styles, appearance))
}

/// Chooses the variations that print (see [`crate::variations`]), expands them into the event at the place of
/// their course, fits the event to `map` and lists the stale entries of the project file, corrections over a
/// changed course file placement included ([`crate::numbers::changed_bases`]). Last it puts the parts of every course
/// with map exchanges in the place of the course ([`crate::parts`]); the notes before that look at whole courses.
///
/// Each variation is inserted where its course would stand, in the order chosen, and the special objects of the
/// course apply to it. A variation whose name a course of the event has is left out ([`VariationNote::NameTaken`]).
/// The copies are paid from the point budget of a read: more than `MAX_TOTAL_POINTS` points in all is
/// [`CourseError::Limit`], and so are more in all with the parts, or more than `MAX_TOTAL_TEXT_BYTES` of variation
/// names in the special objects. The reader's [`CourseNote::Variations`] is dropped for every course the variation
/// notes speak of or that prints a variation.
pub fn fit_course_file(
    project: &LoadedProject,
    map: &MapDocument,
    file: CourseFile,
    request: &VariantRequest,
) -> Result<LoadedCourses, CourseLoadError> {
    let (choice, mut variation_notes) =
        crate::variations::choose(&project.project.assignments, &file, request);
    let variation_rows = variation_rows(&project.project, &file);
    let CourseFile {
        file,
        mut raw,
        variations: read,
        styles,
        appearance,
        descriptions,
        parts,
        ..
    } = file;
    let mut descriptions = match descriptions {
        Ok(texts) => FileDescriptions {
            texts,
            ..Default::default()
        },
        Err(reason) => FileDescriptions {
            not_read: Some(reason),
            ..Default::default()
        },
    };
    let (appearance, appearance_notes) = Appearance::new(
        &appearance,
        project.project.sources.course_appearance == CourseAppearance::File,
        &project.rules,
    );
    let variations = expand_chosen(
        &mut raw,
        &read,
        choice,
        &mut variation_notes,
        &mut descriptions,
        MAX_TOTAL_POINTS,
    )
    .and_then(|variations| {
        share_with_variations(&mut raw.specials, &variations, MAX_TOTAL_TEXT_BYTES)?;
        Ok(variations)
    })
    .map_err(|what| CourseLoadError::Read {
        file: file.clone(),
        source: CourseError::Limit(what),
    })?;
    // The reader names every variation course as left out; the variation notes say more now.
    raw.notes.retain(|n| match n {
        CourseNote::Variations(course) => {
            !variation_notes.iter().any(|v| v.course() == Some(course))
                && !variations
                    .iter()
                    .any(|v| &v.course == course && !v.chosen.is_empty())
        }
        // The sheet prints a map issue point as one, not as a start.
        CourseNote::MapIssueAsStart(_) => false,
        _ => true,
    });
    let s = &project.project.sources;
    let options = FitOptions {
        y_axis: s.course_y_axis,
        check_georef: s.course_georef_check,
    };
    let fitted = fit(raw, map, &options).map_err(|source| CourseLoadError::Fit {
        file: file.clone(),
        source,
    })?;
    let mut event = fitted.event;
    let refused: Vec<String> = read.refused.iter().map(|r| r.name.clone()).collect();
    variation_notes.extend(not_visited(&project.project, &event, &variations));
    let rows: Vec<RowKey<'_>> = event
        .courses
        .iter()
        .map(|c| row_key_in(&variations, c))
        .collect();
    let changed_bases = crate::numbers::changed_bases(project, &event, &rows);
    // Everything above looks at whole courses.
    let (split, part_notes) = split_courses(
        &project.project,
        &mut event,
        &variations,
        &parts,
        map.georef.scale_denominator,
    )
    .map_err(|source| CourseLoadError::Read {
        file: file.clone(),
        source,
    })?;
    // The filters of the special objects name the parts now.
    let white_outs = white_outs_of(&event);
    let (mut stale, stale_part_rows) = stale_entries(
        &project.project,
        &event,
        &white_outs,
        &variations,
        &refused,
        &variation_rows,
    );
    stale.extend(changed_bases);
    let mask_notes = mask_notes(&project.project, &event, &white_outs, &variations);
    let mut notes = event.notes.clone();
    let looks = SpecialLook::new(&event, styles);
    for note in undrawn_specials(&event, &looks) {
        if !notes.contains(&note) {
            notes.push(note);
        }
    }
    let mut loaded = LoadedCourses {
        notes,
        event,
        fit_notes: fitted.notes,
        stale,
        white_outs,
        mask_notes,
        variations,
        variation_notes,
        split,
        part_notes,
        looks,
        appearance,
        appearance_notes,
        descriptions,
    };
    let of_parts = crate::export::part_notes(&project.project, &loaded);
    loaded.part_notes.extend(of_parts);
    loaded.part_notes.extend(stale_part_rows);
    Ok(loaded)
}

/// Reads the course file `[sources] courses` names, fits it to `map` with the variations the project file and
/// the team table choose, and lists the stale entries of the project file ([`read_course_file`],
/// [`fit_course_file`]). `None` without a course source.
pub fn load_courses(
    project: &LoadedProject,
    map: &MapDocument,
) -> Result<Option<LoadedCourses>, CourseLoadError> {
    read_course_file(project)?
        .map(|file| fit_course_file(project, map, file, &VariantRequest::default()))
        .transpose()
}

/// Expands the codes of `choice` (one list per course of `read`, in course order) into `raw` and returns what
/// prints of each course. Each variation goes where its course would stand, in the order chosen. A variation whose
/// name a course of the event already has is left out with [`VariationNote::NameTaken`]: a plain course, or, when
/// two variation courses share a name, the same variation of the earlier one (the first wins). `descriptions` learns
/// which visits each variation runs through. The copies are paid from `max_points` minus the points already in
/// `raw`; an overrun is the message of a `CourseError::Limit`. The names are looked up in a set; each insertion moves
/// the courses after it, which [`crate::variations::MAX_PRINTED_VARIATIONS`] bounds together with the reader's
/// course cap.
fn expand_chosen(
    raw: &mut RawEvent,
    read: &Variations,
    choice: Vec<Vec<String>>,
    notes: &mut Vec<VariationNote>,
    descriptions: &mut FileDescriptions,
    max_points: usize,
) -> Result<Vec<CourseVariations>, String> {
    let mut budget = max_points.saturating_sub(raw.points());
    let mut inserted = 0;
    let mut variations = Vec::with_capacity(read.courses.len());
    let mut taken: HashSet<String> = raw.courses.iter().map(|c| c.name.clone()).collect();
    for (vc, codes) in read.courses.iter().zip(choice) {
        let mut printed = Vec::new();
        for code in codes {
            let name = variation_name(&vc.name, &code);
            if !taken.insert(name.clone()) {
                notes.push(VariationNote::NameTaken {
                    course: vc.name.clone(),
                    name,
                });
                continue;
            }
            let course = vc.expand(&code).map_err(|err| err.to_string())?;
            budget = budget.checked_sub(course.points()).ok_or_else(|| {
                format!(
                    "more than {max_points} points, gaps and special points in all courses and the chosen variations together"
                )
            })?;
            let visits = vc.visits(&code).map_err(|err| err.to_string())?;
            descriptions.variations.insert(name.clone(), visits);
            let at = (vc.index + inserted).min(raw.courses.len());
            raw.courses.insert(at, course);
            inserted += 1;
            printed.push(code);
        }
        variations.push(CourseVariations {
            course: vc.name.clone(),
            count: vc.count(),
            count_saturated: vc.count() == u64::MAX,
            first_codes: vc.first_codes(FIRST_CODES),
            chosen: printed,
            controls: vc.controls(),
            print_scale_hint: vc.print_scale_hint,
        });
    }
    Ok(variations)
}

/// Lets every special object that names a course apply to the printed variations of that course as well.
///
/// The names of printed variations are taken off the lists first. A course that prints whole keeps its name to itself
/// ([`VariationNote::NameTaken`]), so such an entry means a course that does not print under it: one with forks of
/// its own, or one the reader refused. Its objects are not the variation's.
///
/// Each added name takes its length and the size of a `String` from `max_text`; an overrun is the message of a
/// `CourseError::Limit`.
fn share_with_variations<P>(
    specials: &mut [Special<P>],
    variations: &[CourseVariations],
    max_text: usize,
) -> Result<(), String> {
    let mut printed: HashMap<&str, Vec<String>> = HashMap::new();
    for v in variations {
        let names = v.chosen.iter().map(|code| variation_name(&v.course, code));
        printed.entry(&v.course).or_default().extend(names);
    }
    let taken: HashSet<&String> = printed.values().flatten().collect();
    let mut left = max_text;
    for special in specials {
        let CourseFilter::Only(names) = courses_mut(special) else {
            continue;
        };
        // Two courses of one name are on the list twice.
        let courses: BTreeSet<&str> = names.iter().map(String::as_str).collect();
        let added: Vec<&String> = courses
            .into_iter()
            .filter_map(|course| printed.get(course))
            .flatten()
            .collect();
        names.retain(|n| !taken.contains(n));
        for name in added {
            left = left
                .checked_sub(name.len() + size_of::<String>())
                .ok_or_else(|| {
                    format!(
                        "more than {} MiB of variation names in the special objects",
                        MAX_TOTAL_TEXT_BYTES / (1024 * 1024)
                    )
                })?;
            names.push(name.clone());
        }
    }
    Ok(())
}

/// The courses `special` applies to, to change them; core gives them out only to read. The match lists every kind,
/// so a new one in core has to be added here.
fn courses_mut<P>(special: &mut Special<P>) -> &mut CourseFilter {
    match special {
        Special::OutOfBounds { courses, .. }
        | Special::Dangerous { courses, .. }
        | Special::ForbiddenRoute { courses, .. }
        | Special::Boundary { courses, .. }
        | Special::MarkedRoute { courses, .. }
        | Special::FirstAid { courses, .. }
        | Special::Water { courses, .. }
        | Special::Text { courses, .. }
        | Special::Line { courses, .. }
        | Special::RegistrationMark { courses, .. }
        | Special::OptionalCrossing { courses, .. }
        | Special::TemporaryConstruction { courses, .. }
        | Special::Image { courses, .. }
        | Special::Descriptions { courses, .. }
        | Special::Rectangle { courses, .. }
        | Special::Ellipse { courses, .. }
        | Special::WhiteOut { courses, .. } => courses,
    }
}

/// A [`VariationNote::ControlNotVisited`] for each printed variation and each number correction of its base
/// course whose control the variation does not visit, once per variation and control.
fn not_visited(
    project: &Project,
    event: &FittedEvent,
    variations: &[CourseVariations],
) -> Vec<VariationNote> {
    let by_name: HashMap<&str, &Course<MapCoord>> = event
        .courses
        .iter()
        .rev()
        .map(|c| (c.name.as_str(), c))
        .collect();
    let mut out = Vec::new();
    for n in &project.numbers {
        let Some(base) = &n.course else { continue };
        let Some(v) = variations.iter().find(|v| &v.course == base) else {
            continue;
        };
        for code in &v.chosen {
            let name = variation_name(base, code);
            let visits = by_name
                .get(name.as_str())
                .is_some_and(|c| c.stops.iter().any(|s| s.control == n.control));
            let note = VariationNote::ControlNotVisited {
                course: name,
                control: n.control.clone(),
            };
            if !visits && !out.contains(&note) {
                out.push(note);
            }
        }
    }
    out
}

impl LoadedCourses {
    /// The project rows (assignment, mask, description placement, number corrections) that apply to the event
    /// course `course`: those of the variation course for a printed variation, else those of `course` itself. For
    /// a part they are the part's rows of the course it was cut from, a variation's part included.
    pub fn row_key<'a>(&'a self, course: &'a Course<MapCoord>) -> RowKey<'a> {
        row_key_in(&self.variations, course)
    }

    /// The project rows of `course`, one of the courses of the event, for a message that tells how to change its sheet.
    pub fn sheet_rows(&self, course: &Course<MapCoord>) -> SheetRows {
        let key = self.row_key(course);
        let named = self.course(&course.name);
        // A variation has the rows of its course, so two of them with the same rows are sheets of one course. The rows
        // of a whole course count for the parts of another one of its name too.
        let is_variation = |c: &Course<MapCoord>| self.row_key(c).course != uncut_name(c);
        let also_mine = |c: &Course<MapCoord>| {
            let other = self.row_key(c);
            !std::ptr::eq(c, course)
                && other.course == key.course
                && (key.part.is_none() || other.part == key.part)
                && !(is_variation(c) && is_variation(course))
        };
        SheetRows {
            course: key.course.to_string(),
            part: key.part,
            by_name: named.is_some_and(|c| std::ptr::eq(c, course)),
            taken: named.is_none_or(|c| self.row_key(c) != key),
            shared: self.event.courses.iter().any(also_mine),
        }
    }
}

/// The project rows of a sheet, and whether a command reaches them by the name printed on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetRows {
    /// The course of the rows ([`LoadedCourses::row_key`]).
    pub course: String,
    /// The part, from 1; `None` for a whole course.
    pub part: Option<u32>,
    /// The printed name means this sheet where a command takes a course ([`LoadedCourses::named`]). Otherwise a command
    /// with that name would change another course, so a message gives the row to write.
    pub by_name: bool,
    /// The printed name means a sheet with other rows. When it means neither that nor this sheet (`by_name`), it means
    /// the sheet of an earlier course of the same name.
    pub taken: bool,
    /// Another course of the same name prints a sheet that these rows apply to as well, so a change of them changes both.
    /// The name is the one in the course file: a plain course `Gabel` shares its rows with the variation `Gabel A` of a
    /// course `Gabel` with forks. The variations of one course do not count as courses of one name.
    pub shared: bool,
}

/// [`LoadedCourses::row_key`] over `variations`.
pub(crate) fn row_key_in<'a>(
    variations: &'a [CourseVariations],
    course: &'a Course<MapCoord>,
) -> RowKey<'a> {
    let (uncut, part) = match &course.part {
        Some(p) => (p.course.as_str(), Some(p.number)),
        None => (course.name.as_str(), None),
    };
    RowKey {
        course: base_course(variations, uncut),
        part,
    }
}

/// The variation course that the printed variation `course` belongs to, else `course`. One call compares with every
/// variation course (at most the reader's `MAX_COURSES`) and with the chosen codes of the one it matches (at most
/// `MAX_CHOSEN_VARIATIONS`); the callers make one call per printed course, of which
/// [`crate::variations::MAX_PRINTED_VARIATIONS`] bounds the variations.
pub(crate) fn base_course<'a>(variations: &'a [CourseVariations], course: &'a str) -> &'a str {
    variations
        .iter()
        .find(|v| {
            course
                .strip_prefix(v.course.as_str())
                .and_then(|rest| rest.strip_prefix(' '))
                .is_some_and(|code| v.chosen.iter().any(|c| c == code))
        })
        .map_or(course, |v| v.course.as_str())
}

/// The file's bytes, after it proved to be a regular file within [`MAX_COURSE_FILE_BYTES`]. The read is
/// capped again, because a file can grow after the size check.
fn read_capped(path: &Path, file: &str) -> Result<Vec<u8>, CourseLoadError> {
    use std::io::Read;
    let io = |source| CourseLoadError::Io {
        file: file.to_string(),
        source,
    };
    let meta = std::fs::metadata(path).map_err(io)?;
    if !meta.is_file() {
        return Err(CourseLoadError::NotAFile {
            file: file.to_string(),
        });
    }
    let too_large = |bytes| CourseLoadError::TooLarge {
        file: file.to_string(),
        bytes,
        max: MAX_COURSE_FILE_BYTES,
    };
    if meta.len() > MAX_COURSE_FILE_BYTES as u64 {
        return Err(too_large(meta.len()));
    }
    let limit = MAX_COURSE_FILE_BYTES as u64 + 1;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(io)?
        .take(limit)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if bytes.len() as u64 > MAX_COURSE_FILE_BYTES as u64 {
        return Err(too_large(bytes.len() as u64));
    }
    Ok(bytes)
}

/// The course names of the rows of `project` (assignments, course-scoped number corrections, description
/// placements) that name a variation `<course> <code>` of a variation course of `file`, each with that course.
/// A course of that name, plain, with forks or loops or refused by the reader, is a course of its own, and its rows are
/// its own.
fn variation_rows(project: &Project, file: &CourseFile) -> HashMap<String, String> {
    let plain = file.raw.courses.iter().map(|c| &c.name);
    let forked = file.variations.courses.iter().map(|c| &c.name);
    let refused = file.variations.refused.iter().map(|r| &r.name);
    let own: HashSet<&String> = plain.chain(forked).chain(refused).collect();
    let names = project
        .assignments
        .iter()
        .map(|a| &a.course)
        .chain(project.numbers.iter().filter_map(|n| n.course.as_ref()))
        .chain(project.description_placements.iter().map(|d| &d.course));
    let mut rows = HashMap::new();
    for name in names {
        if own.contains(name) {
            continue;
        }
        if let Some((vc, code)) = split_variation_name(&file.variations.courses, name)
            && has_code(vc, code)
        {
            rows.insert(name.clone(), vc.name.clone());
        }
    }
    rows
}

/// The entries of `project` that name courses or controls the course file does not have. A variation course
/// (`variations`, or a course the reader refused, `refused`) counts as a course of the file whether a variation
/// of it prints or not; a correction scoped to it is stale only when no variation visits its control. A row that
/// names a variation (`variation_rows`, from [`variation_rows`]) is [`Stale::VariationRow`] and nothing else, and
/// `variations` on the assignment of a course without forks or loops is [`Stale::VariationsOnPlainCourse`].
///
/// Second come the rows for a part that does not print ([`PartNote::StaleRow`]), one note per row and no other. A
/// correction for a part that prints is stale when that part does not visit its control. `event` holds the parts in the
/// place of their courses; every other row is compared with the whole course.
fn stale_entries(
    project: &Project,
    event: &FittedEvent,
    white_outs: &[WhiteOut],
    variations: &[CourseVariations],
    refused: &[String],
    variation_rows: &HashMap<String, String>,
) -> (Vec<Stale>, Vec<PartNote>) {
    let by_name = sheets_by_name(&event.courses);
    let parts = PrintedParts::new(project, event, variations);
    let mut part_rows = Vec::new();
    let variation_by_name: HashMap<&str, &CourseVariations> = variations
        .iter()
        .rev()
        .map(|v| (v.course.as_str(), v))
        .collect();
    let refused: HashSet<&str> = refused.iter().map(String::as_str).collect();
    let variation = |name: &str| variation_by_name.get(name).copied();
    let has_course = |name: &str| {
        by_name.contains_key(name) || variation(name).is_some() || refused.contains(name)
    };
    let stops = |c: &Course<_>, control: &str| c.stops.iter().any(|s| s.control == control);
    let visits = |v: &CourseVariations, control: &str| v.controls.iter().any(|c| c == control);
    let variation_row = |table, course: &str| {
        variation_rows.get(course).map(|base| Stale::VariationRow {
            table,
            course: course.to_string(),
            base: base.clone(),
        })
    };
    // The table, the course and the control or mask of each row looked at. The rows of a course and of its parts would
    // repeat one note.
    let mut seen: HashSet<(RowTable, &str, &str)> = HashSet::new();
    let mut stale = Vec::new();
    for a in &project.assignments {
        let first = seen.insert((RowTable::Assignment, &a.course, ""));
        if let Some(row) = variation_row(RowTable::Assignment, &a.course) {
            stale.extend(first.then_some(row));
        } else if !has_course(&a.course) {
            stale.extend(first.then(|| Stale::Assignment {
                course: a.course.clone(),
            }));
        } else if let Some(row) = parts.stale_row(RowTable::Assignment, a.key(), None) {
            part_rows.push(row);
        } else if !a.variations.is_empty()
            && variation(&a.course).is_none()
            && !refused.contains(a.course.as_str())
        {
            stale.push(Stale::VariationsOnPlainCourse {
                course: a.course.clone(),
            });
        }
    }
    // The loader refused every other unknown id; a `whiteout-<n>` waits for the course file.
    for a in &project.assignments {
        if let Some(m) = &a.mask
            && parts
                .stale_row(RowTable::Assignment, a.key(), None)
                .is_none()
            && !project.masks.iter().any(|own| &own.id == m)
            && !white_outs.iter().any(|w| &w.mask.id == m)
            && seen.insert((RowTable::Assignment, &a.course, m))
        {
            stale.push(Stale::Mask {
                course: a.course.clone(),
                mask: m.clone(),
            });
        }
    }
    for n in &project.numbers {
        if let Some(key) = n.key().filter(|key| parts.judges(*key)) {
            if let Some(row) = parts.stale_row(RowTable::Correction, key, Some(&n.control)) {
                part_rows.push(row);
            } else if !parts.visits(key, &n.control) {
                stale.push(Stale::Correction {
                    control: n.control.clone(),
                    scope: CorrectionScope::Part {
                        course: key.course.to_string(),
                        part: key.part.unwrap_or_default(),
                    },
                });
            }
            continue;
        }
        if let Some(course) = &n.course
            && !seen.insert((RowTable::Correction, course, &n.control))
        {
            continue;
        }
        if let Some(row) = n
            .course
            .as_deref()
            .and_then(|c| variation_row(RowTable::Correction, c))
        {
            stale.push(row);
            continue;
        }
        let found = match (&n.layout, &n.course) {
            (_, Some(course)) => {
                by_name
                    .get(course.as_str())
                    .is_some_and(|sheets| sheets.iter().any(|c| stops(c, &n.control)))
                    || variation(course).is_some_and(|v| visits(v, &n.control))
                    || refused.contains(course.as_str())
            }
            _ => {
                event.courses.iter().any(|c| stops(c, &n.control))
                    || variations.iter().any(|v| visits(v, &n.control))
            }
        };
        if !found {
            stale.push(Stale::Correction {
                control: n.control.clone(),
                scope: scope_of(n),
            });
        }
    }
    for d in &project.description_placements {
        if let Some(row) = parts.stale_row(RowTable::DescriptionPlacement, d.key(), None) {
            part_rows.push(row);
            continue;
        }
        if !seen.insert((RowTable::DescriptionPlacement, &d.course, "")) {
            continue;
        }
        stale.extend(variation_row(RowTable::DescriptionPlacement, &d.course));
    }
    (stale, part_rows)
}

/// The sheets by the name their course has in the course file or as a printed variation, so the parts of a course under
/// the name of the course. Several courses may have one name; a project row for it applies to all of them.
fn sheets_by_name(courses: &[Course<MapCoord>]) -> HashMap<&str, Vec<&Course<MapCoord>>> {
    let mut by_name: HashMap<_, Vec<_>> = HashMap::new();
    for course in courses {
        by_name.entry(uncut_name(course)).or_default().push(course);
    }
    by_name
}

fn scope_of(n: &NumberCorrection) -> CorrectionScope {
    match (&n.course, &n.layout) {
        (Some(c), _) => CorrectionScope::Course(c.clone()),
        (None, l) => CorrectionScope::Layout(l.clone().unwrap_or_default()),
    }
}

/// A remark about a layout choice. Information only: it does not count for `check`'s exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutNote {
    /// The course has no assignment; it prints on the first layout.
    DefaultLayout { course: String, layout: String },
}

impl LayoutNote {
    pub fn is_warning(&self) -> bool {
        false
    }
}

/// The layout a course or part prints on: its assignment's ([`Project::assignment`]), otherwise the first
/// layout (with the note).
/// Requires at least one layout in `project`; `project::load` guarantees that, and that assignments name
/// known layouts.
pub fn layout_for<'a>(
    project: &'a Project,
    key: RowKey<'_>,
) -> (&'a LayoutSpec, Option<LayoutNote>) {
    let assigned = project
        .assignment(key)
        .and_then(|a| project.layouts.iter().find(|l| l.id == a.layout));
    match assigned {
        Some(l) => (l, None),
        None => {
            let first = &project.layouts[0];
            (
                first,
                Some(LayoutNote::DefaultLayout {
                    course: key.course.to_string(),
                    layout: first.id.clone(),
                }),
            )
        }
    }
}

/// A stop of a course as messages name it (ruling R13): the start and the finish by their kind, every other stop
/// by its code. Each keeps its code for where the user has to type it, such as `--radius-for`. Purple Pen gives
/// the start and the finish no code of their own, so theirs (`STA1`, `FIN1`) mean little to a reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopName {
    Start(String),
    Control(String),
    Finish(String),
}

impl StopName {
    /// The name of a stop with the code `code` and the effective kind `kind`.
    pub fn new(code: &str, kind: ControlKind) -> Self {
        let code = code.to_string();
        match kind {
            ControlKind::Start => StopName::Start(code),
            ControlKind::Finish => StopName::Finish(code),
            _ => StopName::Control(code),
        }
    }

    /// The name of the `i`-th stop of `course`: its kind in the course, else its control's kind.
    pub fn of(course: &Course<MapCoord>, event: &FittedEvent, i: usize) -> Self {
        let stop = &course.stops[i];
        let control = event.controls.iter().find(|c| c.code == stop.control);
        if stop.kind.is_none() && control.is_some_and(crate::course::Control::is_map_issue) {
            // A map issue point is no start of its own, so its code names it.
            return StopName::Control(stop.control.clone());
        }
        let kind = control.map_or(ControlKind::Control, |c| stop.kind.unwrap_or(c.kind));
        StopName::new(&stop.control, kind)
    }

    pub fn code(&self) -> &str {
        match self {
            StopName::Start(c) | StopName::Control(c) | StopName::Finish(c) => c,
        }
    }
}

/// A white-out of the course file as a mask variant, with the courses it applies to.
#[derive(Debug, Clone, PartialEq)]
pub struct WhiteOut {
    pub mask: Mask,
    pub courses: CourseFilter,
}

/// A remark about the mask variants.
#[derive(Debug, Clone, PartialEq)]
pub enum MaskNote {
    /// No assignment names the mask and no white-out of the course file has its id. Information only.
    MaskUnused { id: String },
    /// The project file names the white-out `id` (`whiteout-<n>`) for `course`: its assignment names it, or
    /// (`stand_in`) a `[[masks]]` entry with that id takes its place on the course's sheet. `n` counts the
    /// white-outs in course file order, so deleting or reordering one in Purple Pen moves the reference to another
    /// area without a warning. `centre` is the middle of the white-out's box (map mm, y up), so that a changed
    /// target shows (ruling R16). Information only.
    WhiteOutByNumber {
        course: String,
        id: String,
        centre: [f64; 2],
        stand_in: bool,
    },
}

impl MaskNote {
    pub fn is_warning(&self) -> bool {
        false
    }
}

/// A mask a course prints with: a `[[masks]]` entry of the project file, or a white-out of the course file.
#[derive(Debug, Clone, PartialEq)]
pub enum MaskRef<'a> {
    Project(&'a Mask),
    WhiteOut(Mask),
}

impl MaskRef<'_> {
    pub fn mask(&self) -> &Mask {
        match self {
            MaskRef::Project(m) => m,
            MaskRef::WhiteOut(m) => m,
        }
    }
}

/// The masks `course` prints with (ADR 0045, ruling R8). The assignment is that of [`LoadedCourses::row_key`];
/// white-outs filter by [`Course::filter_name`], as every special object. With a `mask` in its assignment
/// ([`Project::mask_id`], where `no_mask` on a part counts as none), that one only: a
/// `[[masks]]` entry, or the named white-out (none when the course file lacks it, [`Stale::Mask`]). Otherwise
/// every white-out whose filter names the course, read as for every special object (all courses, or the listed
/// ones), in file order; a `[[masks]]` entry with a white-out's id (`whiteout-<n>`) stands in for it. Each entry is
/// applied as a clip of its own, so the masked areas unite and overlapping white-outs need no union here.
/// White-outs are not checked like hand-written masks: Purple Pen draws them as they are, and refusing one would
/// show the map it covers.
pub fn mask_for<'a>(
    project: &'a Project,
    loaded: &LoadedCourses,
    course: &Course<MapCoord>,
) -> Vec<MaskRef<'a>> {
    let own = |id: &str| project.masks.iter().find(|m| m.id == id);
    if let Some(id) = project.mask_id(loaded.row_key(course)) {
        return match own(id) {
            Some(m) => vec![MaskRef::Project(m)],
            None => loaded
                .white_outs
                .iter()
                .filter(|w| w.mask.id == id)
                .map(|w| MaskRef::WhiteOut(w.mask.clone()))
                .collect(),
        };
    }
    let name = course.filter_name();
    loaded
        .white_outs
        .iter()
        .filter(|w| applies(&w.courses, &name))
        .map(|w| match own(&w.mask.id) {
            Some(m) => MaskRef::Project(m),
            None => MaskRef::WhiteOut(w.mask.clone()),
        })
        .collect()
}

/// A note for every special object the reader reads and the print does not draw, named as the reader names a kind
/// it does not know (ADR 0092). The match lists every kind, so a new one in the core has to be sorted in here.
fn undrawn_specials(event: &FittedEvent, looks: &SpecialLook) -> impl Iterator<Item = CourseNote> {
    event
        .specials
        .iter()
        .enumerate()
        .filter_map(|(i, special)| {
            let kind = match special {
                // Neither PNG nor JPEG, damaged or too large.
                Special::Image { .. } if !looks.images.contains_key(&i) => "image",
                // The print puts the description box where the layout says, not where Purple Pen has it.
                Special::Descriptions { .. }
                | Special::Image { .. }
                | Special::RegistrationMark { .. }
                | Special::OptionalCrossing { .. }
                | Special::TemporaryConstruction { .. }
                | Special::OutOfBounds { .. }
                | Special::Dangerous { .. }
                | Special::ForbiddenRoute { .. }
                | Special::Boundary { .. }
                | Special::MarkedRoute { .. }
                | Special::FirstAid { .. }
                | Special::Water { .. }
                | Special::Text { .. }
                | Special::Line { .. }
                | Special::Rectangle { .. }
                | Special::Ellipse { .. }
                | Special::WhiteOut { .. } => return None,
            };
            Some(CourseNote::UnknownElement(format!("special:{kind}")))
        })
        .collect::<Vec<_>>()
        .into_iter()
}

/// The white-outs of `event` as mask variants `whiteout-1`, `whiteout-2` … in file order. The first ring is the
/// outline, any further ones holes; points in map mm, y up, as in a `[[masks]]` table.
fn white_outs_of(event: &FittedEvent) -> Vec<WhiteOut> {
    let pt = |c: &MapCoord| [f64::from(c.x) / 1000.0, -f64::from(c.y) / 1000.0];
    let found = event
        .specials
        .iter()
        .filter_map(|s| match s {
            Special::WhiteOut { rings, courses, id } => Some((rings, courses, *id)),
            _ => None,
        })
        .collect::<Vec<_>>();
    // Purple Pen's own ids survive a deleted or reordered white-out; file order is the fallback when any id
    // is missing, zero or repeated.
    let by_id = {
        let mut seen = std::collections::HashSet::new();
        found
            .iter()
            .all(|(_, _, id)| id.is_some_and(|n| n > 0 && seen.insert(n)))
    };
    found
        .into_iter()
        .enumerate()
        .map(|(i, (rings, courses, id))| {
            let mut rings = rings.iter().map(|r| r.iter().map(pt).collect::<Vec<_>>());
            let outline = rings.next().unwrap_or_default();
            WhiteOut {
                mask: Mask {
                    id: white_out_id(match id {
                        Some(n) if by_id => n as usize,
                        _ => i + 1,
                    }),
                    polygons: vec![MaskPolygon {
                        outline,
                        holes: rings.collect(),
                    }],
                },
                courses: courses.clone(),
            }
        })
        .collect()
}

/// The notes about masks: every `[[masks]]` entry that no assignment names and no white-out id matches, then a
/// [`MaskNote::WhiteOutByNumber`] for each course whose assignment names a white-out, and for each course on which
/// a `[[masks]]` entry stands in for one, in course order. A printed variation counts as its variation course
/// (rows are looked up by [`LoadedCourses::row_key`]), and a variation course is named once, however many
/// of its variations print. A course that prints in parts is named once per white-out.
fn mask_notes(
    project: &Project,
    event: &FittedEvent,
    white_outs: &[WhiteOut],
    variations: &[CourseVariations],
) -> Vec<MaskNote> {
    let mut notes: Vec<MaskNote> = project
        .masks
        .iter()
        .filter(|m| {
            let assigned = project
                .assignments
                .iter()
                .any(|a| a.mask.as_deref() == Some(m.id.as_str()));
            !assigned && !white_outs.iter().any(|w| w.mask.id == m.id)
        })
        .map(|m| MaskNote::MaskUnused { id: m.id.clone() })
        .collect();
    let white_out = |id: &str| white_outs.iter().find(|w| w.mask.id == id);
    let mut bases_named = HashSet::new();
    let mut parts_named = HashSet::new();
    for course in &event.courses {
        let key = row_key_in(variations, course);
        if key.course != course.name && !bases_named.insert(key) {
            continue;
        }
        let name = course.filter_name();
        let named: Vec<(&WhiteOut, bool)> = match project.mask_id(key) {
            Some(id) => white_out(id).map(|w| (w, false)).into_iter().collect(),
            None => white_outs
                .iter()
                .filter(|w| applies(&w.courses, &name))
                .filter(|w| project.masks.iter().any(|m| m.id == w.mask.id))
                .map(|w| (w, true))
                .collect(),
        };
        for (w, stand_in) in named {
            // The parts of a course name it, so they would repeat one note.
            if key.part.is_some() && !parts_named.insert((key.course, &w.mask.id, stand_in)) {
                continue;
            }
            notes.push(MaskNote::WhiteOutByNumber {
                course: key.course.to_string(),
                id: w.mask.id.clone(),
                centre: box_centre(&w.mask),
                stand_in,
            });
        }
    }
    notes
}

/// The middle of the box around the outlines of `mask` (map mm, y up, as written).
fn box_centre(mask: &Mask) -> [f64; 2] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for [x, y] in mask.polygons.iter().flat_map(|p| &p.outline) {
        b = [b[0].min(*x), b[1].min(*y), b[2].max(*x), b[3].max(*y)];
    }
    if b[0] > b[2] {
        return [0.0, 0.0];
    }
    [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The variation fixture with a bend on the leg 31 to 32, which `Kurz` and the A path of `Gabel` run.
    fn with_a_bend() -> (RawEvent, Variations) {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/courses/luebeck-variations.ppen"
        );
        let text = std::fs::read_to_string(path).unwrap().replace(
            "</course-scribe-event>",
            "  <leg id=\"1\" start-control=\"2\" end-control=\"3\">\n    <bends>\n      \
             <location x=\"50\" y=\"-60\" />\n    </bends>\n  </leg>\n</course-scribe-event>",
        );
        read_ppen_with_variations(text.as_bytes()).unwrap()
    }

    #[test]
    fn an_expansion_past_the_point_budget_is_a_limit() {
        let (raw, read) = with_a_bend();
        assert_eq!(raw.points(), 1);
        let choice = vec![vec!["A".to_string()], Vec::new()];
        // Room for the point of the file and the one of `Gabel A`: it expands.
        let mut ok = raw.clone();
        let printed = expand_chosen(
            &mut ok,
            &read,
            choice.clone(),
            &mut Vec::new(),
            &mut FileDescriptions::default(),
            2,
        )
        .unwrap();
        assert_eq!(printed[0].chosen, ["A"]);
        assert_eq!(ok.points(), 2);
        // Room for the file only.
        let mut full = raw.clone();
        let err = expand_chosen(
            &mut full,
            &read,
            choice,
            &mut Vec::new(),
            &mut FileDescriptions::default(),
            1,
        )
        .unwrap_err();
        assert!(err.contains("more than 1 points"), "{err}");
    }

    #[test]
    fn variation_names_in_special_objects_are_paid_from_the_text_budget() {
        let (mut raw, read) = with_a_bend();
        let variations = expand_chosen(
            &mut raw,
            &read,
            vec![vec!["A".to_string(), "B".to_string()], Vec::new()],
            &mut Vec::new(),
            &mut FileDescriptions::default(),
            usize::MAX,
        )
        .unwrap();
        let only = |names: &[&str]| {
            CourseFilter::Only(names.iter().map(|n| n.to_string()).collect::<Vec<_>>())
        };
        let water = |courses| Special::Water {
            pt: MapCoord::new(0, 0),
            courses,
            id: None,
        };
        // The second object names two courses called `Gabel`; the last two get no name.
        let specials = [
            water(only(&["Gabel"])),
            water(only(&["Kurz", "Gabel", "Gabel"])),
            water(only(&["Kurz"])),
            water(CourseFilter::All),
        ];
        let names = 4 * ("Gabel A".len() + size_of::<String>());
        let mut shared = specials.clone();
        share_with_variations(&mut shared, &variations, names).unwrap();
        let lists: Vec<_> = shared.iter().map(|s| s.courses().clone()).collect();
        assert_eq!(
            lists,
            [
                only(&["Gabel", "Gabel A", "Gabel B"]),
                only(&["Kurz", "Gabel", "Gabel", "Gabel A", "Gabel B"]),
                only(&["Kurz"]),
                CourseFilter::All,
            ]
        );
        let err = share_with_variations(&mut specials.clone(), &variations, names - 1).unwrap_err();
        assert_eq!(
            err,
            "more than 16 MiB of variation names in the special objects"
        );
    }

    #[test]
    fn control_not_visited_comes_once_per_course_and_control() {
        // The project loader refuses two corrections of one control and course; the notes do not rely on it.
        let (mut raw, read) = with_a_bend();
        let choice = vec![vec!["A".to_string(), "B".to_string()], Vec::new()];
        let variations = expand_chosen(
            &mut raw,
            &read,
            choice,
            &mut Vec::new(),
            &mut FileDescriptions::default(),
            usize::MAX,
        )
        .unwrap();
        let map = crate::omap::read::read_map_file(std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/maps/luebeck.omap"
        )))
        .unwrap();
        let options = FitOptions {
            y_axis: None,
            check_georef: true,
        };
        let event = fit(raw, &map, &options).unwrap().event;
        let mut project = crate::project::starter(
            "T",
            "m.omap".into(),
            crate::scale::MapKind::Sprint,
            4000,
            crate::project::SheetLang::En,
        );
        for direction in [90.0, 180.0] {
            project.numbers.push(NumberCorrection {
                control: "32".into(),
                layout: None,
                course: Some("Gabel".into()),
                part: None,
                direction,
                gap_mm: None,
                base_seen: None,
            });
        }
        assert_eq!(
            not_visited(&project, &event, &variations),
            [VariationNote::ControlNotVisited {
                course: "Gabel B".into(),
                control: "32".into(),
            }]
        );
    }

    #[test]
    fn two_variation_courses_of_one_name_print_the_first() {
        // A second course `Gabel` on the same course-controls.
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/courses/luebeck-variations.ppen"
        );
        let text = std::fs::read_to_string(path).unwrap().replace(
            "  <course-control id=\"1\" control=\"1\">",
            "  <course id=\"4\" kind=\"normal\" order=\"4\">\n    <name>Gabel</name>\n    \
             <first course-control=\"11\" />\n  </course>\n  <course-control id=\"1\" control=\"1\">",
        );
        let (mut raw, read) = read_ppen_with_variations(text.as_bytes()).unwrap();
        let names: Vec<&str> = read.courses.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Gabel", "Schleife", "Gabel"]);
        let a = || vec!["A".to_string()];
        let mut notes = Vec::new();
        let printed = expand_chosen(
            &mut raw,
            &read,
            vec![a(), Vec::new(), a()],
            &mut notes,
            &mut FileDescriptions::default(),
            usize::MAX,
        )
        .unwrap();
        assert_eq!(printed[0].chosen, ["A"]);
        assert!(printed[2].chosen.is_empty());
        assert_eq!(
            notes,
            [VariationNote::NameTaken {
                course: "Gabel".into(),
                name: "Gabel A".into(),
            }]
        );
        assert_eq!(
            raw.courses.iter().filter(|c| c.name == "Gabel A").count(),
            1
        );
    }
}
