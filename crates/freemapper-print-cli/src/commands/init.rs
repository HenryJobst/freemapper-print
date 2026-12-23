// SPDX-License-Identifier: AGPL-3.0-or-later

//! `init` and `init --update`.

use fluent_bundle::FluentArgs;
use freemapper_print::scale::MapKind;

use crate::args::InitArgs;
use crate::commands::sheets::check_lines;
use crate::errors::{UsageError, op_error};
use crate::notes::sidecar_note_line;
use crate::ops;
use crate::text::Texts;
use crate::words::{kind_word_id, metres, paper_name, printable, quoted_list, sheet_lang};

/// The comments `init` writes into the new project file for the map kind and the contour interval the starter
/// proposes.
pub(crate) fn init_comments(
    texts: &Texts,
    kind: MapKind,
    contour: Option<f64>,
    from_sidecar: bool,
) -> ops::init::FileComments {
    ops::init::FileComments {
        contour: match contour {
            Some(_) if from_sidecar => texts.plain("init-comment-contour-sidecar"),
            Some(_) => texts.get(
                "init-comment-contour",
                Some(&args!("kind" => texts.plain(kind_word_id(kind)))),
            ),
            None => texts.plain("init-comment-no-contour"),
        },
        footer: texts.plain("init-comment-footer"),
    }
}

/// The line `init` prints for a step while it works.
pub(crate) fn init_progress_line(texts: &Texts, progress: &ops::init::InitProgress<'_>) -> String {
    use ops::init::{InitProgress, KindSource};
    match progress {
        InitProgress::SidecarUnusable { error } => sidecar_note_line(texts, error),
        InitProgress::Kind { kind, source } => {
            let source_id = match source {
                KindSource::Given => "init-kind-flag",
                KindSource::Sidecar => "init-kind-sidecar",
                KindSource::Inferred => "init-kind-inferred",
            };
            texts.get(
                source_id,
                Some(&args!("kind" => texts.plain(kind_word_id(*kind)))),
            )
        }
        InitProgress::CoursesRead { path, count } => texts.get(
            "init-courses-read",
            // As the project file names it: relative to the project folder.
            Some(&args!(
                "path" => path.display().to_string(),
                "count" => *count,
            )),
        ),
        InitProgress::Fitting { scale } => {
            texts.get("init-fitting", Some(&args!("scale" => scale.to_string())))
        }
    }
}

/// `init`: writes a starter project file and says what it holds: the layouts (per print scale with a course
/// file), whether the map fits, where the kind and the contour interval came from, and what to do next.
pub(crate) fn init(texts: &Texts, args: &InitArgs) -> anyhow::Result<u8> {
    if args.update {
        return init_update(texts, args);
    }
    if args.dry_run {
        return Err(UsageError(texts.plain("error-init-dry-run-needs-update")).into());
    }
    let result = ops::init::init(
        &ops::init::InitArgs {
            folder: args.folder.clone(),
            // clap requires `--map` without `--update`.
            map: args
                .map
                .clone()
                .expect("--map is required without --update"),
            title: args.title.clone(),
            kind: args.kind.map(MapKind::from),
            courses: args.courses.clone(),
            sheet_lang: sheet_lang(texts),
        },
        &|kind, contour, from_sidecar| init_comments(texts, kind, contour, from_sidecar),
        &mut |progress| eprintln!("{}", init_progress_line(texts, &progress)),
    )
    .map_err(|e| op_error(texts, e))?;
    for line in init_written_lines(texts, &result) {
        eprintln!("{line}");
    }
    Ok(0)
}

/// `init --update`: adds the layouts and assignments the course file has new, and says what it did. The report
/// goes to stdout, the progress lines to stderr, as for `init`.
pub(crate) fn init_update(texts: &Texts, args: &InitArgs) -> anyhow::Result<u8> {
    let result = ops::init::update(
        &ops::init::UpdateArgs {
            project: args.folder.clone(),
            courses: args.courses.clone(),
            dry_run: args.dry_run,
            sheet_lang: sheet_lang(texts),
        },
        &mut |progress| eprintln!("{}", init_progress_line(texts, &progress)),
    )
    .map_err(|e| op_error(texts, e))?;
    for line in update_lines(texts, &result, args.dry_run) {
        println!("{line}");
    }
    Ok(0)
}

/// The lines `init --update` prints: layouts and assignments added (or that would be), the courses present
/// already, stale entries as information.
pub(crate) fn update_lines(
    texts: &Texts,
    result: &ops::init::UpdateResult,
    dry_run: bool,
) -> Vec<String> {
    use ops::init::StaleEntry;
    let mut lines = Vec::new();
    for layout in &result.layouts_added {
        lines.push(texts.get(
            if dry_run {
                "update-layout-would-add"
            } else {
                "update-layout-added"
            },
            Some(&args!(
                "layout" => printable(&layout.id),
                "scale" => layout.print_scale.to_string(),
                "paper" => paper_name(layout.paper),
                "margin" => metres(texts, layout.margin_mm),
            )),
        ));
        if !layout.fits {
            lines.push(texts.get(
                "init-courses-no-fit",
                Some(&args!(
                    "scale" => layout.print_scale.to_string(),
                    "layout" => printable(&layout.id),
                )),
            ));
        }
    }
    if let Some(courses) = &result.sources_added {
        lines.push(texts.get(
            if dry_run {
                "update-sources-would-add"
            } else {
                "update-sources-added"
            },
            Some(&args!("path" => printable(&courses.display().to_string()))),
        ));
    }
    for ops::init::AssignmentAdded { course, layout } in &result.assignments_added {
        lines.push(texts.get(
            if dry_run {
                "update-would-assign"
            } else {
                "update-assigned"
            },
            Some(&args!(
                "course" => printable(course),
                "layout" => printable(layout),
            )),
        ));
    }
    if result.present > 0 {
        lines.push(texts.get("update-present", Some(&args!("count" => result.present))));
    }
    for entry in &result.stale {
        lines.push(match entry {
            StaleEntry::NoCourse { course } => texts.get(
                "update-stale-no-course",
                Some(&args!("course" => printable(course))),
            ),
            StaleEntry::ScaleDiffers {
                course,
                layout,
                layout_scale,
                file_scale,
            } => texts.get(
                "update-stale-scale",
                Some(&args!(
                    "course" => printable(course),
                    "layout" => printable(layout),
                    "layout_scale" => layout_scale.to_string(),
                    "file_scale" => file_scale.to_string(),
                )),
            ),
        });
    }
    if result.layouts_added.is_empty()
        && result.assignments_added.is_empty()
        && result.sources_added.is_none()
    {
        lines.push(texts.plain("update-nothing-new"));
    } else if dry_run {
        lines.push(texts.plain("update-dry-run"));
    } else {
        lines.push(texts.get(
            "init-next",
            Some(&args!("path" => result.path.display().to_string())),
        ));
    }
    lines
}

/// The lines `init` prints after it wrote the file.
pub(crate) fn init_written_lines(texts: &Texts, result: &ops::init::InitResult) -> Vec<String> {
    let mut lines = Vec::new();
    let path = result.path.display().to_string();
    let kind_word = texts.plain(kind_word_id(result.kind));
    let map_scale = result.map_scale;
    match &result.course_file {
        None => {
            let layout = &result.layouts[0];
            lines.push(texts.get(
                "init-written",
                Some(&args!(
                    "path" => path.clone(),
                    "layout" => layout.id.clone(),
                    "paper" => paper_name(layout.paper),
                    "margin" => metres(texts, layout.margin_mm),
                    "scale" => map_scale.to_string(),
                    "kind" => kind_word.clone(),
                )),
            ));
            if !result.fits() {
                lines.push(texts.get(
                    "init-no-fit",
                    Some(&args!("scale" => map_scale.to_string())),
                ));
                lines.extend(result.check.iter().flat_map(|c| check_lines(texts, c)));
            }
        }
        Some(courses) => lines.extend(course_init_lines(texts, result, courses, &path, &kind_word)),
    }
    lines.push(match result.contour_interval_m {
        Some(value) if result.contour_from_sidecar => texts.get(
            "init-contour-sidecar-hint",
            Some(&args!("value" => metres(texts, value))),
        ),
        Some(value) => texts.get(
            "init-contour-hint",
            Some(&args!("value" => metres(texts, value), "kind" => kind_word)),
        ),
        None => texts.plain("init-no-contour-hint"),
    });
    if !result.frame_layouts.is_empty() {
        lines.push(texts.get(
            "init-frames",
            Some(&args!(
                "count" => result.frame_layouts.len(),
                "layouts" => result.frame_layouts.join(", "),
            )),
        ));
    }
    let next = if result.fits() {
        "init-next"
    } else {
        "init-next-with-notes"
    };
    lines.push(texts.get(next, Some(&args!("path" => path))));
    lines
}

/// The lines `init --courses` prints after it wrote the file: what was written, each layout with its
/// courses, where the scales and the description box came from.
pub(crate) fn course_init_lines(
    texts: &Texts,
    result: &ops::init::InitResult,
    courses: &ops::init::InitCourses,
    path: &str,
    kind_word: &str,
) -> Vec<String> {
    let mut lines = vec![texts.get(
        "init-written-courses",
        Some(&args!(
            "path" => path.to_string(),
            "layouts" => result.layouts.len(),
            "assignments" => result.assignments,
            "kind" => kind_word.to_string(),
        )),
    )];
    for layout in &result.layouts {
        lines.push(texts.get(
            "init-courses-layout",
            Some(&args!(
                "layout" => printable(&layout.id),
                "scale" => layout.print_scale.to_string(),
                "paper" => paper_name(layout.paper),
                "margin" => metres(texts, layout.margin_mm),
                "courses" => quoted_list(texts, &layout.courses),
            )),
        ));
        if !layout.fits {
            lines.push(texts.get(
                "init-courses-no-fit",
                Some(&args!(
                    "scale" => layout.print_scale.to_string(),
                    "layout" => printable(&layout.id),
                )),
            ));
        }
    }
    let scales_id = if courses.iof {
        "init-courses-scales-iof"
    } else {
        "init-courses-scales-ppen"
    };
    lines.push(texts.get(
        scales_id,
        Some(&args!("scale" => result.map_scale.to_string())),
    ));
    if !courses.iof {
        lines.push(texts.plain("init-courses-description-box"));
    }
    lines.push(texts.plain("init-courses-crop"));
    lines
}
