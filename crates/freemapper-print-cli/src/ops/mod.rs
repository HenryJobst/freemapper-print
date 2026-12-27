// SPDX-License-Identifier: AGPL-3.0-or-later

//! The work of the commands without terminal output. Each op takes a plain argument struct (no clap types) and
//! returns a result struct that serde serialises; `commands` words the results for the terminal, the MCP server
//! returns them as JSON. No program text is made here: notes are typed values ([`Notice`]) that
//! `Notice::describe` turns into text, and errors are [`OpError`] values that the caller words. Where an op
//! writes text of the user's language into the project file (a comment), the caller passes a function that
//! makes it.

pub mod check;
pub mod descriptions;
pub mod edit;
pub mod error;
pub mod export;
pub mod frames;
pub mod init;
pub mod masks;
pub mod note;
pub mod numbers;
pub mod project;
pub mod sheet_key;

use std::path::{Path, PathBuf};

use freemapper_print::course::variation_name;
use freemapper_print::courses::{LoadedCourses, fit_course_file, load_courses, read_course_file};
use freemapper_print::omap::MapDocument;
use freemapper_print::omap::read::read_map_file;
use freemapper_print::parts::{Named, SplitCourse};
use freemapper_print::print::{Orientation, Paper, PrintReport};
use freemapper_print::project::{LayoutSpec, LoadedProject, RowKey};
use freemapper_print::scale::MapKind;
use freemapper_print::sheet::SheetReport;
use freemapper_print::variations::{CourseVariations, Selection, resolve_selection};
use serde::Serialize;

pub use error::OpError;
pub use note::{NoteValue, Notice};
pub use sheet_key::{CourseRef, SheetKey};

/// Unicode format characters (category Cf): bidi controls, zero-width characters, joiners, tags.
///
/// A hand-written table of Unicode 16.0's category Cf, kept on purpose: `std` has no lookup of
/// general categories ([`char::is_control`] covers Cc only), and a dependency for this one table
/// is not worth it (ADR 0006). Re-check it when a Unicode version adds format characters.
pub fn is_format(c: char) -> bool {
    matches!(c as u32,
        0x00AD | 0x0600..=0x0605 | 0x061C | 0x06DD | 0x070F | 0x0890..=0x0891 | 0x08E2 | 0x180E
        | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF
        | 0xFFF9..=0xFFFB | 0x110BD | 0x110CD | 0x13430..=0x1343F | 0x1BCA0..=0x1BCA3
        | 0x1D173..=0x1D17A | 0xE0001 | 0xE0020..=0xE007F)
}

/// The project file named by `arg`: the file itself, or `freemapper-print.toml` in a folder.
pub fn project_file(arg: &Path) -> PathBuf {
    if arg.is_dir() {
        arg.join(freemapper_print::project::FILE_NAME)
    } else {
        arg.to_path_buf()
    }
}

/// The project file named by `arg` (a file or its folder), read and checked.
pub fn load_project(arg: &Path) -> Result<LoadedProject, OpError> {
    let path = project_file(arg);
    freemapper_print::project::load(&path).map_err(|err| match err {
        freemapper_print::project::ProjectError::BasePartHidden { file, field } => {
            OpError::BasePartHidden { path, file, field }
        }
        freemapper_print::project::ProjectError::PartRow {
            file,
            field,
            problem,
        } => OpError::PartRow {
            path,
            file,
            field,
            problem: Box::new(problem),
        },
        other => OpError::LoadProject {
            path,
            source: anyhow::Error::new(other),
        },
    })
}

/// The map file at `path`.
pub fn read_map(path: &Path) -> Result<MapDocument, OpError> {
    read_map_file(path).map_err(|err| OpError::ReadMap {
        path: path.to_path_buf(),
        source: anyhow::Error::new(err),
    })
}

/// The course file of the project, read and fitted to `map`; `None` when the project names none.
pub fn read_courses(
    loaded: &LoadedProject,
    map: &MapDocument,
) -> Result<Option<LoadedCourses>, OpError> {
    load_courses(loaded, map).map_err(|err| OpError::Courses(anyhow::Error::new(err)))
}

/// The course file of the project, read and fitted to `map` with what a run asks of the variations, and the
/// selection for [`freemapper_print::export::select_for_run`]; `None` when the project names no course file.
/// `courses` and `variants` are what the run asks for ([`resolve_selection`]): `variants` replace the project's
/// choice for the one course of `courses`, and `<course> <code>` in `courses` adds that variation.
pub fn read_courses_with(
    loaded: &LoadedProject,
    map: &MapDocument,
    courses: &[String],
    variants: &[String],
) -> Result<Option<(LoadedCourses, Selection)>, OpError> {
    let courses_error = |err| OpError::Courses(anyhow::Error::new(err));
    let Some(file) = read_course_file(loaded).map_err(courses_error)? else {
        return Ok(None);
    };
    let selection =
        resolve_selection(&file, courses, variants).map_err(|e| OpError::Selection(Box::new(e)))?;
    let fitted = fit_course_file(loaded, map, file, &selection.request).map_err(courses_error)?;
    Ok(Some((fitted, selection)))
}

/// The course file of the project, read and fitted to `map` so that the course `name` gets a sheet: a variation
/// `<course> <code>` that the project file does not choose is chosen for this run, as `export --course` does.
/// `None` when the project names no course file. A code the course lacks is [`OpError::Selection`].
pub fn read_courses_for(
    loaded: &LoadedProject,
    map: &MapDocument,
    name: &str,
) -> Result<Option<LoadedCourses>, OpError> {
    Ok(read_courses_with(loaded, map, &[name.to_string()], &[])?.map(|(courses, _)| courses))
}

/// The event course `name` for a command that draws its sheet ([`LoadedCourses::named`]). The name of a course with
/// forks or loops is [`OpError::NeedsVariation`], which names its first codes, that of a course in parts
/// [`OpError::NeedsPart`]; any other name is a usage error that lists the sheets, printed
/// variations and parts included.
pub fn sheet_course<'a>(
    courses: &'a LoadedCourses,
    name: &str,
) -> Result<&'a freemapper_print::course::Course<freemapper_print::omap::MapCoord>, OpError> {
    match courses.named(name) {
        Some(Named::Whole(course) | Named::Part(course)) => Ok(course),
        Some(Named::Variations(v)) => Err(needs_variation(courses, v)),
        Some(Named::Split(split)) => Err(needs_part(courses, split)),
        None => {
            let sheets = courses.event.courses.iter();
            Err(OpError::UnknownCourse {
                name: name.to_string(),
                known: sheets.map(|c| c.name.clone()).collect(),
            })
        }
    }
}

/// The request for one variation of `forked`.
fn needs_variation(courses: &LoadedCourses, forked: &CourseVariations) -> OpError {
    let is_other = |name: &String| match courses.named(name) {
        Some(Named::Whole(c) | Named::Part(c)) => courses.row_key(c).course != forked.course,
        Some(Named::Split(split)) => split.settings != forked.course,
        Some(Named::Variations(_)) => true,
        // Not chosen, so it does not print yet.
        None => false,
    };
    let codes = forked.first_codes.iter();
    let names = codes.map(|code| variation_name(&forked.course, code));
    OpError::NeedsVariation {
        course: forked.course.clone(),
        first_codes: forked.first_codes.clone(),
        taken: names.filter(is_other).collect(),
    }
}

/// The request for one part of `split`.
fn needs_part(courses: &LoadedCourses, split: &SplitCourse) -> OpError {
    let is_part = |name: &str| matches!(courses.named(name), Some(Named::Part(_)));
    let taken = split.parts.iter().filter(|name| !is_part(name));
    OpError::NeedsPart {
        course: split.course.clone(),
        parts: split.parts.clone(),
        taken: taken.cloned().collect(),
    }
}

/// A [`RowKey`] with a name of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedRowKey {
    /// The name in the course file; for a printed variation its course with forks or loops.
    pub course: String,
    /// The part, from 1; `None` for a whole course.
    pub part: Option<u32>,
}

impl OwnedRowKey {
    pub fn key(&self) -> RowKey<'_> {
        RowKey {
            course: &self.course,
            part: self.part,
        }
    }
}

impl From<RowKey<'_>> for OwnedRowKey {
    fn from(key: RowKey<'_>) -> Self {
        OwnedRowKey {
            course: key.course.to_string(),
            part: key.part,
        }
    }
}

/// The error for a name that a command which also takes courses of several sheets does not find.
pub(crate) fn unknown_course(courses: &LoadedCourses, name: &str) -> OpError {
    OpError::UnknownCourse {
        name: name.to_string(),
        known: courses.known_names(),
    }
}

/// The project rows a command given `name` writes ([`LoadedCourses::named`]): for a printed variation those of its
/// course with forks or loops, for a part its own, else those of the course itself. Any other name is a usage error
/// that lists the courses. Load `courses` with [`read_courses_for`], so that a variation the project does not choose
/// counts too.
pub fn settings_course(courses: &LoadedCourses, name: &str) -> Result<OwnedRowKey, OpError> {
    match courses.named(name) {
        Some(Named::Whole(c) | Named::Part(c)) => Ok(courses.row_key(c).into()),
        Some(Named::Split(split)) => Ok(RowKey::whole(&split.settings).into()),
        Some(Named::Variations(v)) => Ok(RowKey::whole(&v.course).into()),
        None => Err(unknown_course(courses, name)),
    }
}

/// The `base_course` and `part` of a result about the sheet with the rows `key`: both only for a part.
pub(crate) fn part_fields(key: RowKey<'_>) -> (Option<String>, Option<u32>) {
    (key.part.map(|_| key.course.to_string()), key.part)
}

/// The page size, scales and factors of a printed page: what the first line about a sheet names.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PrintFacts {
    /// Width and height of the page (mm), in the orientation printed.
    pub page_mm: (f64, f64),
    pub print_scale: u32,
    pub geometry_factor: f64,
    pub symbol_factor: f64,
}

impl From<&PrintReport> for PrintFacts {
    fn from(report: &PrintReport) -> Self {
        PrintFacts {
            page_mm: report.page_mm,
            print_scale: report.print_scale,
            geometry_factor: report.geometry_factor,
            symbol_factor: report.symbol_factor,
        }
    }
}

/// One drawn sheet: a layout, with or without a course, and its notes in the order the CLI prints them (the
/// print report's, then the sheet's).
#[derive(Debug, Serialize)]
pub struct Sheet {
    /// The course on the sheet; `None` for a layout sheet without a course.
    pub course: Option<String>,
    /// The course a part was cut from, as the project file names it (`Gabel` for part 2 of `Gabel A`); `None` for a
    /// whole course.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_course: Option<String>,
    /// The number of the part, from 1; `None` for a whole course.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<u32>,
    /// The id of the layout.
    pub layout: String,
    /// The paper of the layout; `None` for a layout with its own `page_mm`, whose nominal paper would name the
    /// wrong size (`print.page_mm` has the real one).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paper: Option<Paper>,
    pub print: PrintFacts,
    /// The scale of the map file.
    pub map_scale: u32,
    pub notes: Vec<Notice>,
    /// Where the description box of a course sheet with a `[[description_placements]]` row went.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<descriptions::DescriptionPlaced>,
    /// A note asks the user to look (`check` fails on it): any print note, or a sheet note that does more than
    /// inform.
    pub needs_attention: bool,
}

impl Sheet {
    /// The sheet of `layout` that `report` describes, with the name and the rows of its course, if any. `kind` is
    /// the project's map kind, `map_scale` the scale of the map file.
    pub fn new(
        course: Option<(&str, RowKey<'_>)>,
        layout: &LayoutSpec,
        report: SheetReport,
        kind: MapKind,
        map_scale: u32,
    ) -> Self {
        let (base_course, part) = course.map(|(_, key)| part_fields(key)).unwrap_or_default();
        let course = course.map(|(name, _)| name);
        let needs_attention = report.needs_attention();
        let description = report
            .description
            .as_ref()
            .map(descriptions::DescriptionPlaced::from);
        let explicit_orientation = layout.orientation != Orientation::Auto;
        let mut notes: Vec<Notice> = note::print_notes(
            &report.print,
            layout.paper,
            explicit_orientation,
            kind,
            true,
        )
        .into_iter()
        .map(|n| Notice::print(course, n))
        .collect();
        notes.extend(report.notes.into_iter().map(|n| Notice::sheet(course, n)));
        Sheet {
            course: course.map(str::to_string),
            base_course,
            part,
            layout: layout.id.clone(),
            paper: layout.page_mm.is_none().then_some(layout.paper),
            print: PrintFacts::from(&report.print),
            map_scale,
            notes,
            description,
            needs_attention,
        }
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use std::path::PathBuf;

    /// The number of pages of a PDF, from the `/Count` of its page tree.
    pub fn page_count(pdf: &[u8]) -> usize {
        let text = String::from_utf8_lossy(pdf);
        let i = text.find("/Count ").unwrap() + 7;
        text[i..]
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap()
            .parse()
            .unwrap()
    }

    /// The folder of the Viktoriapark example project (a course file with one course, one layout).
    pub fn viktoriapark() -> PathBuf {
        PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/examples/berlin-viktoriapark-training"
        ))
    }

    /// A project over the contract fixture `paper-frames` (an A4 portrait and an A5 landscape frame) in `dir`: the
    /// project file and its folder, and the map.
    pub fn paper_frames_project(dir: &std::path::Path) -> (PathBuf, PathBuf) {
        use crate::ops::init::{FileComments, InitArgs, init};
        use freemapper_print::project::SheetLang;

        let fixture = freemapper_contract::fixture("paper-frames").unwrap();
        std::fs::create_dir_all(dir.join("map")).unwrap();
        let map = fixture.write_into(&dir.join("map")).unwrap();
        let folder = dir.join("project");
        init(
            &InitArgs {
                folder: folder.clone(),
                map: map.clone(),
                title: None,
                kind: None,
                courses: None,
                sheet_lang: SheetLang::En,
            },
            &|_, _, _| FileComments {
                contour: String::new(),
                footer: String::new(),
            },
            &mut |_| {},
        )
        .unwrap();
        (folder, map)
    }

    /// A project over the OCAD fixture `name` (`sprint`, `school` or `shapes`) in `dir`: the project folder. The
    /// map is copied to `dir`, the project is made at `dir/event`.
    pub fn ocd_project(
        dir: &std::path::Path,
        name: &str,
        kind: freemapper_print::scale::MapKind,
    ) -> PathBuf {
        use crate::ops::init::{FileComments, InitArgs, init};
        let map = dir.join(format!("{name}.ocd"));
        std::fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/fixtures/ocd")
                .join(format!("{name}.ocd")),
            &map,
        )
        .unwrap();
        let folder = dir.join("event");
        init(
            &InitArgs {
                folder: folder.clone(),
                map,
                title: None,
                kind: Some(kind),
                courses: None,
                sheet_lang: freemapper_print::project::SheetLang::En,
            },
            &|_, _, _| FileComments {
                contour: String::new(),
                footer: String::new(),
            },
            &mut |_| {},
        )
        .unwrap();
        folder
    }

    /// Takes the `[[layouts]]` table with this id out of the project file's text.
    pub fn remove_layout(file: &std::path::Path, id: &str) {
        let text = std::fs::read_to_string(file).unwrap();
        let cut = text.find(&format!("[[layouts]]\nid = \"{id}\"")).unwrap();
        let end = text[cut + 1..]
            .find("[[")
            .map_or(text.len(), |i| cut + 1 + i);
        std::fs::write(file, format!("{}{}", &text[..cut], &text[end..])).unwrap();
    }

    /// The folder of the Lübeck layouts example (no course file).
    pub fn luebeck() -> PathBuf {
        PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/examples/luebeck-competition-layouts"
        ))
    }

    /// A copy of the Lübeck layouts example in a temporary folder: the project file, the map, its
    /// `freemapper.toml` and the logos.
    pub fn luebeck_copy() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for name in ["freemapper-print.toml", "luebeck.omap", "freemapper.toml"] {
            std::fs::copy(luebeck().join(name), dir.path().join(name)).unwrap();
        }
        std::fs::create_dir(dir.path().join("logos")).unwrap();
        for entry in std::fs::read_dir(luebeck().join("logos")).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_file() {
                std::fs::copy(
                    entry.path(),
                    dir.path().join("logos").join(entry.file_name()),
                )
                .unwrap();
            }
        }
        dir
    }

    /// A copy of the Viktoriapark example in a temporary folder, for ops that write: the project file, the map,
    /// its `freemapper.toml` and the course file.
    pub fn viktoriapark_copy() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "freemapper-print.toml",
            "berlin-viktoriapark.omap",
            "freemapper.toml",
            "training.ppen",
        ] {
            std::fs::copy(viktoriapark().join(name), dir.path().join(name)).unwrap();
        }
        dir
    }

    /// A project in a temporary folder on the Lübeck map with the course file `ppen` of the library's fixtures
    /// (`luebeck-variations.ppen`: `Kurz`, `Gabel` with codes A and B, `Schleife` with six), the team table
    /// `luebeck-teams.xml` when `teams`, one layout `a4` and `rows` after it.
    pub fn variations_copy(ppen: &str, teams: bool, rows: &str) -> tempfile::TempDir {
        let fixtures = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../freemapper-print/tests/fixtures/courses"
        ));
        let dir = tempfile::tempdir().unwrap();
        std::fs::copy(
            luebeck().join("luebeck.omap"),
            dir.path().join("luebeck.omap"),
        )
        .unwrap();
        std::fs::copy(fixtures.join(ppen), dir.path().join("courses.ppen")).unwrap();
        let mut sources = "map = \"luebeck.omap\"\ncourses = \"courses.ppen\"\n".to_string();
        if teams {
            std::fs::copy(
                fixtures.join("luebeck-teams.xml"),
                dir.path().join("teams.xml"),
            )
            .unwrap();
            sources.push_str("assignments = \"teams.xml\"\n");
        }
        std::fs::write(
            dir.path().join(freemapper_print::project::FILE_NAME),
            format!(
                "format = 1\n[event]\ntitle = \"Staffel\"\n[sources]\n{sources}[map]\nkind = \"sprint\"\n\
                 [[layouts]]\nid = \"a4\"\n{rows}"
            ),
        )
        .unwrap();
        dir
    }

    /// [`variations_copy`] of `luebeck-parts.ppen` with its course `from` renamed to `to`.
    pub fn parts_copy(from: &str, to: &str) -> tempfile::TempDir {
        let dir = variations_copy("luebeck-parts.ppen", false, "");
        let file = dir.path().join("courses.ppen");
        let body = std::fs::read_to_string(&file).unwrap();
        let name = |n: &str| format!("<name>{n}</name>");
        assert_eq!(body.matches(&name(from)).count(), 1);
        std::fs::write(&file, body.replace(&name(from), &name(to))).unwrap();
        dir
    }

    /// The `[[assignments]]` row of `course` on layout `a4` with the variation codes `codes`.
    pub fn variations_row(course: &str, codes: &[&str]) -> String {
        let list: Vec<String> = codes.iter().map(|c| format!("\"{c}\"")).collect();
        format!(
            "[[assignments]]\ncourse = \"{course}\"\nlayout = \"a4\"\nvariations = [{}]\n",
            list.join(", ")
        )
    }

    /// A copy of the Lübeck courses example (courses A and B on `a4-4000`, C on `a3-3000`) in a temporary folder.
    pub fn luebeck_courses_copy() -> tempfile::TempDir {
        let source = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/examples/luebeck-competition-courses"
        ));
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "freemapper-print.toml",
            "luebeck.omap",
            "freemapper.toml",
            "courses.ppen",
        ] {
            std::fs::copy(source.join(name), dir.path().join(name)).unwrap();
        }
        dir
    }
}

#[cfg(test)]
mod name_tests {
    use super::*;

    /// The courses of the project in `dir`, read for a command given `name`.
    fn read(dir: &tempfile::TempDir, name: &str) -> LoadedCourses {
        let loaded = load_project(dir.path()).unwrap();
        let map = read_map(&loaded.map_path()).unwrap();
        read_courses_for(&loaded, &map, name).unwrap().unwrap()
    }

    /// The rows that a command given `name` writes.
    fn rows(courses: &LoadedCourses, name: &str) -> (String, Option<u32>) {
        let key = settings_course(courses, name).unwrap();
        (key.course, key.part)
    }

    #[test]
    fn commands_take_a_real_course_before_a_part_of_its_name() {
        // With forks, beside part 1 of Wechsel.
        let courses = read(&testing::parts_copy("Gabel", "Wechsel-1"), "Wechsel-1");
        let err = sheet_course(&courses, "Wechsel-1").unwrap_err();
        assert!(
            matches!(&err, OpError::NeedsVariation { course, .. } if course == "Wechsel-1"),
            "{err:?}"
        );
        assert_eq!(rows(&courses, "Wechsel-1"), ("Wechsel-1".into(), None));
        assert_eq!(rows(&courses, "Wechsel-2"), ("Wechsel-2".into(), None));
        // Cut itself, beside part 2 of Wende; the message names its parts.
        let courses = read(&testing::parts_copy("Dreifach", "Wende-2"), "Wende-2");
        let err = sheet_course(&courses, "Wende-2").unwrap_err();
        let OpError::NeedsPart {
            course,
            parts,
            taken,
        } = err
        else {
            panic!("{err:?}");
        };
        assert_eq!(course, "Wende-2");
        assert_eq!(parts, ["Wende-2-1", "Wende-2-2", "Wende-2-3"]);
        assert!(taken.is_empty());
        // The name of part 2 of Wende means that course.
        let err = sheet_course(&courses, "Wende").unwrap_err();
        assert!(
            matches!(&err, OpError::NeedsPart { taken, .. } if taken == &["Wende-2"]),
            "{err:?}"
        );
        assert_eq!(rows(&courses, "Wende-2"), ("Wende-2".into(), None));
        assert_eq!(rows(&courses, "Wende-1"), ("Wende".into(), Some(1)));
        assert_eq!(sheet_course(&courses, "Wende-1").unwrap().stops.len(), 3);
    }

    #[test]
    fn the_request_for_a_variation_names_the_codes_whose_name_is_taken() {
        let taken = |dir: tempfile::TempDir| {
            let err = sheet_course(&read(&dir, "Gabel"), "Gabel").unwrap_err();
            let OpError::NeedsVariation { taken, .. } = err else {
                panic!("{err:?}");
            };
            taken
        };
        // Variation A prints in its own two parts, so its name is free for it.
        let row = testing::variations_row("Gabel", &["A"]);
        let own = testing::variations_copy("luebeck-parts.ppen", false, &row);
        assert!(taken(own).is_empty());
        // Another course has the name and prints in parts as well.
        assert_eq!(taken(testing::parts_copy("Wende", "Gabel A")), ["Gabel A"]);
    }

    #[test]
    fn commands_find_the_part_of_a_course_named_like_one_with_forks() {
        let dir = testing::parts_copy("Wechsel", "Gabel lang");
        for (name, part) in [("Gabel lang-1", 1), ("Gabel lang-2", 2)] {
            let courses = read(&dir, name);
            assert_eq!(sheet_course(&courses, name).unwrap().name, name);
            assert_eq!(rows(&courses, name), ("Gabel lang".into(), Some(part)));
        }
        let err = sheet_course(&read(&dir, "Gabel lang-9"), "Gabel lang-9").unwrap_err();
        let OpError::UnknownCourse { name, known } = err else {
            panic!("{err:?}");
        };
        // The message lists the sheets, so the parts and not their course.
        assert_eq!(name, "Gabel lang-9");
        assert_eq!(known[..3], ["Gabel lang-1", "Gabel lang-2", "Wende-1"]);
        assert_eq!(known.last().unwrap(), "Wechsel-2");
        let courses = read(&dir, "Gabel A-2");
        assert_eq!(rows(&courses, "Gabel A-2"), ("Gabel".into(), Some(2)));
    }
}
