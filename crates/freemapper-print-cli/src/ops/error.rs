// SPDX-License-Identifier: AGPL-3.0-or-later

//! Why an op stopped, as values. The caller words them (`op_error` in `errors.rs`); the variants carry what the
//! message names. Where the cause is an error of the library or the operating system, it stays the `source`, so
//! that a chain of messages names it once.

use std::path::PathBuf;

use freemapper_print::export::ExportError;
use freemapper_print::output::OutputError;

/// Why an op stopped. Nothing was written unless the variant says otherwise. Payloads that would make every result
/// large are boxed; the assertion below the type keeps it so.
#[derive(Debug)]
pub enum OpError {
    /// The project file could not be read or checked.
    LoadProject {
        path: PathBuf,
        source: anyhow::Error,
    },
    /// A layout hides the base part of a sprint map (ADR 0044).
    BasePartHidden {
        path: PathBuf,
        file: String,
        field: String,
    },
    /// A key about the parts of a course has a wrong value or stands on the wrong row of the project file.
    PartRow {
        path: PathBuf,
        file: String,
        field: String,
        problem: Box<freemapper_print::project::PartRowProblem>,
    },
    /// The map file could not be read.
    ReadMap {
        path: PathBuf,
        source: anyhow::Error,
    },
    /// The template map with the paper frames could not be read.
    ReadFrames {
        path: PathBuf,
        source: anyhow::Error,
    },
    /// The course file could not be read or fitted to the map.
    Courses(anyhow::Error),
    /// A `--view` that does not parse (usage).
    BadView {
        text: String,
        error: freemapper_print::omap::ViewError,
    },
    /// A layout id the project does not have (usage).
    UnknownLayout { id: String, known: Vec<String> },
    /// A course name the course file does not have (usage).
    UnknownCourse { name: String, known: Vec<String> },
    /// The key of a sheet that the project does not print (any more); `name` is the name it would have.
    NoSheet { name: String },
    /// The courses and variants of the command line do not go together, or name a code the course lacks (usage).
    Selection(Box<freemapper_print::variations::SelectionError>),
    /// The selection names a course with forks or loops of which no variation is chosen (usage). `first_codes`
    /// are its first codes, at most [`freemapper_print::variations::FIRST_CODES`].
    NothingChosen {
        course: String,
        count: u64,
        first_codes: Vec<String>,
    },
    /// A command that draws a course's sheet was given the name of a course with forks or loops, which has no
    /// sheet of its own; one of its variations has (usage). `first_codes` are its first codes, at most
    /// [`freemapper_print::variations::FIRST_CODES`]; `taken` are the names of those variations that mean another course.
    NeedsVariation {
        course: String,
        first_codes: Vec<String>,
        taken: Vec<String>,
    },
    /// A command that draws one sheet was given the name of a course that prints in parts (usage). `parts` are the
    /// names of all its parts, `taken` those that mean something else when a command is given them.
    NeedsPart {
        course: String,
        parts: Vec<String>,
        taken: Vec<String>,
    },
    /// `set_variations` was given the part `name` of `course` (usage).
    VariationsOfPart { name: String, course: String },
    /// `set_variations` was given codes that cannot be written for the course: a course without forks or loops, one
    /// the reader refused, a code the course lacks, an empty code or too many (usage).
    SetVariations(Box<freemapper_print::variations::SelectionError>),
    /// The project file chooses variations that cannot print (an unknown code, too many, a name taken); nothing
    /// was exported. The notes say which.
    VariationChoice(Vec<freemapper_print::variations::VariationNote>),
    /// `export` was asked for courses or the single file, but the project names no course file (usage).
    ExportNeedsCourseFile,
    /// The output folder given does not exist.
    OutDirMissing { path: PathBuf },
    /// A folder could not be created.
    CreateFolder {
        path: PathBuf,
        source: anyhow::Error,
    },
    /// A write was refused or failed: a full disk, a link out of the project folder (ADR 0041), an error of the
    /// operating system.
    Output(OutputError),
    /// A sheet could not be drawn or written. Sheets before it are written already.
    Export(ExportError),
    /// The caller stopped the export between two sheets. `written` are the PDFs written before; a single file is
    /// not written, and no partial file is left.
    ExportStopped { written: Vec<PathBuf> },
    /// `masks` needs a course file for this, and the project names none (usage).
    MasksNeedCourseFile,
    /// The mask could not be built from what was given; `course` is empty for a corridor without one (usage).
    Build {
        error: Box<freemapper_print::mask_build::BuildError>,
        course: String,
    },
    /// A `--radius-for` item that is not `CODE=MM` (usage).
    RadiusFor { text: String },
    /// The map file has no scale, so print mm cannot become map mm.
    MasksMapScale,
    /// The mask id given is empty, too long or has control characters (usage).
    MaskId,
    /// The mask id is taken (usage).
    MaskIdTaken { id: String },
    /// The course's assignment names another mask already (usage).
    CourseHasMask {
        course: String,
        part: Option<u32>,
        mask: String,
    },
    /// The assignment of the part says `no_mask = true` (usage).
    PartWithoutMask { course: String, part: u32 },
    /// The assignment of the course is written inline and cannot be changed by the program (usage). `new`: the
    /// course has no assignment yet, but the others are inline.
    AssignmentInline {
        course: String,
        part: Option<u32>,
        mask: String,
        new: bool,
    },
    /// The editor's local server could not start or stopped with an error.
    Serve { source: anyhow::Error },
    /// A file could not be written.
    WriteFile {
        path: PathBuf,
        source: anyhow::Error,
    },
    /// The project file with the new mask no longer loads; it has been put back as it was.
    LoadChangedMask {
        path: PathBuf,
        source: anyhow::Error,
    },
    /// The layouts print at different scales, so a corridor without a course has no one width (usage).
    MasksScales { scales: Vec<u32> },
    /// `numbers accept` needs a course file, and the project names none (usage).
    NumbersNeedCourseFile,
    /// The course does not visit the control; `known` are its control codes, each once, in course order (usage).
    UnknownControl {
        course: String,
        control: String,
        known: Vec<String>,
    },
    /// The project file has a correction for the control in this scope already (usage).
    NumbersExists {
        control: String,
        scope: super::numbers::Scope,
    },
    /// The direction is not a finite number or the gap lies outside (0, `MAX_NUMBER_GAP_MM`] (usage).
    NumbersValue,
    /// The number of the control has no conflict on the course's sheet, so `check` proposes nothing (usage).
    NumbersNoProposal { control: String, course: String },
    /// The proposal for a control number has a conflict on other sheets of the layout (usage).
    NumbersLayoutConflict(Box<super::numbers::LayoutConflict>),
    /// The correction could not be appended; a file that no longer loads has been put back as it was.
    AppendCorrection {
        path: PathBuf,
        source: Box<freemapper_print::project::ProjectError>,
    },
    /// `descriptions` needs a course file, and the project names none (usage).
    DescriptionsNeedCourseFile,
    /// The `--cell-mm` is not a number from 4 to 10 (usage).
    DescriptionCellValue,
    /// The `--columns` is not a number from 1 to 4 (usage).
    DescriptionColumnsValue,
    /// `descriptions accept` took nothing for the course; the file is unchanged.
    DescriptionNotAccepted {
        course: String,
        part: Option<u32>,
        reason: super::descriptions::Refusal,
    },
    /// The title has control or format characters (usage).
    TitleControl,
    /// The map kind is not given, not in the map's `freemapper.toml` and cannot be inferred.
    KindUnknown,
    /// The project file exists already; nothing was overwritten.
    ProjectExists { path: PathBuf },
    /// The course file could not be found or read.
    ReadCourses {
        path: PathBuf,
        source: anyhow::Error,
    },
    /// `assign_mask` needs a course file, and the project names none (usage).
    AssignNeedsCourseFile,
    /// `init --update` names a course file other than the project's `[sources] courses` (usage).
    UpdateCoursesDiffer { given: PathBuf, project: PathBuf },
    /// `init --update` is given a course file, and the one the project names is missing (usage).
    UpdateCourseFileMissing { given: PathBuf, project: PathBuf },
    /// A table `init --update` was to add exists now: the project file changed while it was being updated.
    /// Nothing was overwritten.
    UpdateChangedMeanwhile { path: PathBuf },
    /// `init --update` failed after it wrote part of its additions. The file loads; `cause` is what stopped it.
    UpdateStopped {
        path: PathBuf,
        sources: bool,
        layouts: usize,
        assignments: usize,
        cause: Box<OpError>,
    },
    /// `init --update` has no course file: the project names none and none was given (usage).
    UpdateNeedsCourseFile,
    /// A mask id that is neither a `[[masks]]` entry nor a white-out of the course file; `known` are the ids there
    /// are (usage).
    UnknownMask { id: String, known: Vec<String> },
    /// The layout, the elements or the assignment to change are not written as tables of their own, so the program
    /// cannot change them.
    NotEditable {
        path: PathBuf,
        target: freemapper_print::project::EditTarget,
    },
    /// A change of a layout, element or assignment was refused, or the changed file did not read back and was put
    /// back as it was.
    EditProject {
        path: PathBuf,
        source: Box<freemapper_print::project::ProjectError>,
    },
}

/// The most bytes [`OpError`], and an error that holds one, may take. Clippy refuses an error of 128 bytes
/// (`result_large_err`). A `PathBuf` has 24 bytes on macOS and Linux and 32 on Windows, and at most three fit in 88, so
/// what stays within 88 here stays within 112 there.
#[cfg(not(windows))]
pub(crate) const MAX_ERROR_BYTES: usize = 88;
#[cfg(windows)]
pub(crate) const MAX_ERROR_BYTES: usize = 112;
const _: () = assert!(size_of::<OpError>() <= MAX_ERROR_BYTES);
