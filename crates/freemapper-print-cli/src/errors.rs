// SPDX-License-Identifier: AGPL-3.0-or-later

//! Errors of the library and of `ops` in words.

use std::path::Path;

use anyhow::anyhow;
use fluent_bundle::FluentArgs;
use freemapper_print::courses::StopName;
use freemapper_print::export::ExportError;
use freemapper_print::mask_build::BuildError;
use freemapper_print::output::OutputError;
use freemapper_print::{mask_build, output, project};

use crate::notes::variation_note_line;
use crate::text::Texts;
use crate::words::{
    code_list, course_option, join_and, printable, quoted_list, scope_text, shape_text,
    short_decimal, stops_phrase, stops_with_codes, variation_count,
};
use crate::{import_text, ops};

/// A wrong command line found after clap parsed it, such as an unknown layout id: exit code 2.
#[derive(Debug)]
pub(crate) struct UsageError(pub(crate) String);

impl std::fmt::Display for UsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UsageError {}

/// `source`, with the text of a refusal of the OCAD reader in the program language where it is known (core words
/// them in English only).
pub(crate) fn localized_read_error(texts: &Texts, source: anyhow::Error) -> anyhow::Error {
    match source
        .downcast_ref::<freemapper_print::omap::OmapError>()
        .and_then(|e| import_text::read_error_text(texts, e))
    {
        Some(text) => anyhow!(text),
        None => source,
    }
}

/// The message for an op that stopped. A wrong command line, such as an unknown course, is a [`UsageError`]
/// (exit code 2).
pub(crate) fn op_error(texts: &Texts, err: ops::OpError) -> anyhow::Error {
    use ops::OpError as E;
    match err {
        E::LoadProject { path, source } => source.context(texts.get(
            "error-load-project",
            Some(&args!("path" => path.display().to_string())),
        )),
        // A rule of this program rather than a typo, so it is said in the user's language (ADR 0044).
        E::BasePartHidden { path, file, field } => anyhow!(texts.get(
            "error-base-part-hidden",
            Some(&args!("path" => file, "field" => field)),
        ))
        .context(texts.get(
            "error-load-project",
            Some(&args!("path" => path.display().to_string())),
        )),
        // As above: which row a key about parts belongs on is a rule of this program.
        E::PartRow {
            path,
            file,
            field,
            problem,
        } => anyhow!(part_row_error(texts, file, field, &problem)).context(texts.get(
            "error-load-project",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::ReadMap { path, source } => localized_read_error(texts, source).context(texts.get(
            "error-read-map",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::ReadFrames { path, source } => source.context(texts.get(
            "error-read-frames",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::Courses(source) => source.context(texts.plain("error-courses")),
        E::BadView { text, error } => {
            use freemapper_print::omap::ViewError;
            let (key, part) = match error {
                ViewError::UnknownName(part) => ("error-bad-view-name", part),
                ViewError::EmptyList(part) => ("error-bad-view-empty", part),
                ViewError::BadCode(part) => ("error-bad-view-code", part),
            };
            UsageError(texts.get(
                key,
                Some(&args!("part" => printable(&part), "view" => printable(&text))),
            ))
            .into()
        }
        E::UnknownLayout { id, known } => {
            let known: Vec<String> = known.iter().map(|id| printable(id)).collect();
            UsageError(texts.get(
                "error-unknown-layout",
                Some(&args!("id" => printable(&id), "known" => known.join(", "))),
            ))
            .into()
        }
        E::UnknownCourse { name, known } => UsageError(texts.get(
            "error-unknown-course",
            Some(&args!("name" => printable(&name), "known" => quoted_list(texts, &known))),
        ))
        .into(),
        E::NoSheet { name } => {
            UsageError(texts.get("edit-no-sheet", Some(&args!("name" => printable(&name))))).into()
        }
        E::Selection(err) => UsageError(selection_error(texts, &err)).into(),
        E::NeedsVariation {
            course,
            first_codes,
            taken,
        } => UsageError(needs_variation_error(texts, &course, &first_codes, &taken)).into(),
        E::NeedsPart {
            course,
            parts,
            taken,
        } => UsageError(needs_part_error(texts, &course, &parts, &taken)).into(),
        E::VariationsOfPart { name, course } => UsageError(texts.get(
            "error-variations-of-part",
            Some(&args!("name" => printable(&name), "course" => printable(&course))),
        ))
        .into(),
        E::SetVariations(err) => UsageError(set_variations_error(texts, &err)).into(),
        E::NothingChosen {
            course,
            count,
            first_codes,
        } => {
            let (count, saturated) = variation_count(count);
            let option = course_option(texts, &course);
            UsageError(texts.get(
                "error-nothing-chosen",
                Some(&args!(
                    "option" => option.text,
                    "hint" => option.hint,
                    "course" => printable(&course),
                    "count" => count,
                    "saturated" => saturated,
                    "codes" => code_list(&first_codes),
                )),
            ))
            .into()
        }
        E::VariationChoice(notes) => {
            // The error line says "Error:" once; the notes, which start with it too, follow without it.
            let prefix = texts.get("error-line", Some(&args!("message" => "")));
            let lines: Vec<String> = notes
                .iter()
                .map(|n| {
                    let line = variation_note_line(texts, n);
                    match line.strip_prefix(prefix.as_str()) {
                        Some(rest) => rest.to_string(),
                        None => line,
                    }
                })
                .collect();
            anyhow!(texts.get(
                "error-variation-choice",
                Some(&args!("notes" => lines.join(" "))),
            ))
        }
        E::ExportNeedsCourseFile => UsageError(texts.plain("error-no-course-file")).into(),
        E::OutDirMissing { path } => anyhow!(texts.get(
            "error-out-dir-missing",
            Some(&args!("path" => path.display().to_string()))
        )),
        E::CreateFolder { path, source } => source.context(texts.get(
            "error-create-folder",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::Output(err) => output_error(texts, &err),
        E::Export(err) => export_error(texts, &err),
        E::ExportStopped { written } => anyhow!(texts.get(
            "error-export-stopped",
            Some(&args!("count" => written.len())),
        )),
        E::MasksNeedCourseFile => UsageError(texts.plain("error-masks-no-course-file")).into(),
        E::Build { error, course } => build_error(texts, error, &course),
        E::RadiusFor { text } => UsageError(texts.get(
            "error-masks-radius-for",
            Some(&args!("text" => printable(&text))),
        ))
        .into(),
        E::MasksMapScale => anyhow!(texts.plain("error-masks-map-scale")),
        E::MaskId => UsageError(texts.get(
            "error-masks-id",
            Some(&args!("max" => freemapper_print::mask::MAX_ID_CHARS.to_string())),
        ))
        .into(),
        E::MaskIdTaken { id } => {
            UsageError(texts.get("error-masks-id-taken", Some(&args!("id" => printable(&id)))))
                .into()
        }
        E::CourseHasMask { course, part, mask } => UsageError(texts.get(
            "error-masks-course-has-mask",
            Some(&args!(
                "course" => printable(&course),
                "part" => part.unwrap_or(0),
                "mask" => printable(&mask),
            )),
        ))
        .into(),
        E::PartWithoutMask { course, part } => UsageError(texts.get(
            "error-masks-part-no-mask",
            Some(&args!("course" => printable(&course), "part" => part)),
        ))
        .into(),
        E::AssignmentInline {
            course,
            part,
            mask,
            new,
        } => UsageError(texts.get(
            if new {
                "error-masks-assignments-inline"
            } else {
                "error-masks-assignment-inline"
            },
            Some(&args!(
                "course" => printable(&course),
                "part" => part.unwrap_or(0),
                "id" => printable(&mask),
            )),
        ))
        .into(),
        E::Serve { source } => source.context(texts.plain("error-serve")),
        E::WriteFile { path, source } => source.context(texts.get(
            "error-write-file",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::LoadChangedMask { path, source } => source.context(texts.get(
            "error-load-changed-mask",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::MasksScales { scales } => {
            let scales: Vec<String> = scales.iter().map(|s| format!("1:{s}")).collect();
            UsageError(texts.get(
                "error-masks-scales",
                Some(&args!("scales" => join_and(texts, scales))),
            ))
            .into()
        }
        E::NumbersNeedCourseFile => UsageError(texts.plain("error-numbers-no-course-file")).into(),
        E::UnknownControl {
            course,
            control,
            known,
        } => {
            let known: Vec<String> = known.iter().map(|c| printable(c)).collect();
            UsageError(texts.get(
                "error-unknown-control",
                Some(&args!(
                    "course" => printable(&course),
                    "control" => printable(&control),
                    "known" => known.join(", "),
                )),
            ))
            .into()
        }
        E::NumbersExists { control, scope } => UsageError(texts.get(
            "error-numbers-exists",
            Some(&args!(
                "control" => printable(&control),
                "scope" => scope_text(texts, &scope),
            )),
        ))
        .into(),
        E::NumbersValue => UsageError(texts.get(
            "error-numbers-value",
            Some(&args!("max" => project::MAX_NUMBER_GAP_MM.to_string())),
        ))
        .into(),
        E::NumbersNoProposal { control, course } => UsageError(texts.get(
            "error-numbers-no-proposal",
            Some(&args!("control" => printable(&control), "course" => printable(&course))),
        ))
        .into(),
        E::NumbersLayoutConflict {
            control,
            layout,
            courses,
            course,
            direction,
            gap_mm,
        } => UsageError(texts.get(
            "error-numbers-layout-conflict",
            Some(&args!(
                "control" => printable(&control),
                "layout" => printable(&layout),
                "courses" => quoted_list(texts, &courses),
                "course" => printable(&course),
                "direction" => short_decimal(texts, direction, 1),
                "gap" => short_decimal(texts, gap_mm, 2),
            )),
        ))
        .into(),
        E::DescriptionsNeedCourseFile => {
            UsageError(texts.plain("error-descriptions-no-course-file")).into()
        }
        E::DescriptionCellValue => UsageError(texts.get(
            "error-descriptions-cell",
            Some(&args!(
                "min" => project::MIN_DESCRIPTION_CELL_MM.to_string(),
                "max" => project::MAX_DESCRIPTION_CELL_MM.to_string(),
            )),
        ))
        .into(),
        E::DescriptionColumnsValue => UsageError(texts.get(
            "error-descriptions-columns",
            Some(&args!("max" => project::MAX_DESCRIPTION_COLUMNS.to_string())),
        ))
        .into(),
        // A usage error like `numbers accept` without a proposal: the course has nothing to accept (ADR 0081).
        E::DescriptionNotAccepted {
            course,
            part,
            reason,
        } => {
            use ops::descriptions::Refusal;
            UsageError(texts.get(
                match reason {
                    Refusal::NoRow => "error-descriptions-no-row",
                    Refusal::Fixed => "error-descriptions-fixed",
                    Refusal::NoSpot => "error-descriptions-no-spot",
                },
                Some(&args!("course" => printable(&course), "part" => part.unwrap_or(0))),
            ))
            .into()
        }
        E::TitleControl => UsageError(texts.plain("error-title-control")).into(),
        E::KindUnknown => anyhow!(texts.plain("error-kind-unknown")),
        E::ProjectExists { path } => anyhow!(texts.get(
            "error-project-exists",
            Some(&args!("path" => path.display().to_string()))
        )),
        E::ReadCourses { path, source } => source.context(texts.get(
            "error-read-courses",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::AssignNeedsCourseFile => UsageError(texts.plain("error-assign-no-course-file")).into(),
        E::UpdateCoursesDiffer { given, project } => UsageError(texts.get(
            "error-update-courses-differ",
            Some(&args!(
                "given" => given.display().to_string(),
                "project" => project.display().to_string()
            )),
        ))
        .into(),
        E::UpdateCourseFileMissing { given, project } => UsageError(texts.get(
            "error-update-course-file-missing",
            Some(&args!(
                "given" => given.display().to_string(),
                "project" => project.display().to_string()
            )),
        ))
        .into(),
        E::UpdateChangedMeanwhile { path } => anyhow!(texts.get(
            "error-update-changed-meanwhile",
            Some(&args!("path" => path.display().to_string()))
        )),
        E::UpdateStopped {
            path,
            sources,
            layouts,
            assignments,
            cause,
        } => anyhow!(texts.get(
            "error-update-stopped",
            Some(&args!(
                "path" => path.display().to_string(),
                "sources" => if sources { "yes" } else { "no" },
                "layouts" => layouts,
                "assignments" => assignments,
                "cause" => format!("{:#}", op_error(texts, *cause)),
            )),
        )),
        E::UpdateNeedsCourseFile => UsageError(texts.plain("error-update-no-course-file")).into(),
        E::UnknownMask { id, known } => UsageError(if known.is_empty() {
            texts.get(
                "error-unknown-mask-none",
                Some(&args!("id" => printable(&id))),
            )
        } else {
            texts.get(
                "error-unknown-mask",
                Some(&args!("id" => printable(&id), "known" => quoted_list(texts, &known))),
            )
        })
        .into(),
        E::NotEditable { path, target } => {
            use project::EditTarget as T;
            let (id, name, part) = match &target {
                T::Layout(id) => ("error-not-editable-layout", id.as_str(), None),
                T::LayoutElements(id) => ("error-not-editable-elements", id.as_str(), None),
                T::SharedElements => ("error-not-editable-shared", "", None),
                T::SourcesCourses => ("error-not-editable-sources", "", None),
                T::Assignment { course, part } => {
                    ("error-not-editable-assignment", course.as_str(), *part)
                }
                T::DescriptionPlacement { course, part } => (
                    "error-not-editable-description-placement",
                    course.as_str(),
                    *part,
                ),
            };
            anyhow!(texts.get(
                id,
                Some(&args!(
                    "path" => path.display().to_string(),
                    "name" => printable(name),
                    "part" => part.unwrap_or(0),
                )),
            ))
        }
        E::EditProject { path, source } => anyhow::Error::new(source).context(texts.get(
            "error-edit-project",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::AppendCorrection { path, source } => {
            // A file that no longer loads has been put back as it was.
            let lead_in = match source {
                project::ProjectError::Write { .. } => "error-write-file",
                _ => "error-load-changed-project",
            };
            anyhow::Error::new(source)
                .context(texts.get(lead_in, Some(&args!("path" => path.display().to_string()))))
        }
    }
}

/// The message for a mask that could not be built: a usage error (exit 2).
pub(crate) fn build_error(texts: &Texts, err: BuildError, course: &str) -> anyhow::Error {
    let point = |p: [f64; 2]| {
        args!(
            "x" => short_decimal(texts, p[0], 3),
            "y" => short_decimal(texts, p[1], 3),
        )
    };
    let (id, a) = match err {
        BuildError::SizeOutOfRange { value } => (
            "error-masks-size",
            args!(
                "value" => if value.is_finite() { short_decimal(texts, value, 3) } else { value.to_string() },
                "min" => short_decimal(texts, mask_build::MIN_SIZE_MM, 1),
                "max" => short_decimal(texts, mask_build::MAX_SIZE_MM, 1),
            ),
        ),
        BuildError::WindowsTooClose {
            first,
            second,
            distance_mm,
            gap_mm,
            max_gap_mm,
        } => {
            // What to leave out: the start or the finish by its option, a control by the selection.
            let leave = match (&first, &second) {
                (StopName::Start(_), StopName::Finish(_)) => "start-finish",
                (StopName::Start(_), _) => "start",
                (_, StopName::Finish(_)) => "finish",
                _ => "controls",
            };
            (
                "error-masks-windows-too-close",
                args!(
                    "stops" => stops_phrase(texts, &[first, second], false),
                    "distance" => short_decimal(texts, distance_mm, 2),
                    "gap" => short_decimal(texts, gap_mm, 2),
                    "min" => short_decimal(texts, mask_build::MIN_WINDOW_RADIUS_MM, 1),
                    "leave" => leave,
                    "max_gap" => max_gap_mm.map_or_else(|| "none".to_string(), |g| short_decimal(texts, g, 1)),
                ),
            )
        }
        BuildError::BadSelection { text } => {
            ("error-masks-selection", args!("text" => printable(&text)))
        }
        BuildError::UnknownControl { code, known } => (
            "error-unknown-control",
            args!(
                "course" => printable(course),
                "control" => printable(&code),
                "known" => stops_with_codes(texts, &known),
            ),
        ),
        BuildError::RangeOutOfCourse { from, to, count } => (
            "error-masks-range",
            args!(
                "course" => printable(course),
                "from" => from.to_string(),
                "to" => to.to_string(),
                "count" => count,
            ),
        ),
        BuildError::RadiusForUnselected { code } => (
            "error-masks-radius-unselected",
            args!("control" => printable(&code)),
        ),
        BuildError::NoControls => (
            "error-masks-no-controls",
            args!("course" => printable(course)),
        ),
        BuildError::NoPosition { code } => (
            "error-masks-no-position",
            args!("control" => printable(&code)),
        ),
        BuildError::TooManyPoints => (
            "error-masks-too-many-points",
            args!("max" => freemapper_print::mask::MAX_TOTAL_POINTS.to_string()),
        ),
        BuildError::BadPoints { text } => ("error-masks-points", args!("text" => printable(&text))),
        BuildError::TooFewPoints => ("error-masks-too-few-points", FluentArgs::new()),
        BuildError::TooManyCorridorPoints => (
            "error-masks-too-many-corridor-points",
            args!("max" => mask_build::MAX_CORRIDOR_POINTS.to_string()),
        ),
        BuildError::PointOutOfReach { at } => ("error-masks-point-out-of-reach", point(at)),
        BuildError::SharpTurn { at } => ("error-masks-sharp-turn", point(at)),
        BuildError::SelfIntersecting { near } => ("error-masks-self-intersecting", point(near)),
        BuildError::Invalid(problem) => (
            "error-masks-invalid",
            args!("problem" => problem.to_string()),
        ),
    };
    UsageError(texts.get(id, Some(&a))).into()
}

/// The message for a full disk, translated whole. `available` is `None` when the volume did not
/// say how much is free.
pub(crate) fn disk_full_message(
    texts: &Texts,
    needed: u64,
    available: Option<u64>,
    path: &Path,
) -> String {
    const MB: u64 = 1024 * 1024;
    let mut a = args!(
        "path" => path.display().to_string(),
        "needed" => needed.div_ceil(MB).to_string(),
    );
    match available {
        Some(free) => {
            a.set("available", (free / MB).to_string());
            texts.get("error-disk-full", Some(&a))
        }
        None => texts.get("error-disk-full-unknown", Some(&a)),
    }
}

/// A write error with a translated lead-in; a full disk and a write refused because a link leads
/// out of the project folder are translated whole.
pub(crate) fn output_error(texts: &Texts, err: &OutputError) -> anyhow::Error {
    match err {
        OutputError::DiskFull {
            needed,
            available,
            path,
        } => anyhow!(disk_full_message(texts, *needed, *available, path)),
        OutputError::Io { path, source } if output::is_outside_project(source) => {
            anyhow!(texts.get(
                "error-outside-project",
                Some(&args!("path" => path.display().to_string()))
            ))
        }
        OutputError::Io { path, source } => chain(source).context(texts.get(
            "error-write-file",
            Some(&args!("path" => path.display().to_string())),
        )),
    }
}

/// An export error with a translated lead-in; a full disk is translated whole.
pub(crate) fn export_error(texts: &Texts, err: &ExportError) -> anyhow::Error {
    let sheet =
        |layout: &str| texts.get("error-sheet", Some(&args!("layout" => printable(layout))));
    match err {
        ExportError::Sheet { layout, error } => chain(error).context(sheet(layout)),
        ExportError::Pdf { layout, error } => chain(error).context(sheet(layout)),
        ExportError::Write { error, .. } => output_error(texts, error),
        ExportError::CourseSheet { course, error } => chain(error).context(texts.get(
            "error-course-sheet",
            Some(&args!("course" => printable(course))),
        )),
        ExportError::CoursePdf { course, error } => chain(error).context(texts.get(
            "error-course-sheet",
            Some(&args!("course" => printable(course))),
        )),
        ExportError::CourseWrite { error, .. } => output_error(texts, error),
    }
}

/// Why the reader cannot walk the forks and loops of a course, in the user's language. The core error is
/// `#[non_exhaustive]`: a case added there later shows its English text until it gets one here.
pub(crate) fn variation_error_text(
    texts: &Texts,
    error: &freemapper_print::course::VariationError,
) -> String {
    use freemapper_print::course::VariationError as V;
    match error {
        V::UnknownKind { value, .. } => texts.get(
            "note-variation-reason-unknown-kind",
            Some(&args!("value" => printable(value))),
        ),
        V::MissingEnd { .. } => texts.plain("note-variation-reason-missing-end"),
        V::MissingBranches { .. } => texts.plain("note-variation-reason-missing-branches"),
        V::BranchesWithoutVariation { .. } => {
            texts.plain("note-variation-reason-branches-without-variation")
        }
        V::Undefined { .. } => texts.plain("note-variation-reason-undefined"),
        V::Mismatch { .. } => texts.plain("note-variation-reason-mismatch"),
        V::Unreachable { .. } => texts.plain("note-variation-reason-unreachable"),
        V::UsedTwice { .. } => texts.plain("note-variation-reason-used-twice"),
        V::TooManyBranches => texts.get(
            "note-variation-reason-too-many-branches",
            Some(&args!("max" => freemapper_print::course::MAX_BRANCH_LETTERS)),
        ),
        V::TooDeep => texts.get(
            "note-variation-reason-too-deep",
            Some(&args!("max" => freemapper_print::course::MAX_SPLIT_DEPTH)),
        ),
        V::Unverified { shape } => texts.get(
            "note-variation-reason-unverified",
            Some(&args!("shape" => shape_text(texts, *shape))),
        ),
        V::Score => texts.plain("note-variation-reason-score"),
        V::Control { .. } => texts.plain("note-variation-reason-control"),
        V::TooManyStops => texts.get(
            "note-variation-reason-too-many-stops",
            Some(&args!("max" => freemapper_print::course::model::MAX_STOPS_PER_COURSE)),
        ),
        V::TooLarge => texts.plain("note-variation-reason-too-large"),
        other => other.to_string(),
    }
}

/// The message for a selection of courses and variants that cannot be used.
pub(crate) fn selection_error(
    texts: &Texts,
    error: &freemapper_print::variations::SelectionError,
) -> String {
    use freemapper_print::variations::SelectionError as S;
    match error {
        S::VariantNeedsOneCourse => texts.plain("error-variant-needs-one-course"),
        S::EmptyCode => texts.plain("error-variant-empty"),
        S::VariantOnPlainCourse { course } => texts.get(
            "error-variant-plain-course",
            Some(&args!("course" => printable(course))),
        ),
        S::VariantOnRefusedCourse { course } => texts.get(
            "error-variant-refused-course",
            Some(&args!("course" => printable(course))),
        ),
        S::UnknownVariant {
            course,
            code,
            valid,
        } => texts.get(
            "error-variant-unknown",
            Some(&args!(
                "course" => printable(course),
                "code" => printable(code),
                "valid" => code_list(valid),
            )),
        ),
        S::PartAsVariant { code, name, .. } => {
            let option = course_option(texts, name);
            texts.get(
                "error-variant-part",
                Some(&args!(
                    "code" => printable(code),
                    "name" => printable(name),
                    "option" => option.text,
                    "hint" => option.hint,
                )),
            )
        }
        S::VariantOnSheet { name, course } => {
            let sheet = course_option(texts, name);
            let mut message = texts.get(
                "error-variant-sheet",
                Some(&args!(
                    "name" => printable(name),
                    "option" => sheet.text,
                    "hint" => sheet.hint,
                )),
            );
            if let Some(course) = course {
                let option = course_option(texts, course);
                let args = args!(
                    "course" => printable(course),
                    "option" => option.text,
                    "hint" => option.hint,
                );
                message.push(' ');
                message.push_str(&texts.get("error-variant-sheet-course", Some(&args)));
            }
            message
        }
        S::TooManyVariants { course, given, max } => texts.get(
            "error-variant-too-many",
            Some(&args!("course" => printable(course), "count" => *given, "max" => *max)),
        ),
    }
}

/// `names` in quotes, as "A", "B" and "C".
fn quoted_and(texts: &Texts, names: &[String]) -> String {
    let quoted = names
        .iter()
        .map(|n| quoted_list(texts, std::slice::from_ref(n)));
    join_and(texts, quoted.collect())
}

/// The request to name one variation of a course, and which of the names mean something else.
fn needs_variation_error(
    texts: &Texts,
    course: &str,
    first_codes: &[String],
    taken: &[String],
) -> String {
    let name = |code: &String| freemapper_print::course::variation_name(course, code);
    let example = first_codes.iter().map(name).find(|n| !taken.contains(n));
    let mut message = texts.get(
        "error-needs-variation",
        Some(&args!(
            "course" => printable(course),
            "given" => if example.is_some() { "yes" } else { "no" },
            "name" => printable(&example.unwrap_or_default()),
            "codes" => code_list(first_codes),
        )),
    );
    if !taken.is_empty() {
        let args = args!("names" => quoted_and(texts, taken), "count" => taken.len());
        message.push(' ');
        message.push_str(&texts.get("error-needs-variation-taken", Some(&args)));
    }
    message
}

/// The request to name one part of a course, and which of the names mean something else.
fn needs_part_error(texts: &Texts, course: &str, parts: &[String], taken: &[String]) -> String {
    let names = |names: &[String]| quoted_and(texts, names);
    let mut message = texts.get(
        "error-needs-part",
        Some(&args!("course" => printable(course), "parts" => names(parts))),
    );
    if !taken.is_empty() {
        let args = args!("names" => names(taken), "count" => taken.len());
        message.push(' ');
        message.push_str(&texts.get("error-needs-part-taken", Some(&args)));
    }
    message
}

/// The message for codes that `set_variations` cannot write: the selection's messages, except where those name
/// `--variant` or `variants`.
pub(crate) fn set_variations_error(
    texts: &Texts,
    error: &freemapper_print::variations::SelectionError,
) -> String {
    use freemapper_print::variations::SelectionError as S;
    match error {
        S::VariantOnPlainCourse { course } => texts.get(
            "error-variations-plain-course",
            Some(&args!("course" => printable(course))),
        ),
        S::PartAsVariant { code, whole, .. } => texts.get(
            "error-variations-part",
            Some(&args!("code" => printable(code), "whole" => printable(whole))),
        ),
        S::TooManyVariants { course, given, max } => texts.get(
            "error-variations-too-many",
            Some(&args!("course" => printable(course), "count" => *given, "max" => *max)),
        ),
        other => selection_error(texts, other),
    }
}

/// `err` and its sources as one message, "outer: inner: innermost", as anyhow's `{:#}` writes a chain.
pub(crate) fn chain(err: &dyn std::error::Error) -> anyhow::Error {
    let mut text = err.to_string();
    let mut source = err.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    anyhow::Error::msg(text)
}

/// The sentence for a key about the parts of a course that the project file has wrong.
fn part_row_error(
    texts: &Texts,
    file: String,
    field: String,
    problem: &project::PartRowProblem,
) -> String {
    use project::PartRowProblem as P;
    let mut args = args!("path" => file, "field" => field);
    let id = match problem {
        P::Zero => "error-part-row-zero",
        P::Twice { course, part } => {
            args.set("course", printable(course));
            args.set("part", *part);
            "error-part-row-twice"
        }
        P::CorrectionTwice(twice) => {
            args.set("control", printable(&twice.control));
            args.set("course", printable(&twice.course));
            args.set("part", twice.part);
            "error-part-row-correction-twice"
        }
        P::SplitOnPart => "error-part-row-split",
        P::VariationsOnPart => "error-part-row-variations",
        P::NoMaskOnCourse => "error-part-row-no-mask-course",
        P::NoMaskWithMask => "error-part-row-no-mask-mask",
        P::PartWithLayout => "error-part-row-layout",
    };
    texts.get(id, Some(&args))
}
