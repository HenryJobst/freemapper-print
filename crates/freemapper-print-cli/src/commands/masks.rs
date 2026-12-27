// SPDX-License-Identifier: AGPL-3.0-or-later

//! `masks window` and `masks corridor`.

use fluent_bundle::FluentArgs;

use crate::args::{CorridorArgs, WindowArgs};
use crate::errors::op_error;
use crate::ops;
use crate::text::Texts;
use crate::words::{printable, short_decimal, stop_kind, stops_phrase};

/// The closing lines after a mask is written: who prints with it, and `check`.
pub(crate) fn mask_written_lines(
    texts: &Texts,
    id: &str,
    assigned: Option<&ops::masks::Assigned>,
) -> [String; 2] {
    [
        match assigned {
            Some(a) => texts.get(
                "masks-assigned",
                Some(&args!(
                    "course" => printable(&a.course),
                    "part" => a.part.unwrap_or(0),
                    "layout" => printable(&a.layout),
                )),
            ),
            None => texts.get("masks-not-assigned", Some(&args!("id" => printable(id)))),
        },
        texts.plain("masks-run-check"),
    ]
}

/// `masks window`: appends a mask with circular windows around the controls of a course (ADR 0047).
pub(crate) fn masks_window(texts: &Texts, args: &WindowArgs) -> anyhow::Result<u8> {
    let result = ops::masks::window(
        &ops::masks::WindowArgs {
            project: args.project.clone(),
            course: args.course.as_str().into(),
            controls: args.controls.clone(),
            radius_mm: args.radius,
            radius_for: args.radius_for.clone(),
            gap_mm: args.gap,
            no_start: args.no_start,
            no_finish: args.no_finish,
            id: args.id.clone(),
            assign: args.assign,
        },
        &|r| window_comment(texts, r),
    )
    .map_err(|e| op_error(texts, e))?;
    for line in window_written_lines(texts, &result) {
        eprintln!("{line}");
    }
    Ok(0)
}

/// The comment written above a window mask.
pub(crate) fn window_comment(texts: &Texts, r: &ops::masks::WindowResult) -> String {
    let mut comment = texts.get("masks-window-comment", Some(&window_summary(texts, r)));
    for line in own_radius_lines(texts, r)
        .into_iter()
        .chain(reduced_lines(texts, r))
    {
        comment.push('\n');
        comment.push_str(&line);
    }
    comment
}

/// What `masks window` says after it wrote the mask.
pub(crate) fn window_written_lines(
    texts: &Texts,
    result: &ops::masks::WindowResult,
) -> Vec<String> {
    let mut summary = window_summary(texts, result);
    summary.set("path", result.path.display().to_string());
    let mut lines = vec![texts.get("masks-window-written", Some(&summary))];
    lines.extend(own_radius_lines(texts, result));
    lines.extend(reduced_lines(texts, result));
    if let Some(which) = result.without_window {
        let which = match which {
            ops::masks::StartFinish::Both => "both",
            ops::masks::StartFinish::Start => "start",
            ops::masks::StartFinish::Finish => "finish",
        };
        lines.push(texts.get("masks-no-start-finish", Some(&args!("which" => which))));
    }
    lines.extend(mask_written_lines(
        texts,
        &result.id,
        result.assigned.as_ref(),
    ));
    lines
}

/// The arguments of the messages about a window mask: id, number of windows, the stops, course, radius, gap and
/// print scale.
pub(crate) fn window_summary<'a>(texts: &Texts, r: &ops::masks::WindowResult) -> FluentArgs<'a> {
    args!(
        "id" => printable(&r.id),
        "count" => r.windows.len(),
        "controls" => stops_phrase(texts, &r.windows, true),
        "course" => printable(&r.course),
        "radius" => short_decimal(texts, r.radius_mm, 2),
        "gap" => short_decimal(texts, r.gap_mm, 2),
        "scale" => r.print_scale.to_string(),
    )
}

/// One line per window asked for with a radius other than the default. A window the gap made smaller has its
/// line from [`reduced_lines`] instead.
pub(crate) fn own_radius_lines(texts: &Texts, r: &ops::masks::WindowResult) -> Vec<String> {
    r.own_radius
        .iter()
        .filter(|w| !r.reduced.iter().any(|x| x.stop == w.stop))
        .map(|w| {
            texts.get(
                "masks-window-radius-for",
                Some(&args!(
                    "kind" => stop_kind(&w.stop),
                    "control" => printable(w.stop.code()),
                    "radius" => short_decimal(texts, w.radius_mm, 2),
                )),
            )
        })
        .collect()
}

/// One line per window the gap made smaller than asked (ADR 0063).
pub(crate) fn reduced_lines(texts: &Texts, r: &ops::masks::WindowResult) -> Vec<String> {
    r.reduced
        .iter()
        .map(|w| {
            texts.get(
                "masks-window-reduced",
                Some(&args!(
                    "kind" => stop_kind(&w.stop),
                    "control" => printable(w.stop.code()),
                    "radius" => short_decimal(texts, w.radius_mm, 2),
                    "requested" => short_decimal(texts, w.requested_mm, 2),
                )),
            )
        })
        .collect()
}

/// `masks corridor`: appends a mask with a corridor along the polyline the user gives (ADR 0047).
pub(crate) fn masks_corridor(texts: &Texts, args: &CorridorArgs) -> anyhow::Result<u8> {
    let result = ops::masks::corridor(
        &ops::masks::CorridorArgs {
            project: args.project.clone(),
            points: args.points.clone(),
            width_mm: args.width,
            id: args.id.clone(),
            assign: args.assign,
            course: args.course.as_deref().map(Into::into),
        },
        &|r| corridor_comment(texts, r),
    )
    .map_err(|e| op_error(texts, e))?;
    for line in corridor_written_lines(texts, &result) {
        eprintln!("{line}");
    }
    Ok(0)
}

/// The comment written above a corridor mask.
pub(crate) fn corridor_comment(texts: &Texts, r: &ops::masks::CorridorResult) -> String {
    // The points as read, so that the command can be run again from the comment.
    let written: Vec<String> = r.points.iter().map(|[x, y]| format!("{x},{y}")).collect();
    format!(
        "{}\n--points \"{}\"",
        texts.get("masks-corridor-comment", Some(&corridor_summary(texts, r))),
        written.join(";")
    )
}

/// What `masks corridor` says after it wrote the mask.
pub(crate) fn corridor_written_lines(
    texts: &Texts,
    result: &ops::masks::CorridorResult,
) -> Vec<String> {
    let mut summary = corridor_summary(texts, result);
    summary.set("path", result.path.display().to_string());
    let mut lines = vec![texts.get("masks-corridor-written", Some(&summary))];
    lines.extend(mask_written_lines(
        texts,
        &result.id,
        result.assigned.as_ref(),
    ));
    lines
}

/// The arguments of the messages about a corridor mask: id, number of points, width and print scale.
pub(crate) fn corridor_summary<'a>(
    texts: &Texts,
    r: &ops::masks::CorridorResult,
) -> FluentArgs<'a> {
    args!(
        "id" => printable(&r.id),
        "count" => r.points.len(),
        "width" => short_decimal(texts, r.width_mm, 2),
        "scale" => r.print_scale.to_string(),
    )
}
