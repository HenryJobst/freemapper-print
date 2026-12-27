// SPDX-License-Identifier: AGPL-3.0-or-later

//! Export: the layouts of a project as PDFs, one file `<layout id>.pdf` per layout (design §5), or, with a
//! course file, the courses: one PDF `<course>.pdf` per course, or all of them as the pages of one PDF. Of a course
//! that prints in parts, the parts a map flip joins are front and back of one PDF; a map exchange begins a new one.
//!
//! The sheets are drawn and written one after the other. Each page is dropped once its PDF bytes
//! exist, and the bytes once they are on disk, so memory does not grow with the number of sheets; a PDF of
//! several pages keeps only its bytes. The CLI, the MCP server and the editor share these loops.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::{ControlFlow, Range};
use std::path::{Path, PathBuf};

use crate::course::{Course, CoursePart};
use crate::courses::{LoadedCourses, layout_for};
use crate::omap::{MapCoord, MapDocument};
use crate::output::{OutputError, write_project_pdf};
use crate::parts::{Named, PartNote};
use crate::print::Orientation;
use crate::project::{LayoutSpec, LoadedProject, Project, SheetLang};
use crate::render::page::RenderedPage;
use crate::render::pdf::{MultiPagePdf, PdfError, PdfMeta, write_pdf};
use crate::sheet::course_sheet::part_file_stem;
use crate::sheet::{
    FileStems, LogoCache, SheetError, SheetLayouts, SheetNote, SheetReport, course_file_stem,
    render_course_sheet, render_description_back, render_sheet, variation_file_stem,
};
use crate::variations::Selection;

/// A layout id asked for that the project does not have.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the project has no layout `{id}`; its layouts are {}", known.join(", "))]
pub struct UnknownLayout {
    pub id: String,
    /// The ids of the project's layouts, in file order.
    pub known: Vec<String>,
}

/// A course asked for that the course file does not have.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the course file has no course `{name}`; its courses are {}", known.join(", "))]
pub struct UnknownCourse {
    pub name: String,
    /// The names of the courses, in file order (printed variations included), then the names of the variation
    /// courses.
    pub known: Vec<String>,
}

/// Why a selection of courses cannot be drawn.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SelectError {
    #[error(transparent)]
    Unknown(UnknownCourse),
    /// The selection names a variation course of which no variation prints. `first_codes` are its first codes,
    /// at most [`crate::variations::FIRST_CODES`].
    #[error("course {course} has {count} variations and none is chosen")]
    NothingChosen {
        course: String,
        count: u64,
        first_codes: Vec<String>,
    },
}

/// Why a layout or course could not be exported. Sheets before it are written already. The message names
/// the layout or course; the cause is the `source`, so that a chain of messages names it once.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("could not draw layout `{layout}`")]
    Sheet {
        layout: String,
        #[source]
        error: SheetError,
    },
    #[error("could not write the PDF of layout `{layout}`")]
    Pdf {
        layout: String,
        #[source]
        error: PdfError,
    },
    #[error("could not write the PDF of layout `{layout}`")]
    Write {
        layout: String,
        #[source]
        error: OutputError,
    },
    #[error("could not draw course `{course}`")]
    CourseSheet {
        course: String,
        #[source]
        error: SheetError,
    },
    #[error("could not write the PDF page of course `{course}`")]
    CoursePdf {
        course: String,
        #[source]
        error: PdfError,
    },
    /// The course PDF `file` (one course's, or the single file of all) could not be written.
    #[error("could not write {}", file.display())]
    CourseWrite {
        file: PathBuf,
        #[source]
        error: OutputError,
    },
}

/// What the callback of an export loop answers after each sheet: `()` goes on, and
/// `ControlFlow::Break(())` stops the loop before the next file (in a single file: the next sheet) is drawn, so a
/// caller can cancel a long export. A file that is being drawn is never cut short.
pub trait Proceed {
    /// True to draw the next sheet.
    fn go_on(self) -> bool;
}

impl Proceed for () {
    fn go_on(self) -> bool {
        true
    }
}

impl Proceed for ControlFlow<()> {
    fn go_on(self) -> bool {
        self.is_continue()
    }
}

/// One course drawn by [`export_courses`] or [`export_courses_single_file`].
#[derive(Debug, Clone, PartialEq)]
pub struct ExportedCourse<'a> {
    pub course: &'a Course<MapCoord>,
    /// The layout the course is printed on.
    pub layout: &'a LayoutSpec,
    /// The PDF file of the course; for the single file, the file the page goes into.
    pub path: PathBuf,
    /// The page number of the course's sheet in that file, from 1; in a file of its own the back of a map flip is
    /// page 2. A course with a back page ([`SheetReport::back_page`]) has it on the next page, which the single file
    /// counts.
    pub page: usize,
    /// The front and the back of the file when it holds both sides of a map flip; `None` for the single file.
    pub sides: Option<(&'a Course<MapCoord>, &'a Course<MapCoord>)>,
    pub report: SheetReport,
}

/// One layout written by [`export_layouts`].
#[derive(Debug, Clone, PartialEq)]
pub struct Exported<'a> {
    pub layout: &'a LayoutSpec,
    /// The PDF file written.
    pub path: PathBuf,
    pub report: SheetReport,
}

/// The layouts named in `ids`, in that order and each once; every layout in file order when `ids`
/// is empty.
pub fn select_layouts<'a>(
    project: &'a LoadedProject,
    ids: &[String],
) -> Result<Vec<&'a LayoutSpec>, UnknownLayout> {
    let layouts = &project.project.layouts;
    if ids.is_empty() {
        return Ok(layouts.iter().collect());
    }
    let mut selected: Vec<&LayoutSpec> = Vec::new();
    for id in ids {
        let layout = layouts
            .iter()
            .find(|l| &l.id == id)
            .ok_or_else(|| UnknownLayout {
                id: id.clone(),
                known: layouts.iter().map(|l| l.id.clone()).collect(),
            })?;
        if !selected.iter().any(|l| l.id == layout.id) {
            selected.push(layout);
        }
    }
    Ok(selected)
}

/// The PDF file of `layout` in `out_dir`: `<layout id>.pdf`. The project loader makes sure the id
/// is a plain file name.
pub fn pdf_path(out_dir: &Path, layout: &LayoutSpec) -> PathBuf {
    out_dir.join(format!("{}.pdf", layout.id))
}

/// The PDF of one sheet, in memory, and its report with the characters the font lacks. The page
/// is dropped before this returns. `check` uses it without writing anything. `logos` holds the
/// logos of the run, shared by its sheets.
pub fn sheet_pdf(
    project: &LoadedProject,
    map: &MapDocument,
    layout: &LayoutSpec,
    logos: &LogoCache,
) -> Result<(Vec<u8>, SheetReport), ExportError> {
    sheet_pdf_at(project, map, layout, logos, 6)
}

/// The report of [`sheet_pdf`] alone, as `check` needs it: the PDF is still made, for the characters the font
/// lacks and for the errors writing it would meet, but with the fastest compression and then dropped.
pub fn sheet_report(
    project: &LoadedProject,
    map: &MapDocument,
    layout: &LayoutSpec,
    logos: &LogoCache,
) -> Result<SheetReport, ExportError> {
    sheet_pdf_at(project, map, layout, logos, PdfMeta::FAST).map(|(_, report)| report)
}

fn sheet_pdf_at(
    project: &LoadedProject,
    map: &MapDocument,
    layout: &LayoutSpec,
    logos: &LogoCache,
    compression: u8,
) -> Result<(Vec<u8>, SheetReport), ExportError> {
    let (page, mut report) =
        render_sheet(project, map, layout, logos).map_err(|error| ExportError::Sheet {
            layout: layout.id.clone(),
            error,
        })?;
    let page = TrackedPage::new(page);
    let title = format!("{} ({})", project.project.event.title, layout.id);
    let meta = PdfMeta::new(&title).compressed(compression);
    let (pdf, info) = write_pdf(&page.page, &meta).map_err(|error| ExportError::Pdf {
        layout: layout.id.clone(),
        error,
    })?;
    drop(page);
    report.print.missing_glyphs = info.missing_glyphs.into_iter().collect();
    Ok((pdf, report))
}

/// Draws and writes `layouts` one after the other into `out_dir` (which must exist; a missing
/// folder is a write error, never created), each through [`write_project_pdf`], and hands each
/// written layout to `on_layout` before the next is drawn.
/// Stops at the first layout that fails; the ones before it stay written. Each logo file is
/// decoded once for all layouts ([`LogoCache`]). When `on_layout` answers stop ([`Proceed`]), the
/// export ends there with `Ok`, and the layouts written so far stay written.
pub fn export_layouts<'a, R: Proceed>(
    project: &LoadedProject,
    map: &MapDocument,
    layouts: &[&'a LayoutSpec],
    out_dir: &Path,
    mut on_layout: impl FnMut(Exported<'a>) -> R,
) -> Result<(), ExportError> {
    let logos = LogoCache::new();
    for &layout in layouts {
        let (pdf, report) = sheet_pdf(project, map, layout, &logos)?;
        let path = pdf_path(out_dir, layout);
        write_project_pdf(&project.dir, &path, &pdf).map_err(|error| ExportError::Write {
            layout: layout.id.clone(),
            error,
        })?;
        drop(pdf);
        let go_on = on_layout(Exported {
            layout,
            path,
            report,
        })
        .go_on();
        if !go_on {
            break;
        }
    }
    Ok(())
}

/// The courses named in `names`, in that order and each once; every course in file order when `names` is
/// empty, the printed variations among them. Names match exactly, in the order of [`LoadedCourses::named`]. A course
/// or variation that prints in parts selects all its parts, and a variation course its printed variations in the
/// order chosen ([`SelectError::NothingChosen`] when none prints).
pub fn select_courses<'a>(
    courses: &'a LoadedCourses,
    names: &[String],
) -> Result<Vec<&'a Course<MapCoord>>, SelectError> {
    let all = &courses.event.courses;
    if names.is_empty() {
        return Ok(all.iter().collect());
    }
    let mut selected: Vec<&Course<MapCoord>> = Vec::new();
    let mut seen: HashSet<*const Course<MapCoord>> = HashSet::new();
    let mut add = |course: &'a Course<MapCoord>| {
        if seen.insert(std::ptr::from_ref(course)) {
            selected.push(course);
        }
    };
    for name in names {
        match courses.named(name) {
            None => {
                return Err(SelectError::Unknown(UnknownCourse {
                    name: name.clone(),
                    known: courses.known_names(),
                }));
            }
            Some(Named::Variations(v)) if v.chosen.is_empty() => {
                return Err(SelectError::NothingChosen {
                    course: v.course.clone(),
                    count: v.count,
                    first_codes: v.first_codes.clone(),
                });
            }
            Some(_) => courses.sheets_of(name).into_iter().for_each(&mut add),
        }
    }
    Ok(selected)
}

/// The courses a run selects ([`crate::variations::resolve_selection`]). Variants are those variations of their
/// course, in the order given, whatever else has their names; one that does not print adds nothing, and an error in
/// [`LoadedCourses::variation_notes`] says why. Without variants the names go to [`select_courses`].
pub fn select_for_run<'a>(
    courses: &'a LoadedCourses,
    selection: &Selection,
) -> Result<Vec<&'a Course<MapCoord>>, SelectError> {
    let variants = &selection.request.replace;
    if variants.is_empty() {
        return select_courses(courses, &selection.names);
    }
    let of_course = |(course, codes): &(String, Vec<String>)| -> Vec<_> {
        let sheets = codes.iter().map(|c| courses.variation_sheets(course, c));
        sheets.flatten().collect()
    };
    Ok(variants.iter().flat_map(of_course).collect())
}

/// The PDF files of an export per course. Parts that a map flip joins are front and back of one file.
struct CourseFiles<'a> {
    courses: &'a LoadedCourses,
    /// Of each course of the event, in order, the positions of the courses on its sheet of paper, front first.
    papers: Vec<Range<usize>>,
    /// The stem of the file each course goes to with everything on its sheet of paper.
    stems: Vec<String>,
    /// The stem of the file of each course that is exported without its other side.
    alone: Vec<String>,
    /// The stems taken.
    taken: FileStems,
}

/// One PDF file of an export per course.
struct PaperFile<'a> {
    stem: String,
    /// What the PDF calls its content: the name of the course or part, or of both parts (`X-1+2`).
    title: String,
    /// One course, or the front and the back.
    sheets: Vec<&'a Course<MapCoord>>,
    /// The position in the event of the course, of a course in parts that of its first.
    course_at: usize,
}

impl<'a> CourseFiles<'a> {
    /// Stems are made unique over all courses ([`course_file_stem`]), so a course keeps its file name whatever is
    /// selected. Every course takes the one of its own name first, a course in parts too: its file when one sheet of
    /// paper holds them all. The files of single parts and pairs come next, last those of single sides. So of a course
    /// and a part with one name the part gets the number.
    fn new(courses: &'a LoadedCourses) -> Self {
        let all = &courses.event.courses;
        let mut taken = FileStems::default();
        let is_first = |c: &Course<MapCoord>| c.part.as_ref().is_none_or(|p| p.number == 1);
        let mut stems: Vec<String> = all
            .iter()
            .map(|c| match is_first(c) {
                true => sheet_stem(courses, c, "", &mut taken),
                false => String::new(),
            })
            .collect();
        let papers = courses.papers();
        for paper in &papers {
            let suffix = paper_suffix(&all[paper.clone()]);
            if !suffix.is_empty() {
                stems[paper.start] = sheet_stem(courses, &all[paper.start], &suffix, &mut taken);
            }
            let stem = stems[paper.start].clone();
            stems[paper.clone()].fill(stem);
        }
        let mut alone = stems.clone();
        for at in papers.iter().filter(|p| p.len() > 1).cloned().flatten() {
            let suffix = paper_suffix(&all[at..=at]);
            alone[at] = sheet_stem(courses, &all[at], &suffix, &mut taken);
        }
        let per_course = papers.iter().flat_map(|p| p.clone().map(|_| p.clone()));
        CourseFiles {
            courses,
            papers: per_course.collect(),
            stems,
            alone,
            taken,
        }
    }

    /// The files of an export of `selected` (courses of the event), in the order of the first course of each. A sheet
    /// of paper with both sides selected is one file, front first.
    fn of(&self, selected: &[&'a Course<MapCoord>]) -> Vec<PaperFile<'a>> {
        let all = &self.courses.event.courses;
        let place: HashMap<*const Course<MapCoord>, usize> = all
            .iter()
            .enumerate()
            .map(|(at, c)| (std::ptr::from_ref(c), at))
            .collect();
        let places: Vec<usize> = selected
            .iter()
            .map(|c| {
                let at = place.get(&std::ptr::from_ref(*c));
                *at.expect("a selected course is a course of the course file")
            })
            .collect();
        let chosen: HashSet<usize> = places.iter().copied().collect();
        let mut done = HashSet::new();
        let mut files = Vec::with_capacity(selected.len());
        for at in places {
            let paper = &self.papers[at];
            let whole = paper.clone().all(|side| chosen.contains(&side));
            let (sides, stem) = if whole {
                (paper.clone(), &self.stems[at])
            } else {
                (at..at + 1, &self.alone[at])
            };
            if done.insert(sides.start) {
                let before = |p: &CoursePart| p.number as usize - 1;
                let course_at = sides.start - all[sides.start].part.as_ref().map_or(0, before);
                let sheets = &all[sides];
                files.push(PaperFile {
                    course_at,
                    stem: stem.clone(),
                    title: format!("{}{}", uncut_name(&sheets[0]), paper_suffix(sheets)),
                    sheets: sheets.iter().collect(),
                });
            }
        }
        files
    }
}

/// The name of `course`, for a part that of the course it was cut from.
pub(crate) fn uncut_name(course: &Course<MapCoord>) -> &str {
    course.part.as_ref().map_or(&course.name, |p| &p.course)
}

/// What a file with `sheets`, the courses on one sheet of paper, adds to the name of the course: nothing when it holds
/// the whole course, else the numbers of its parts (`-1`, `-2+3`).
fn paper_suffix(sheets: &[Course<MapCoord>]) -> String {
    let parts: Vec<_> = sheets.iter().filter_map(|c| c.part.as_ref()).collect();
    if parts
        .first()
        .is_none_or(|p| p.count as usize == parts.len())
    {
        return String::new();
    }
    let numbers: Vec<String> = parts.iter().map(|p| p.number.to_string()).collect();
    format!("-{}", numbers.join("+"))
}

/// A stem for the course that `course` is or was cut from, with `suffix`.
fn sheet_stem(
    courses: &LoadedCourses,
    course: &Course<MapCoord>,
    suffix: &str,
    taken: &mut FileStems,
) -> String {
    let name = uncut_name(course);
    let base = courses.row_key(course).course;
    match name.strip_prefix(base).and_then(|r| r.strip_prefix(' ')) {
        // A printed variation keeps its code when the name is cut.
        Some(code) => variation_file_stem(base, &format!("{code}{suffix}"), taken),
        _ => part_file_stem(name, suffix, taken),
    }
}

/// The PDF file of each course of the course file, in file order, when all are exported: `<out_dir>/<stem>.pdf`. The
/// front and the back of a sheet of paper have the same.
pub fn course_pdf_paths(courses: &LoadedCourses, out_dir: &Path) -> Vec<PathBuf> {
    let stems = CourseFiles::new(courses).stems;
    stems.iter().map(|stem| pdf_in(out_dir, stem)).collect()
}

fn pdf_in(out_dir: &Path, stem: &str) -> PathBuf {
    out_dir.join(pdf_name(stem))
}

fn pdf_name(stem: &str) -> String {
    format!("{stem}.pdf")
}

/// The notes about the parts of `courses`: per course that prints in parts the files of an export of everything, then
/// what is wrong with its sheets of paper.
pub(crate) fn part_notes(project: &Project, courses: &LoadedCourses) -> Vec<PartNote> {
    let all: Vec<_> = courses.event.courses.iter().collect();
    let mut notes: Vec<PartNote> = Vec::new();
    // The files of one course follow each other; its first starts with part 1.
    let mut of_course = Vec::new();
    let mut after_flip = false;
    for file in CourseFiles::new(courses).of(&all) {
        let Some(part) = &file.sheets[0].part else {
            continue;
        };
        if part.number == 1 {
            notes.append(&mut of_course);
            of_course.push(PartNote::Parts {
                course: part.course.clone(),
                settings: courses.row_key(file.sheets[0]).course.to_string(),
                parts: part.count as usize,
                files: Vec::new(),
            });
        } else if after_flip {
            of_course.push(PartNote::FlipThirdSide {
                course: part.course.clone(),
                part: part.number,
            });
        }
        if let Some(PartNote::Parts { files, .. }) = of_course.first_mut() {
            files.push(pdf_name(&file.stem));
        }
        if let [front, back] = file.sheets[..]
            && pages_differ(project, courses, front, back)
        {
            of_course.push(PartNote::FlipPageDiffers {
                course: part.course.clone(),
                front: part.number,
                back: part.number + 1,
            });
        }
        let last = file.sheets.last().and_then(|c| c.part.as_ref());
        after_flip = last.is_some_and(|p| p.ends_with_flip);
    }
    notes.append(&mut of_course);
    notes
}

/// Whether the layouts of `front` and `back` have different page sizes or fix different orientations.
fn pages_differ(
    project: &Project,
    courses: &LoadedCourses,
    front: &Course<MapCoord>,
    back: &Course<MapCoord>,
) -> bool {
    let [front, back] = [front, back].map(|c| layout_for(project, courses.row_key(c)).0);
    let fixed = [front, back]
        .iter()
        .all(|l| l.orientation != Orientation::Auto);
    front.portrait_mm() != back.portrait_mm() || (fixed && front.orientation != back.orientation)
}

/// Puts the files that an export of `selected` writes into the [`PartNote::Parts`] of `notes`: one side of a pair alone
/// has a file of its own, and with `single_file` everything goes there. The notes about the parts and the flips of a
/// course that the export leaves out go.
pub fn name_written_files(
    notes: &mut Vec<SheetNote>,
    courses: &LoadedCourses,
    selected: &[&Course<MapCoord>],
    single_file: Option<&Path>,
) {
    let single = single_file
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned());
    // Two courses can have one name, so their files go by the position of the course.
    let mut written: HashMap<usize, Vec<String>> = HashMap::new();
    let files = CourseFiles::new(courses).of(selected);
    for file in files.iter().filter(|f| f.sheets[0].part.is_some()) {
        let names = written.entry(file.course_at).or_default();
        match &single {
            Some(name) => *names = vec![name.clone()],
            None => names.push(pdf_name(&file.stem)),
        }
    }
    // Each course in parts has one note with files, in the order of the event, and its flip notes follow that one
    // ([`part_notes`]).
    let is_first = |c: &Course<MapCoord>| c.part.as_ref().is_some_and(|p| p.number == 1);
    let courses = courses.event.courses.iter().enumerate();
    let mut split = courses.filter(|(_, c)| is_first(c)).map(|(at, _)| at);
    let mut exported = false;
    notes.retain_mut(|note| match note {
        SheetNote::Part(PartNote::Parts { files, .. }) => {
            let names = split.next().and_then(|at| written.remove(&at));
            exported = names.is_some();
            *files = names.unwrap_or_default();
            exported
        }
        SheetNote::Part(PartNote::FlipPageDiffers { .. } | PartNote::FlipThirdSide { .. }) => {
            exported
        }
        _ => true,
    });
}

/// The single PDF of all courses: `<out_dir>/<event stem> - alle Bahnen.pdf` on German sheets, `… - all
/// courses.pdf` on English ones, the event stem made from the event title as course stems are, and the whole
/// unique against the course stems.
pub fn single_file_path(
    project: &LoadedProject,
    courses: &LoadedCourses,
    out_dir: &Path,
) -> PathBuf {
    let event = &project.project.event;
    let suffix = match event.lang {
        SheetLang::De => " - alle Bahnen",
        SheetLang::En => " - all courses",
    };
    let event_stem = course_file_stem(&event.title, &mut FileStems::default());
    let mut taken = CourseFiles::new(courses).taken;
    let stem = course_file_stem(&format!("{event_stem}{suffix}"), &mut taken);
    out_dir.join(format!("{stem}.pdf"))
}

/// A drawn sheet: the layout the project has for it and its report.
type Drawn<'a> = (&'a LayoutSpec, SheetReport);

/// What the sheets of one run share.
struct Run<'a, 'r> {
    project: &'a LoadedProject,
    map: &'r MapDocument,
    courses: &'r LoadedCourses,
    logos: &'r LogoCache,
    layouts: SheetLayouts<'a, 'r>,
}

impl<'a, 'r> Run<'a, 'r> {
    fn new(
        project: &'a LoadedProject,
        map: &'r MapDocument,
        courses: &'r LoadedCourses,
        logos: &'r LogoCache,
    ) -> Self {
        Run {
            project,
            map,
            courses,
            logos,
            layouts: SheetLayouts::new(project, map, courses),
        }
    }

    /// Draws `course` on its layout ([`crate::sheet::sheet_layout`]), counted by [`live_pages`] while it exists. The
    /// layout returned is the one the project has.
    fn page(
        &mut self,
        course: &Course<MapCoord>,
    ) -> Result<(TrackedPage, &'a LayoutSpec, SheetReport), ExportError> {
        let failed = |error| ExportError::CourseSheet {
            course: course.name.clone(),
            error,
        };
        let layout = self.layouts.of(course).map_err(failed)?;
        let (page, report) = render_course_sheet(
            self.project,
            self.map,
            self.courses,
            course,
            &layout,
            self.logos,
        )
        .map_err(failed)?;
        let (own, _) = layout_for(&self.project.project, self.courses.row_key(course));
        Ok((TrackedPage::new(page), own, report))
    }

    /// The back page of `course` ([`render_description_back`]), counted by [`live_pages`] while it exists, and its
    /// notes merged into `report`, the report of the front sheet, without repeats.
    fn back_page(
        &self,
        course: &Course<MapCoord>,
        layout: &LayoutSpec,
        report: &mut SheetReport,
    ) -> Result<TrackedPage, ExportError> {
        let (page, back) =
            render_description_back(self.project, self.map, self.courses, course, layout, report)
                .map_err(|error| ExportError::CourseSheet {
                course: course.name.clone(),
                error,
            })?;
        for note in back.notes {
            if !report.notes.contains(&note) {
                report.notes.push(note);
            }
        }
        Ok(TrackedPage::new(page))
    }

    /// Adds `page`, the sheet of `course`, to `pdf`, and after it the back page when its description goes there. The
    /// characters the font lacks go into `report`.
    fn add_pages(
        &self,
        pdf: &mut MultiPagePdf,
        course: &Course<MapCoord>,
        (page, layout, mut report): (TrackedPage, &'a LayoutSpec, SheetReport),
    ) -> Result<(&'a LayoutSpec, SheetReport), ExportError> {
        let pdf_error = |error| ExportError::CoursePdf {
            course: course.name.clone(),
            error,
        };
        let front = pdf.add_page(&page.page).map_err(pdf_error)?;
        drop(page);
        add_missing_glyphs(&mut report, front.missing_glyphs);
        if report.back_page {
            let back = self.back_page(course, layout, &mut report)?;
            let info = pdf.add_page(&back.page).map_err(pdf_error)?;
            drop(back);
            add_missing_glyphs(&mut report, info.missing_glyphs);
        }
        Ok((layout, report))
    }

    /// The PDF of the sheet of `course`, with its layout and its report.
    fn sheet_pdf(
        &mut self,
        course: &Course<MapCoord>,
        compression: u8,
    ) -> Result<(Vec<u8>, &'a LayoutSpec, SheetReport), ExportError> {
        let (page, layout, mut report) = self.page(course)?;
        let meta = self.meta(&course.name).compressed(compression);
        if report.back_page {
            // Front and back in one PDF. `MultiPagePdf` (core) always compresses at level 6, so `compression` does not
            // apply here: `check` pays the full compression for these courses, and an export of them is a little
            // slower than the one-page path at `FAST` would be. Accepted (ADR 0081) until the core writer takes a
            // level.
            let mut pdf = MultiPagePdf::new();
            let (layout, report) = self.add_pages(&mut pdf, course, (page, layout, report))?;
            return Ok((pdf.finish(&meta), layout, report));
        }
        let (pdf, info) = write_pdf(&page.page, &meta).map_err(|error| ExportError::CoursePdf {
            course: course.name.clone(),
            error,
        })?;
        drop(page);
        report.print.missing_glyphs = info.missing_glyphs.into_iter().collect();
        Ok((pdf, layout, report))
    }

    /// The PDF of `file`, with the layout and report of each of its sheets.
    fn file_pdf(&mut self, file: &PaperFile<'_>) -> Result<(Vec<u8>, Vec<Drawn<'a>>), ExportError> {
        if let [course] = file.sheets[..] {
            let (pdf, layout, report) = self.sheet_pdf(course, 6)?;
            return Ok((pdf, vec![(layout, report)]));
        }
        let mut pdf = MultiPagePdf::new();
        let mut drawn = Vec::with_capacity(file.sheets.len());
        for course in &file.sheets {
            let page = self.page(course)?;
            drawn.push(self.add_pages(&mut pdf, course, page)?);
        }
        Ok((pdf.finish(&self.meta(&file.title)), drawn))
    }

    /// The metadata of a PDF that shows `content`.
    fn meta(&self, content: &str) -> PdfMeta {
        let event = &self.project.project.event.title;
        PdfMeta::new(&format!("{event} ({content})"))
    }
}

/// Adds the characters a page's font lacks to the report, once each and in order.
fn add_missing_glyphs(report: &mut SheetReport, glyphs: BTreeSet<char>) {
    let all: BTreeSet<char> = report
        .print
        .missing_glyphs
        .iter()
        .copied()
        .chain(glyphs)
        .collect();
    report.print.missing_glyphs = all.into_iter().collect();
}

/// The PDF of one course sheet, in memory, with its layout and its report with the characters the font lacks.
/// The page is dropped before this returns. `check` uses it without writing anything.
pub fn course_sheet_pdf<'a>(
    project: &'a LoadedProject,
    map: &MapDocument,
    courses: &LoadedCourses,
    course: &Course<MapCoord>,
    logos: &LogoCache,
) -> Result<(Vec<u8>, &'a LayoutSpec, SheetReport), ExportError> {
    Run::new(project, map, courses, logos).sheet_pdf(course, 6)
}

/// The layout and report of [`course_sheet_pdf`] alone, as `check` and `numbers accept` need them: the PDF is
/// still made, but with the fastest compression and then dropped.
pub fn course_sheet_report<'a>(
    project: &'a LoadedProject,
    map: &MapDocument,
    courses: &LoadedCourses,
    course: &Course<MapCoord>,
    logos: &LogoCache,
) -> Result<(&'a LayoutSpec, SheetReport), ExportError> {
    let mut run = Run::new(project, map, courses, logos);
    let (_, layout, report) = run.sheet_pdf(course, PdfMeta::FAST)?;
    Ok((layout, report))
}

/// The layout and report of each course of `selected`, as [`course_sheet_report`] gives them, one after the other. The
/// two sides of a map flip are measured once when they follow each other.
pub fn course_sheet_reports<'a, 'r>(
    project: &'a LoadedProject,
    map: &'r MapDocument,
    courses: &'r LoadedCourses,
    selected: &'r [&'r Course<MapCoord>],
    logos: &'r LogoCache,
) -> impl Iterator<
    Item = (
        &'r Course<MapCoord>,
        Result<(&'a LayoutSpec, SheetReport), ExportError>,
    ),
> + use<'a, 'r> {
    let mut run = Run::new(project, map, courses, logos);
    selected.iter().map(move |&course| {
        let sheet = run.sheet_pdf(course, PdfMeta::FAST);
        (course, sheet.map(|(_, layout, report)| (layout, report)))
    })
}

/// Draws and writes `selected` (courses of `courses`) file by file into `out_dir` (which must exist; a missing folder
/// is a write error, never created), through [`write_project_pdf`]. Each course has a file of its own, except that the
/// two parts a map flip joins are front and back of one when both are selected; a side alone has another file, so the
/// one of the pair stays as it is. The names do not depend on what is selected ([`course_pdf_paths`] for all).
///
/// Hands each course to `on_course` once its file is written and before the next is drawn. Stops at the first course
/// that fails; the files before it stay written, and of its own file nothing. When `on_course` answers stop
/// ([`Proceed`]), the export ends there with `Ok`, and the files written so far stay written, a pair with both sides.
pub fn export_courses<'a, R: Proceed>(
    project: &'a LoadedProject,
    map: &MapDocument,
    courses: &'a LoadedCourses,
    selected: &[&'a Course<MapCoord>],
    out_dir: &Path,
    mut on_course: impl FnMut(ExportedCourse<'a>) -> R,
) -> Result<(), ExportError> {
    let logos = LogoCache::new();
    let mut run = Run::new(project, map, courses, &logos);
    for file in CourseFiles::new(courses).of(selected) {
        let (pdf, drawn) = run.file_pdf(&file)?;
        let path = pdf_in(out_dir, &file.stem);
        write_project_pdf(&project.dir, &path, &pdf).map_err(|error| ExportError::CourseWrite {
            file: path.clone(),
            error,
        })?;
        drop(pdf);
        let sides = match file.sheets[..] {
            [front, back] => Some((front, back)),
            _ => None,
        };
        for (i, (course, (layout, report))) in file.sheets.into_iter().zip(drawn).enumerate() {
            let done = ExportedCourse {
                course,
                layout,
                path: path.clone(),
                page: i + 1,
                sides,
                report,
            };
            if !on_course(done).go_on() {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// Draws `selected` one after the other, the two sides of a map flip together and front first, as the pages of one
/// PDF, [`single_file_path`] in `out_dir` (which must exist; it is not created), written through [`write_project_pdf`],
/// each page on its course's layout and paper. Each page is dropped once it is in the PDF, so only one is held at a
/// time; the PDF bytes grow until the file is written at the end. `on_course` gets each course once its page is in the
/// PDF, before the file is written. Returns the file written, or `None` without a course: a PDF has at least one page.
/// Nothing is written when a course fails, and nothing when `on_course` answers stop ([`Proceed`]): then the result is
/// `None` too.
pub fn export_courses_single_file<'a, R: Proceed>(
    project: &'a LoadedProject,
    map: &MapDocument,
    courses: &'a LoadedCourses,
    selected: &[&'a Course<MapCoord>],
    out_dir: &Path,
    mut on_course: impl FnMut(ExportedCourse<'a>) -> R,
) -> Result<Option<PathBuf>, ExportError> {
    if selected.is_empty() {
        return Ok(None);
    }
    let logos = LogoCache::new();
    let path = single_file_path(project, courses, out_dir);
    let mut pdf = MultiPagePdf::new();
    let mut run = Run::new(project, map, courses, &logos);
    let files = CourseFiles::new(courses).of(selected);
    for course in files.into_iter().flat_map(|f| f.sheets) {
        let page = run.page(course)?;
        // The page of the course is its front; a back page follows it.
        let front_page = pdf.len() + 1;
        let (layout, report) = run.add_pages(&mut pdf, course, page)?;
        let go_on = on_course(ExportedCourse {
            course,
            layout,
            path: path.clone(),
            page: front_page,
            sides: None,
            report,
        })
        .go_on();
        if !go_on {
            return Ok(None);
        }
    }
    let bytes = pdf.finish(&PdfMeta::new(&project.project.event.title));
    write_project_pdf(&project.dir, &path, &bytes).map_err(|error| ExportError::CourseWrite {
        file: path.clone(),
        error,
    })?;
    Ok(Some(path))
}

/// A rendered page counted by [`live_pages`] while it exists.
pub(crate) struct TrackedPage {
    page: RenderedPage,
    items: usize,
}

impl TrackedPage {
    pub(crate) fn new(page: RenderedPage) -> Self {
        let items = page.primitives.len() + page.sheet.len();
        #[cfg(any(test, feature = "test-hooks"))]
        live_pages::add(items);
        TrackedPage { page, items }
    }
}

impl Drop for TrackedPage {
    fn drop(&mut self) {
        #[cfg(any(test, feature = "test-hooks"))]
        live_pages::remove(self.items);
        #[cfg(not(any(test, feature = "test-hooks")))]
        let _ = self.items;
    }
}

/// Test hook (feature `test-hooks`): how many rendered pages this module and [`crate::sheet::sheet_layout`]
/// hold on this thread, and the most at once. The counts are per thread, so tests running side by side do not mix.
#[cfg(any(test, feature = "test-hooks"))]
#[doc(hidden)]
pub mod live_pages {
    use std::cell::Cell;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Stats {
        /// Pages alive now.
        pub live: usize,
        /// Primitives and sheet items of the pages alive now.
        pub live_items: usize,
        /// Most pages alive at once since the last [`reset`].
        pub peak_live: usize,
        /// Most primitives and sheet items held at once since the last [`reset`].
        pub peak_items: usize,
        /// Pages built since the last [`reset`].
        pub built: usize,
    }

    const ZERO: Stats = Stats {
        live: 0,
        live_items: 0,
        peak_live: 0,
        peak_items: 0,
        built: 0,
    };

    thread_local! {
        static STATS: Cell<Stats> = const { Cell::new(ZERO) };
    }

    /// Sets the peaks to the current counts.
    pub fn reset() {
        STATS.with(|s| {
            let now = s.get();
            s.set(Stats {
                peak_live: now.live,
                peak_items: now.live_items,
                built: 0,
                ..now
            });
        });
    }

    pub fn stats() -> Stats {
        STATS.with(Cell::get)
    }

    pub(super) fn add(items: usize) {
        STATS.with(|s| {
            let mut st = s.get();
            st.live += 1;
            st.built += 1;
            st.live_items += items;
            st.peak_live = st.peak_live.max(st.live);
            st.peak_items = st.peak_items.max(st.live_items);
            s.set(st);
        });
    }

    pub(super) fn remove(items: usize) {
        STATS.with(|s| {
            let mut st = s.get();
            st.live = st.live.saturating_sub(1);
            st.live_items = st.live_items.saturating_sub(items);
            s.set(st);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal() -> LoadedProject {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/projects/minimal")
            .join(crate::project::FILE_NAME);
        let mut p = crate::project::load(&path).unwrap();
        let mut b = p.project.layouts[0].clone();
        b.id = "b".into();
        p.project.layouts.push(b);
        p
    }

    #[test]
    fn selects_in_the_given_order_once() {
        let p = minimal();
        let ids = |sel: Vec<&LayoutSpec>| sel.iter().map(|l| l.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(select_layouts(&p, &[]).unwrap()), ["a4", "b"]);
        let ask = ["b".to_string(), "a4".to_string(), "b".to_string()];
        assert_eq!(ids(select_layouts(&p, &ask).unwrap()), ["b", "a4"]);
        let err = select_layouts(&p, &["zz".to_string()]).unwrap_err();
        assert_eq!(err.known, ["a4", "b"]);
        assert!(err.to_string().contains("`zz`") && err.to_string().contains("a4, b"));
    }

    #[test]
    fn pdf_named_after_the_layout() {
        let p = minimal();
        assert_eq!(
            pdf_path(Path::new("/out"), &p.project.layouts[1]),
            Path::new("/out/b.pdf")
        );
    }

    #[test]
    fn exports_one_page_at_a_time() {
        let p = minimal();
        let map = crate::omap::read::read_map_file(&p.map_path()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let layouts = select_layouts(&p, &[]).unwrap();
        live_pages::reset();
        let mut written = Vec::new();
        export_layouts(&p, &map, &layouts, dir.path(), |done| {
            assert_eq!(live_pages::stats().live, 0);
            assert!(std::fs::read(&done.path).unwrap().starts_with(b"%PDF"));
            written.push(done.layout.id.clone());
        })
        .unwrap();
        assert_eq!(written, ["a4", "b"]);
        assert_eq!(live_pages::stats().peak_live, 1);
    }

    const TWO_PAPERS: &str = "[[layouts]]\nid = \"a4\"\norientation = \"portrait\"\nnorth_lines = \"never\"\n\
        [[layouts]]\nid = \"a3\"\npaper = \"A3\"\norientation = \"landscape\"\nnorth_lines = \"never\"\n\
        [[assignments]]\ncourse = \"D/H 12\"\nlayout = \"a3\"\n";

    /// The MediaBoxes of a PDF in page order (as written: one per page object).
    fn media_boxes(pdf: &[u8]) -> Vec<String> {
        let text = String::from_utf8_lossy(pdf);
        text.match_indices("/MediaBox [")
            .map(|(i, _)| {
                let rest = &text[i + 11..];
                rest[..rest.find(']').unwrap()].to_string()
            })
            .collect()
    }

    fn page_count(pdf: &[u8]) -> usize {
        let text = String::from_utf8_lossy(pdf);
        let i = text.find("/Count ").unwrap() + 7;
        text[i..]
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap()
            .parse()
            .unwrap()
    }

    const A4_BOX: &str = "0 0 595.2756 841.8898";
    const A3_LANDSCAPE_BOX: &str = "0 0 1190.5511 841.8898";

    #[test]
    fn selects_courses_in_the_given_order_once() {
        let (_d, _p, _m, courses) = crate::sheet::course_sheet::course_project(TWO_PAPERS);
        let names =
            |sel: Vec<&Course<MapCoord>>| sel.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
        assert_eq!(
            names(select_courses(&courses, &[]).unwrap()),
            ["Kurz", "D/H 12"]
        );
        let ask = [
            "D/H 12".to_string(),
            "Kurz".to_string(),
            "D/H 12".to_string(),
        ];
        assert_eq!(
            names(select_courses(&courses, &ask).unwrap()),
            ["D/H 12", "Kurz"]
        );
        let err = select_courses(&courses, &["kurz".to_string()]).unwrap_err();
        let SelectError::Unknown(unknown) = &err else {
            panic!("{err:?}")
        };
        assert_eq!(unknown.known, ["Kurz", "D/H 12"]);
        assert!(err.to_string().contains("`kurz`"), "{err}");
    }

    #[test]
    fn variations_differing_only_in_case_get_distinct_files() {
        let (_d, _p, _m, mut courses) = crate::sheet::course_sheet::course_project(TWO_PAPERS);
        courses.event.courses[0].name = "X Ab".into();
        courses.event.courses[1].name = "X AB".into();
        courses
            .variations
            .push(crate::variations::CourseVariations {
                course: "X".into(),
                count: 52 * 52,
                count_saturated: false,
                first_codes: Vec::new(),
                chosen: vec!["Ab".into(), "AB".into()],
                controls: Vec::new(),
                print_scale_hint: None,
            });
        let paths = course_pdf_paths(&courses, Path::new("/out"));
        assert_eq!(paths.len(), 2);
        assert_ne!(paths[0], paths[1]);
        let lower = |p: &PathBuf| p.to_string_lossy().to_lowercase();
        assert_ne!(lower(&paths[0]), lower(&paths[1]), "{paths:?}");
        assert_eq!(paths[0], Path::new("/out/X Ab.pdf"));
    }

    #[test]
    fn export_per_course() {
        let (dir, p, map, courses) = crate::sheet::course_sheet::course_project(TWO_PAPERS);
        let out = dir.path().join("out");
        std::fs::create_dir(&out).unwrap();
        let selected = select_courses(&courses, &[]).unwrap();
        let mut done = Vec::new();
        export_courses(&p, &map, &courses, &selected, &out, |c| {
            assert_eq!(c.page, 1);
            done.push((c.course.name.clone(), c.layout.id.clone(), c.path.clone()));
        })
        .unwrap();
        assert_eq!(
            done,
            [
                ("Kurz".to_string(), "a4".to_string(), out.join("Kurz.pdf")),
                (
                    "D/H 12".to_string(),
                    "a3".to_string(),
                    out.join("D-H 12.pdf")
                ),
            ]
        );
        let kurz = std::fs::read(out.join("Kurz.pdf")).unwrap();
        assert_eq!(page_count(&kurz), 1);
        assert_eq!(media_boxes(&kurz), [A4_BOX]);
        assert!(
            kurz.windows(4).any(|w| w == b"/Mul"),
            "overprint with Multiply"
        );
        let dh = std::fs::read(out.join("D-H 12.pdf")).unwrap();
        assert_eq!(media_boxes(&dh), [A3_LANDSCAPE_BOX]);
        // A filtered export keeps the file names.
        let only = select_courses(&courses, &["D/H 12".to_string()]).unwrap();
        let mut paths = Vec::new();
        export_courses(&p, &map, &courses, &only, &out, |c| paths.push(c.path)).unwrap();
        assert_eq!(paths, [out.join("D-H 12.pdf")]);
    }

    #[test]
    fn export_single_file_has_one_page_per_course() {
        let (dir, p, map, courses) = crate::sheet::course_sheet::course_project(TWO_PAPERS);
        let selected = select_courses(&courses, &[]).unwrap();
        let mut pages = Vec::new();
        let path = export_courses_single_file(&p, &map, &courses, &selected, dir.path(), |c| {
            pages.push((c.page, c.course.name.clone(), c.path.clone()));
        })
        .unwrap()
        .unwrap();
        assert_eq!(path, dir.path().join("Lübeck Training - alle Bahnen.pdf"));
        assert_eq!(
            pages,
            [
                (1, "Kurz".to_string(), path.clone()),
                (2, "D/H 12".to_string(), path.clone())
            ]
        );
        let pdf = std::fs::read(&path).unwrap();
        assert_eq!(page_count(&pdf), 2);
        assert_eq!(media_boxes(&pdf), [A4_BOX, A3_LANDSCAPE_BOX]);
        assert!(!dir.path().join("Kurz.pdf").exists());
    }

    /// A tiny layout where the description box of Kurz fits nowhere, so its row sends it to a back page.
    const BACK_PROJECT: &str = "[[layouts]]\nid = \"small\"\npage_mm = [60.0, 70.0]\norientation = \"landscape\"\n\
        north_lines = \"never\"\nmap_frame = { margin_mm = 8.0 }\n\
        [[description_placements]]\ncourse = \"Kurz\"\nat = \"auto\"\nfallback = \"back\"\n";

    fn back_project() -> (tempfile::TempDir, LoadedProject, MapDocument, LoadedCourses) {
        let (dir, p, map, mut courses) = crate::sheet::course_sheet::course_project(BACK_PROJECT);
        crate::sheet::course_sheet::tests::as_ppen(&mut courses);
        (dir, p, map, courses)
    }

    #[test]
    fn a_course_with_a_back_page_exports_two_pages() {
        let (dir, p, map, courses) = back_project();
        let out = dir.path().join("out");
        std::fs::create_dir(&out).unwrap();
        let selected = select_courses(&courses, &[]).unwrap();
        let mut done = Vec::new();
        export_courses(&p, &map, &courses, &selected, &out, |c| {
            done.push((c.course.name.clone(), c.page, c.report.back_page));
        })
        .unwrap();
        assert_eq!(
            done,
            [
                ("Kurz".to_string(), 1, true),
                ("D/H 12".to_string(), 1, false)
            ]
        );
        let kurz = std::fs::read(out.join("Kurz.pdf")).unwrap();
        assert_eq!(page_count(&kurz), 2);
        let boxes = media_boxes(&kurz);
        assert_eq!(boxes.len(), 2);
        assert_eq!(boxes[0], boxes[1]);
        // Without a back page the file is as before: one page.
        let dh = std::fs::read(out.join("D-H 12.pdf")).unwrap();
        assert_eq!(page_count(&dh), 1);
    }

    #[test]
    fn the_single_file_puts_the_back_page_after_its_front() {
        let (dir, p, map, courses) = back_project();
        let selected = select_courses(&courses, &[]).unwrap();
        let mut pages = Vec::new();
        let path = export_courses_single_file(&p, &map, &courses, &selected, dir.path(), |c| {
            pages.push((c.page, c.course.name.clone()));
        })
        .unwrap()
        .unwrap();
        assert_eq!(pages, [(1, "Kurz".to_string()), (3, "D/H 12".to_string())]);
        let pdf = std::fs::read(&path).unwrap();
        assert_eq!(page_count(&pdf), 3);
    }

    #[test]
    fn the_check_path_draws_the_back_page_too() {
        let (_dir, p, map, courses) = back_project();
        let kurz = &courses.event.courses[0];
        let (pdf, _, report) =
            course_sheet_pdf(&p, &map, &courses, kurz, &LogoCache::new()).unwrap();
        assert_eq!(page_count(&pdf), 2);
        assert!(report.back_page);
        let mut once = report.notes.clone();
        once.dedup();
        assert_eq!(report.notes, once, "no note twice");
        let (_, short) = course_sheet_report(&p, &map, &courses, kurz, &LogoCache::new()).unwrap();
        assert_eq!(short, report);
    }

    #[test]
    fn the_notes_of_the_back_page_join_those_of_the_front() {
        // A page too low for the box at 4 mm, so on the back it covers the credit line.
        let low = BACK_PROJECT
            .replace("[60.0, 70.0]", "[30.0, 70.0]")
            .replace("margin_mm = 8.0", "margin_mm = 4.0");
        let body = format!("[print]\nmin_cell_mm = 4.0\n{low}");
        let (_dir, p, map, mut courses) = crate::sheet::course_sheet::course_project(&body);
        crate::sheet::course_sheet::tests::as_ppen(&mut courses);
        let kurz = &courses.event.courses[0];
        let logos = LogoCache::new();
        let (layout, _) = layout_for(&p.project, courses.row_key(kurz));
        let (_, front) = render_course_sheet(&p, &map, &courses, kurz, layout, &logos).unwrap();
        let covers = SheetNote::DescriptionCoversElement {
            course: "Kurz".into(),
            id: "footer".into(),
        };
        assert!(front.back_page && !front.notes.contains(&covers));
        let (_, report) = course_sheet_report(&p, &map, &courses, kurz, &logos).unwrap();
        assert_eq!(report.notes[..front.notes.len()], front.notes);
        let added = &report.notes[front.notes.len()..];
        assert!(added.contains(&covers), "{added:?}");
        assert!(!added.iter().any(|n| front.notes.contains(n)), "{added:?}");
    }

    #[test]
    fn single_file_without_courses_writes_nothing() {
        let (dir, p, map, mut courses) = crate::sheet::course_sheet::course_project(TWO_PAPERS);
        courses.event.courses.clear();
        let none = export_courses_single_file(&p, &map, &courses, &[], dir.path(), |_| {}).unwrap();
        assert_eq!(none, None);
        assert!(
            !dir.path()
                .join("Lübeck Training - alle Bahnen.pdf")
                .exists()
        );
    }

    #[test]
    fn a_callback_that_stops_ends_the_export_after_its_sheet() {
        let (dir, p, map, courses) = crate::sheet::course_sheet::course_project(TWO_PAPERS);
        let selected = select_courses(&courses, &[]).unwrap();
        let out = dir.path().join("out");
        std::fs::create_dir(&out).unwrap();
        let mut seen = Vec::new();
        export_courses(&p, &map, &courses, &selected, &out, |c| {
            seen.push(c.course.name.clone());
            ControlFlow::Break(())
        })
        .unwrap();
        assert_eq!(seen, ["Kurz"]);
        let names = |dir: &Path| {
            let mut names: Vec<String> = std::fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };
        assert_eq!(names(&out), ["Kurz.pdf"]);
        // The single file is written at the end, so stopping leaves no file and no partial file.
        let single = dir.path().join("single");
        std::fs::create_dir(&single).unwrap();
        let mut pages = 0;
        let none = export_courses_single_file(&p, &map, &courses, &selected, &single, |_| {
            pages += 1;
            if pages == 2 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .unwrap();
        assert_eq!((none, pages), (None, 2));
        assert!(names(&single).is_empty());
        let layouts_out = dir.path().join("layouts");
        std::fs::create_dir(&layouts_out).unwrap();
        let layouts = select_layouts(&p, &[]).unwrap();
        export_layouts(&p, &map, &layouts, &layouts_out, |_| ControlFlow::Break(())).unwrap();
        assert_eq!(names(&layouts_out), ["a4.pdf"]);
    }

    #[test]
    fn single_file_name_differs_from_every_course_file() {
        let (_dir, mut p, _map, mut courses) =
            crate::sheet::course_sheet::course_project(TWO_PAPERS);
        let out = Path::new("/out");
        // An event titled like one of its courses.
        p.project.event.title = "Kurz".into();
        assert_eq!(
            single_file_path(&p, &courses, out),
            out.join("Kurz - alle Bahnen.pdf")
        );
        p.project.event.lang = SheetLang::En;
        assert_eq!(
            single_file_path(&p, &courses, out),
            out.join("Kurz - all courses.pdf")
        );
        // A course that already has the single file's name keeps it; the single file moves aside.
        courses.event.courses[1].name = "kurz - ALL courses".into();
        assert_eq!(
            single_file_path(&p, &courses, out),
            out.join("Kurz - all courses (2).pdf")
        );
        assert_eq!(
            course_pdf_paths(&courses, out)[1],
            out.join("kurz - ALL courses.pdf")
        );
    }

    #[test]
    fn single_file_holds_one_page_at_a_time() {
        let (dir, p, map, courses) = crate::sheet::course_sheet::course_project(TWO_PAPERS);
        let selected = select_courses(&courses, &[]).unwrap();
        live_pages::reset();
        let mut seen = 0;
        export_courses_single_file(&p, &map, &courses, &selected, dir.path(), |_| {
            assert_eq!(live_pages::stats().live, 0);
            seen += 1;
        })
        .unwrap();
        assert_eq!(seen, 2);
        assert_eq!(live_pages::stats().peak_live, 1);
        live_pages::reset();
        export_courses(&p, &map, &courses, &selected, dir.path(), |_| {
            assert_eq!(live_pages::stats().live, 0);
        })
        .unwrap();
        assert_eq!(live_pages::stats().peak_live, 1);
    }

    /// A project over the Lübeck map with `luebeck-parts.ppen`.
    fn parts_project() -> (tempfile::TempDir, LoadedProject, MapDocument, LoadedCourses) {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = tempfile::tempdir().unwrap();
        let copy = |from: &str, to: &str| {
            std::fs::copy(manifest.join(from), dir.path().join(to)).unwrap();
        };
        copy("../../tests/fixtures/maps/luebeck.omap", "m.omap");
        copy("tests/fixtures/courses/luebeck-parts.ppen", "c.ppen");
        let path = dir.path().join(crate::project::FILE_NAME);
        let text = "format = 1\n[event]\ntitle = \"T\"\nlang = \"en\"\n[sources]\nmap = \"m.omap\"\n\
                    courses = \"c.ppen\"\n[map]\nkind = \"sprint\"\n[[layouts]]\nid = \"a4\"\n";
        std::fs::write(&path, text).unwrap();
        let p = crate::project::load(&path).unwrap();
        let map = crate::omap::read::read_map_file(&p.map_path()).unwrap();
        let courses = crate::courses::load_courses(&p, &map).unwrap().unwrap();
        (dir, p, map, courses)
    }

    #[test]
    fn a_pair_holds_one_page_at_a_time_and_measures_each_side_once() {
        let (dir, p, map, courses) = parts_project();
        let selected = select_courses(&courses, &["Wende".to_string()]).unwrap();
        // Two pages to choose the orientation, two to draw.
        let built_once = |drawn: usize| {
            let stats = live_pages::stats();
            assert_eq!((stats.live, stats.peak_live), (0, 1));
            assert_eq!(stats.built, drawn);
        };
        live_pages::reset();
        export_courses(&p, &map, &courses, &selected, dir.path(), |_| {}).unwrap();
        built_once(4);
        live_pages::reset();
        export_courses_single_file(&p, &map, &courses, &selected, dir.path(), |_| {}).unwrap();
        built_once(4);
        live_pages::reset();
        let logos = LogoCache::new();
        let reports = course_sheet_reports(&p, &map, &courses, &selected, &logos);
        assert!(reports.map(|(_, r)| r).all(|r| r.is_ok()));
        built_once(4);
        // A course without a partner is drawn and nothing else.
        let selected = select_courses(&courses, &["Wechsel".to_string()]).unwrap();
        live_pages::reset();
        export_courses(&p, &map, &courses, &selected, dir.path(), |_| {}).unwrap();
        built_once(2);
    }

    #[test]
    fn no_course_file_exports_layouts_as_before() {
        // The minimal project has no course file: the layouts export as in M2, byte for byte as `sheet_pdf`.
        let p = minimal();
        let map = crate::omap::read::read_map_file(&p.map_path()).unwrap();
        assert!(crate::courses::load_courses(&p, &map).unwrap().is_none());
        let dir = tempfile::tempdir().unwrap();
        let layouts = select_layouts(&p, &[]).unwrap();
        export_layouts(&p, &map, &layouts, dir.path(), |_| {}).unwrap();
        let logos = LogoCache::new();
        for layout in &layouts {
            let written = std::fs::read(pdf_path(dir.path(), layout)).unwrap();
            let (pdf, report) = sheet_pdf(&p, &map, layout, &logos).unwrap();
            assert!(written == pdf, "{}", layout.id);
            assert!(
                !report
                    .notes
                    .iter()
                    .any(|n| matches!(n, crate::sheet::SheetNote::NoDescriptionBox { .. }))
            );
        }
    }

    #[test]
    fn write_error_names_the_layout() {
        let p = minimal();
        let map = crate::omap::read::read_map_file(&p.map_path()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope");
        let layouts = select_layouts(&p, &[]).unwrap();
        let err = export_layouts(&p, &map, &layouts, &missing, |_| {}).unwrap_err();
        assert!(
            matches!(&err, ExportError::Write { layout, .. } if layout == "a4"),
            "{err}"
        );
        assert!(!missing.exists(), "the output folder is not created");
    }
}
