// SPDX-License-Identifier: AGPL-3.0-or-later

//! `export`: writes the PDFs of a project, per layout or per course (ADR 0041 for where they may go).

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use freemapper_print::course::Course;
use freemapper_print::courses::LoadedCourses;
use freemapper_print::export::{
    ExportedCourse, SelectError, export_courses, export_courses_single_file, export_layouts,
    name_written_files, select_for_run, select_layouts, single_file_path,
};
use freemapper_print::omap::MapCoord;
use freemapper_print::output;
use freemapper_print::project::LoadedProject;
use freemapper_print::sheet::course_event_notes;
use serde::Serialize;

use super::check::file_notices;
use super::{Notice, OpError, Sheet, SheetKey, load_project, read_courses_with, read_map};

/// What to export.
#[derive(Debug, Clone, Default)]
pub struct ExportArgs {
    /// The project file or its folder.
    pub project: PathBuf,
    /// Layout ids: these layouts as such, without courses. Empty: courses if the project has a course file,
    /// else every layout.
    pub layouts: Vec<String>,
    /// Course names; empty for every course. Needs a course file. A course with forks or loops selects its chosen
    /// variations, `<course> <code>` one variation.
    pub courses: Vec<String>,
    /// Exactly these sheets, by their keys, in the order of the event; not together with `layouts` or `courses`.
    pub sheets: Vec<SheetKey>,
    /// Variation codes of the one course in `courses`; they replace the project's choice for this export.
    pub variants: Vec<String>,
    /// All courses as the pages of one PDF. Needs a course file.
    pub single_file: bool,
    /// The output folder, which must exist; `None` for `out` next to the project file, created if missing.
    pub out_dir: Option<PathBuf>,
    /// Training views (ADR 0071) added to every layout, as `--view` takes them. Without `out_dir` the PDFs go to
    /// `out/<view>`, so that a view never overwrites the full sheets.
    pub views: Vec<String>,
}

/// What an export writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportMode {
    /// One PDF per layout, without courses.
    Layouts,
    /// One PDF per course; two parts of a course that a map flip joins share one.
    Courses,
    /// The courses as the pages of one PDF.
    SingleFile,
}

/// One page drawn by `export`.
#[derive(Debug, Serialize)]
pub struct ExportedPage {
    /// The PDF file the page is in.
    pub path: PathBuf,
    /// The page number in that file, from 1.
    pub page: usize,
    /// The parts on the front and the back of the file when a map flip joins them; `None` for any other file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sides: Option<[String; 2]>,
    pub sheet: Sheet,
}

/// A PDF file written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WrittenFile {
    pub path: PathBuf,
    /// The size of the file; `None` when it could not be read back.
    pub bytes: Option<u64>,
}

/// What `export` reports while it works, so that a caller can show each page before the next is drawn. A
/// course or layout that fails stops the export; the files before it stay written. The caller answers each report:
/// `ControlFlow::Break(())` stops the export before the next sheet is drawn ([`OpError::ExportStopped`]).
#[derive(Debug)]
pub enum ExportProgress<'a> {
    /// What the import of the map file left out, before anything is drawn; not sent for an `.omap`.
    MapFileNotes(&'a [Notice]),
    /// The notes of the course file as a whole, before the first course is drawn.
    CourseFileNotes(&'a [Notice]),
    /// A page is drawn and, except for the single file, written.
    Page {
        mode: ExportMode,
        page: &'a ExportedPage,
    },
}

/// What `export` wrote.
#[derive(Debug, Serialize)]
pub struct ExportResult {
    pub mode: ExportMode,
    /// The output folder.
    pub out_dir: PathBuf,
    /// What the import of the map file left out (an OCAD file); empty for an `.omap`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub map_file: Vec<Notice>,
    /// The notes of the course file as a whole; `None` when the export is not per course.
    pub course_file: Option<Vec<Notice>>,
    /// The pages, in the order they were drawn. Empty when the reader left out every course: then nothing is
    /// written, not even an empty PDF.
    pub pages: Vec<ExportedPage>,
    /// The files written, each once, in the order they were written.
    pub files: Vec<WrittenFile>,
}

/// Exports the project as `args` says and hands each page to `progress` once it is drawn. When `progress`
/// answers stop, the export ends with [`OpError::ExportStopped`]: the PDFs per course or layout written so far stay
/// written, the single file is not written, and no partial file is left.
pub fn export(
    args: &ExportArgs,
    progress: &mut dyn FnMut(ExportProgress<'_>) -> ControlFlow<()>,
) -> Result<ExportResult, OpError> {
    // Variants belong to the one course they choose for; without it they would go unused.
    if !args.variants.is_empty() && args.courses.is_empty() {
        return Err(OpError::Selection(Box::new(
            freemapper_print::variations::SelectionError::VariantNeedsOneCourse,
        )));
    }
    let mut loaded = load_project(&args.project)?;
    let view_dir = apply_views(&mut loaded, &args.views)?;
    let layouts =
        select_layouts(&loaded, &args.layouts).map_err(|unknown| OpError::UnknownLayout {
            id: unknown.id,
            known: unknown.known,
        })?;
    let map = read_map(&loaded.map_path())?;
    // Layouts asked for by id are exported as such, without courses, also when the project has a course file.
    let read = if args.layouts.is_empty() {
        read_courses_with(&loaded, &map, &args.courses, &args.variants)?
    } else {
        None
    };
    if read.is_none() && (!args.courses.is_empty() || !args.sheets.is_empty() || args.single_file) {
        return Err(OpError::ExportNeedsCourseFile);
    }
    let selected = match &read {
        Some((courses, _)) if !args.sheets.is_empty() => Some(sheets_of(courses, &args.sheets)?),
        Some((courses, selection)) => {
            Some(select_for_run(courses, selection).map_err(|err| match err {
                SelectError::Unknown(unknown) => OpError::UnknownCourse {
                    name: unknown.name,
                    known: unknown.known,
                },
                SelectError::NothingChosen {
                    course,
                    count,
                    first_codes,
                } => OpError::NothingChosen {
                    course,
                    count,
                    first_codes,
                },
            })?)
        }
        None => None,
    };
    let courses = read.as_ref().map(|(courses, _)| courses);
    // A choice of the project file that cannot print as asked stops the export before anything is written.
    if let Some(courses) = courses {
        let errors: Vec<_> = courses
            .variation_notes
            .iter()
            .filter(|n| n.is_error())
            .cloned()
            .collect();
        if !errors.is_empty() {
            return Err(OpError::VariationChoice(errors));
        }
    }
    let out_dir = out_dir(args.out_dir.as_deref(), &loaded, view_dir.as_deref())?;
    let map_scale = map.georef.scale_denominator;
    let kind = loaded.project.map.kind;
    let mode = match (courses, args.single_file) {
        (None, _) => ExportMode::Layouts,
        (Some(_), false) => ExportMode::Courses,
        (Some(_), true) => ExportMode::SingleFile,
    };
    let mut pages: Vec<ExportedPage> = Vec::new();
    let mut course_file = None;
    let map_file = Notice::map_file(&map, &loaded.map_path(), kind);
    let mut stopped =
        !map_file.is_empty() && progress(ExportProgress::MapFileNotes(&map_file)).is_break();
    match (courses, selected) {
        (Some(courses), Some(selected)) => {
            let mut notes = course_event_notes(courses);
            let single_file = args
                .single_file
                .then(|| single_file_path(&loaded, courses, &out_dir));
            name_written_files(&mut notes, courses, &selected, single_file.as_deref());
            let notes = file_notices(notes);
            if !stopped {
                stopped = progress(ExportProgress::CourseFileNotes(&notes)).is_break();
            }
            course_file = Some(notes);
            if !stopped && !selected.is_empty() {
                let mut on_course = |done: ExportedCourse<'_>| {
                    let page = ExportedPage {
                        path: done.path,
                        page: done.page,
                        sides: done
                            .sides
                            .map(|(front, back)| [front.name.clone(), back.name.clone()]),
                        sheet: Sheet::new(
                            Some((&done.course.name, courses.row_key(done.course))),
                            done.layout,
                            done.report,
                            kind,
                            map_scale,
                        ),
                    };
                    let flow = progress(ExportProgress::Page { mode, page: &page });
                    stopped = flow.is_break();
                    pages.push(page);
                    flow
                };
                if args.single_file {
                    export_courses_single_file(
                        &loaded,
                        &map,
                        courses,
                        &selected,
                        &out_dir,
                        &mut on_course,
                    )
                    .map_err(OpError::Export)?;
                } else {
                    export_courses(&loaded, &map, courses, &selected, &out_dir, &mut on_course)
                        .map_err(OpError::Export)?;
                }
            }
        }
        _ if stopped => {}
        _ => {
            export_layouts(&loaded, &map, &layouts, &out_dir, |done| {
                let page = ExportedPage {
                    path: done.path,
                    page: 1,
                    sides: None,
                    sheet: Sheet::new(None, done.layout, done.report, kind, map_scale),
                };
                let flow = progress(ExportProgress::Page { mode, page: &page });
                stopped = flow.is_break();
                pages.push(page);
                flow
            })
            .map_err(OpError::Export)?;
        }
    }
    if stopped {
        // The single file is not written when its export stops; the files per sheet are.
        let written = if mode == ExportMode::SingleFile {
            Vec::new()
        } else {
            // The two sides of a map flip have one file.
            let mut written: Vec<PathBuf> = pages.iter().map(|p| p.path.clone()).collect();
            written.dedup();
            written
        };
        return Err(OpError::ExportStopped { written });
    }
    let mut files: Vec<WrittenFile> = Vec::new();
    for page in &pages {
        if !files.iter().any(|f| f.path == page.path) {
            files.push(WrittenFile {
                path: page.path.clone(),
                bytes: std::fs::metadata(&page.path).ok().map(|m| m.len()),
            });
        }
    }
    Ok(ExportResult {
        mode,
        out_dir,
        map_file,
        course_file,
        pages,
        files,
    })
}

/// The courses of the event with `keys`, each once, in the order of the event.
fn sheets_of<'a>(
    courses: &'a LoadedCourses,
    keys: &[SheetKey],
) -> Result<Vec<&'a Course<MapCoord>>, OpError> {
    let all = SheetKey::all(courses);
    if let Some(gone) = keys.iter().find(|key| !all.contains(key)) {
        return Err(gone.missing());
    }
    let sheets = courses.event.courses.iter().zip(&all);
    Ok(sheets
        .filter(|(_, key)| keys.contains(key))
        .map(|(course, _)| course)
        .collect())
}

/// The output folder: `given`, which must exist, else `out` next to the project file, created if missing. A
/// folder inside the project by name that a link leads out of the project stops the export before anything is
/// written (ADR 0041). Partial files older than an hour that interrupted runs left there are removed.
/// Adds the views of `--view` to every layout of `loaded`. Returns the folder name the canonical view gives under
/// `out`, or `None` without a view.
fn apply_views(loaded: &mut LoadedProject, views: &[String]) -> Result<Option<String>, OpError> {
    if views.is_empty() {
        return Ok(None);
    }
    let text = views.join("+");
    let view = freemapper_print::omap::View::parse(&text).map_err(|error| OpError::BadView {
        text: text.clone(),
        error,
    })?;
    for layout in &mut loaded.project.layouts {
        layout.view.extend(views.iter().cloned());
    }
    Ok(Some(view.file_token()))
}

/// The output folder: the one given, else `out` next to the project file, with `view_dir` below it for a view.
fn out_dir(
    given: Option<&Path>,
    loaded: &LoadedProject,
    view_dir: Option<&str>,
) -> Result<PathBuf, OpError> {
    let dir = match given {
        Some(dir) => {
            if !dir.is_dir() {
                return Err(OpError::OutDirMissing {
                    path: dir.to_path_buf(),
                });
            }
            output::check_out_folder(&loaded.dir, dir).map_err(OpError::Output)?;
            dir.to_path_buf()
        }
        None => {
            let mut dir = loaded.dir.join("out");
            if let Some(name) = view_dir {
                dir.push(name);
            }
            output::check_out_folder(&loaded.dir, &dir).map_err(OpError::Output)?;
            // The library's writes create no folder (ADR 0041), so `out` is created here, once checked.
            std::fs::create_dir_all(&dir).map_err(|err| OpError::CreateFolder {
                path: dir.clone(),
                source: anyhow::Error::new(err),
            })?;
            dir
        }
    };
    output::remove_stale_parts(&loaded.dir, &dir);
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::{variations_copy, variations_row, viktoriapark_copy};
    use freemapper_print::scale::MapKind;
    use freemapper_print::variations::{SelectionError, VariationNote};

    #[test]
    fn the_note_about_parts_names_the_files_written() {
        use crate::ops::NoteValue;
        use freemapper_print::parts::PartNote;
        use freemapper_print::sheet::SheetNote;
        let run = |courses: &[&str], single_file: bool| {
            let dir = variations_copy("luebeck-parts.ppen", false, "");
            let args = ExportArgs {
                project: dir.path().to_path_buf(),
                courses: courses.iter().map(|c| c.to_string()).collect(),
                single_file,
                ..ExportArgs::default()
            };
            let result = export(&args, &mut |_| ControlFlow::Continue(())).unwrap();
            let notes = result.course_file.unwrap();
            let files =
                notes.iter().find_map(|n| match &n.value {
                    NoteValue::Sheet(SheetNote::Part(PartNote::Parts {
                        course, files, ..
                    })) if course == "Wende" => Some(files.clone()),
                    _ => None,
                });
            let written: Vec<_> = result
                .files
                .iter()
                .map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned())
                .collect();
            (files, written)
        };
        for (courses, single_file) in [
            (&["Wende"][..], false),
            (&["Wende-2"], false),
            (&["Wende"], true),
        ] {
            let (named, written) = run(courses, single_file);
            assert_eq!(named, Some(written), "{courses:?}");
        }
        assert_eq!(run(&["Wende"], false).1, ["Wende.pdf"]);
        assert_eq!(run(&["Wende-2"], false).1, ["Wende-2.pdf"]);
        // A course that this run leaves out is not mentioned.
        assert_eq!(run(&["Dreifach"], false).0, None);
    }

    #[test]
    fn viktoriapark_exports_its_course_and_reports_each_page() {
        let dir = viktoriapark_copy();
        let mut seen = Vec::new();
        let result = export(
            &ExportArgs {
                project: dir.path().to_path_buf(),
                ..ExportArgs::default()
            },
            &mut |progress| {
                match progress {
                    ExportProgress::MapFileNotes(_) => seen.push("map notes".to_string()),
                    ExportProgress::CourseFileNotes(notes) => {
                        seen.push(format!("notes {}", notes.len()));
                    }
                    ExportProgress::Page { mode, page } => {
                        seen.push(format!("{mode:?} {}", page.sheet.layout));
                    }
                }
                ControlFlow::Continue(())
            },
        )
        .unwrap();
        assert_eq!(seen, ["notes 1", "Courses a4-4000"]);
        assert_eq!(result.mode, ExportMode::Courses);
        assert_eq!(result.out_dir, dir.path().join("out"));
        let file_notes: Vec<_> = result
            .course_file
            .as_ref()
            .unwrap()
            .iter()
            .map(Notice::kind)
            .collect();
        assert_eq!(file_notes, ["fit_georef_skipped"]);
        assert_eq!(result.pages.len(), 1);
        let sheet = &result.pages[0].sheet;
        assert_eq!(sheet.course.as_deref(), Some("Training"));
        assert_eq!(sheet.layout, "a4-4000");
        assert_eq!(sheet.map_scale, 4000);
        assert_eq!(sheet.print.print_scale, 4000);
        let kinds: Vec<_> = sheet.notes.iter().map(Notice::kind).collect();
        assert_eq!(kinds, ["map_cropped"]);
        assert_eq!(result.files.len(), 1);
        let file = &result.files[0];
        assert_eq!(file.path, result.pages[0].path);
        assert!(file.path.starts_with(dir.path().join("out")));
        assert_eq!(
            file.bytes,
            Some(std::fs::metadata(&file.path).unwrap().len())
        );
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["mode"], "courses");
        assert_eq!(json["pages"][0]["sheet"]["course"], "Training");
    }

    /// The Viktoriapark project on a page too small for the box next to the course, with a row that sends the box to
    /// a back page.
    fn back_page_copy() -> tempfile::TempDir {
        let dir = viktoriapark_copy();
        let file = dir.path().join("freemapper-print.toml");
        let text = std::fs::read_to_string(&file).unwrap();
        let text = text.replace(
            "paper = \"A4\"\norientation = \"landscape\"",
            "page_mm = [60.0, 70.0]\norientation = \"landscape\"",
        );
        assert!(text.contains("page_mm"), "the fixture changed");
        let rows = "\n[[description_placements]]\ncourse = \"Training\"\nat = \"auto\"\nfallback = \"back\"\n";
        std::fs::write(&file, format!("{text}{rows}")).unwrap();
        dir
    }

    #[test]
    fn a_course_with_a_back_page_is_one_file_of_two_pages() {
        for single_file in [false, true] {
            let dir = back_page_copy();
            let result = export(
                &ExportArgs {
                    project: dir.path().to_path_buf(),
                    single_file,
                    ..ExportArgs::default()
                },
                &mut |_| ControlFlow::Continue(()),
            )
            .unwrap();
            // The course is reported once, by its front page; the back page is no entry of its own.
            assert_eq!(result.pages.len(), 1);
            assert_eq!(result.pages[0].page, 1);
            assert!(
                result.pages[0]
                    .sheet
                    .notes
                    .iter()
                    .any(|n| n.kind() == "description_on_back_page")
            );
            assert_eq!(result.files.len(), 1);
            assert_eq!(
                crate::ops::testing::page_count(&std::fs::read(&result.files[0].path).unwrap()),
                2,
                "single_file {single_file}"
            );
        }
    }

    #[test]
    fn the_import_notes_of_an_ocd_come_before_the_first_page() {
        let dir = tempfile::tempdir().unwrap();
        let folder = crate::ops::testing::ocd_project(dir.path(), "sprint", MapKind::Sprint);
        let mut seen = Vec::new();
        let result = export(
            &ExportArgs {
                project: folder,
                ..ExportArgs::default()
            },
            &mut |progress| {
                match progress {
                    ExportProgress::MapFileNotes(notes) => {
                        seen.push(format!("map notes {}", notes.len()));
                    }
                    ExportProgress::CourseFileNotes(_) => seen.push("course notes".into()),
                    ExportProgress::Page { .. } => seen.push("page".into()),
                }
                ControlFlow::Continue(())
            },
        )
        .unwrap();
        assert_eq!(
            seen.first().map(String::as_str),
            Some("map notes 2"),
            "{seen:?}"
        );
        assert_eq!(seen.last().map(String::as_str), Some("page"));
        let mut kinds: Vec<_> = result.map_file.iter().map(Notice::kind).collect();
        kinds.sort_unstable();
        assert_eq!(kinds, ["ocd_sheet_objects_ignored", "ocd_template_ignored"]);
    }

    #[test]
    fn a_progress_that_stops_at_the_map_notes_draws_no_sheet() {
        let dir = tempfile::tempdir().unwrap();
        let folder = crate::ops::testing::ocd_project(dir.path(), "sprint", MapKind::Sprint);
        let err = export(
            &ExportArgs {
                project: folder.clone(),
                ..ExportArgs::default()
            },
            &mut |progress| match progress {
                ExportProgress::MapFileNotes(_) => ControlFlow::Break(()),
                _ => ControlFlow::Continue(()),
            },
        )
        .unwrap_err();
        assert!(matches!(err, OpError::ExportStopped { ref written } if written.is_empty()));
        assert!(
            !folder
                .join("out")
                .read_dir()
                .is_ok_and(|mut d| d.next().is_some())
        );
    }

    #[test]
    fn a_progress_that_stops_ends_the_export_with_what_was_written() {
        let dir = viktoriapark_copy();
        let stopped = |single_file: bool, at_notes: bool| {
            export(
                &ExportArgs {
                    project: dir.path().to_path_buf(),
                    single_file,
                    ..ExportArgs::default()
                },
                &mut |progress| match progress {
                    ExportProgress::MapFileNotes(_) => ControlFlow::Continue(()),
                    ExportProgress::CourseFileNotes(_) if !at_notes => ControlFlow::Continue(()),
                    _ => ControlFlow::Break(()),
                },
            )
            .unwrap_err()
        };
        let out = dir.path().join("out");
        let err = stopped(false, false);
        assert!(
            matches!(&err, OpError::ExportStopped { written } if written == &[out.join("Training.pdf")]),
            "{err:?}"
        );
        std::fs::remove_file(out.join("Training.pdf")).unwrap();
        // The single file is written at the end, so it is not written at all.
        let err = stopped(true, false);
        assert!(
            matches!(&err, OpError::ExportStopped { written } if written.is_empty()),
            "{err:?}"
        );
        // Stopped before the first sheet.
        let err = stopped(false, true);
        assert!(
            matches!(&err, OpError::ExportStopped { written } if written.is_empty()),
            "{err:?}"
        );
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);
    }

    fn export_err(dir: &std::path::Path, courses: &[&str], variants: &[&str]) -> OpError {
        export(
            &ExportArgs {
                project: dir.to_path_buf(),
                courses: courses.iter().map(|c| c.to_string()).collect(),
                variants: variants.iter().map(|c| c.to_string()).collect(),
                ..ExportArgs::default()
            },
            &mut |_| ControlFlow::Continue(()),
        )
        .unwrap_err()
    }

    #[test]
    fn courses_sheets_and_the_single_file_each_need_a_course_file() {
        let dir = variations_copy("luebeck-parts.ppen", false, "");
        let file = dir.path().join(freemapper_print::project::FILE_NAME);
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, text.replace("courses = \"courses.ppen\"\n", "")).unwrap();
        let sheet = SheetKey {
            course: "Wende".into(),
            code: None,
            part: None,
            twin: 0,
        };
        for asked in [
            ExportArgs {
                courses: vec!["Wende".into()],
                ..ExportArgs::default()
            },
            ExportArgs {
                sheets: vec![sheet],
                ..ExportArgs::default()
            },
            ExportArgs {
                single_file: true,
                ..ExportArgs::default()
            },
        ] {
            let args = ExportArgs {
                project: dir.path().to_path_buf(),
                ..asked
            };
            let err = export(&args, &mut |_| ControlFlow::Continue(())).unwrap_err();
            assert!(matches!(err, OpError::ExportNeedsCourseFile), "{err:?}");
            assert!(!dir.path().join("out").exists());
        }
    }

    #[test]
    fn a_course_without_chosen_variations_is_nothing_chosen() {
        let dir = variations_copy("luebeck-variations.ppen", false, "");
        let err = export_err(dir.path(), &["Schleife"], &[]);
        assert!(
            matches!(&err, OpError::NothingChosen { course, count: 6, first_codes }
                if course == "Schleife" && first_codes.len() == 6),
            "{err:?}"
        );
    }

    #[test]
    fn an_unknown_project_code_stops_before_anything_is_written() {
        let dir = variations_copy(
            "luebeck-variations.ppen",
            false,
            &variations_row("Gabel", &["C"]),
        );
        let err = export_err(dir.path(), &[], &[]);
        let OpError::VariationChoice(notes) = &err else {
            panic!("{err:?}");
        };
        assert_eq!(
            notes,
            &[VariationNote::Unknown {
                course: "Gabel".into(),
                code: "C".into(),
                valid: vec!["A".into(), "B".into()],
            }]
        );
        assert!(!dir.path().join("out").exists());
        // `--variant` replaces the project's choice, so the wrong code no longer counts.
        let err = export_err(dir.path(), &["Gabel"], &["Z"]);
        assert!(
            matches!(&err, OpError::Selection(e) if matches!(&**e, SelectionError::UnknownVariant { code, .. } if code == "Z")),
            "{err:?}"
        );
        let err = export_err(dir.path(), &["Kurz"], &["A"]);
        assert!(
            matches!(&err, OpError::Selection(e) if matches!(&**e, SelectionError::VariantOnPlainCourse { course } if course == "Kurz")),
            "{err:?}"
        );
    }

    #[test]
    fn layouts_by_id_leave_the_courses_out() {
        let dir = viktoriapark_copy();
        let result = export(
            &ExportArgs {
                project: dir.path().to_path_buf(),
                layouts: vec!["a4-4000".into()],
                ..ExportArgs::default()
            },
            &mut |_| ControlFlow::Continue(()),
        )
        .unwrap();
        assert_eq!(result.mode, ExportMode::Layouts);
        assert!(result.course_file.is_none());
        assert_eq!(result.pages[0].sheet.course, None);
        let unknown = export(
            &ExportArgs {
                project: dir.path().to_path_buf(),
                courses: vec!["Nope".into()],
                ..ExportArgs::default()
            },
            &mut |_| ControlFlow::Continue(()),
        )
        .unwrap_err();
        assert!(
            matches!(&unknown, OpError::UnknownCourse { name, known } if name == "Nope" && known == &["Training"]),
            "{unknown:?}"
        );
    }
}
