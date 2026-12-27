// SPDX-License-Identifier: AGPL-3.0-or-later

//! `numbers accept` and `descriptions`.

use fluent_bundle::FluentArgs;
use freemapper_print::project;

use crate::args::{
    AcceptArgs, DescriptionsArgs, DescriptionsCommand, DescriptionsListArgs, DescriptionsSetArgs,
};
use crate::errors::{UsageError, op_error};
use crate::ops;
use crate::text::Texts;
use crate::words::{printable, scope_text, short_decimal, token};

/// `numbers accept`: appends a number correction to the project file (ADR 0025, addendum).
pub(crate) fn numbers_accept(texts: &Texts, args: &AcceptArgs) -> anyhow::Result<u8> {
    use ops::numbers::AcceptScope;
    let result = ops::numbers::accept(&ops::numbers::AcceptArgs {
        project: args.project.clone(),
        course: args.course.as_str().into(),
        control: args.control.clone(),
        // clap takes exactly one of `--sheet` and `--layout-wide`.
        scope: if args.sheet {
            AcceptScope::Sheet
        } else {
            AcceptScope::Layout
        },
        // clap takes `--direction` and `--gap` only together.
        position: args.direction.zip(args.gap),
    })
    .map_err(|e| op_error(texts, e))?;
    eprintln!("{}", numbers_accepted_line(texts, &result));
    Ok(0)
}

/// What `numbers accept` says after it wrote the correction.
pub(crate) fn numbers_accepted_line(texts: &Texts, result: &ops::numbers::AcceptResult) -> String {
    texts.get(
        "numbers-accepted",
        Some(&args!(
            "control" => printable(&result.control),
            "scope" => scope_text(texts, &result.scope),
            "path" => result.path.display().to_string(),
            "direction" => short_decimal(texts, result.direction, 1),
            "gap" => short_decimal(texts, result.gap_mm, 2),
        )),
    )
}

/// `descriptions`: lists the description boxes, or sets or accepts a placement row.
pub(crate) fn descriptions(texts: &Texts, args: DescriptionsArgs) -> anyhow::Result<u8> {
    match args.command {
        None => {
            let project = args
                .project
                .ok_or_else(|| UsageError(texts.plain("error-descriptions-no-project")))?;
            descriptions_list(
                texts,
                &DescriptionsListArgs {
                    project,
                    course: args.course,
                },
            )
        }
        Some(DescriptionsCommand::List(list)) => descriptions_list(texts, &list),
        Some(DescriptionsCommand::Set(set)) => descriptions_set(texts, &set),
        Some(DescriptionsCommand::Accept(accept)) => {
            let result = ops::descriptions::accept(&accept.project, &accept.course, accept.dry_run)
                .map_err(|e| op_error(texts, e))?;
            eprintln!("{}", description_set_line(texts, &result, true));
            Ok(0)
        }
    }
}

pub(crate) fn descriptions_list(texts: &Texts, args: &DescriptionsListArgs) -> anyhow::Result<u8> {
    let lines = ops::descriptions::list(&args.project, args.course.clone())
        .map_err(|e| op_error(texts, e))?;
    for line in &lines {
        println!("{}", description_line(texts, line));
        for note in &line.notes {
            println!("{}", note.describe(texts).message);
        }
    }
    Ok(0)
}

pub(crate) fn descriptions_set(texts: &Texts, args: &DescriptionsSetArgs) -> anyhow::Result<u8> {
    let at = match &args.at {
        Some(text) => Some(ops::descriptions::parse_at(text).ok_or_else(|| {
            UsageError(texts.get(
                "error-descriptions-at",
                Some(&args!("text" => printable(text))),
            ))
        })?),
        None => None,
    };
    let result = ops::descriptions::set(&ops::descriptions::DescriptionArgs {
        project: args.project.clone(),
        course: args.course.as_str().into(),
        at,
        fallback: args.fallback.map(Into::into),
        cell_mm: args.cell_mm,
        columns: args.columns,
        dry_run: args.dry_run,
    })
    .map_err(|e| op_error(texts, e))?;
    eprintln!("{}", description_set_line(texts, &result, false));
    Ok(0)
}

/// "automatic, fallback warn, start cell 5 mm": the keys of a placement row.
pub(crate) fn description_row_text(texts: &Texts, row: &project::DescriptionPlacement) -> String {
    let at = match &row.at {
        project::DescriptionAt::Auto => texts.plain("descriptions-at-auto"),
        project::DescriptionAt::Fixed(a) => texts.get(
            "descriptions-at-fixed",
            Some(&args!(
                "corner" => token(&a.corner),
                "to" => token(&a.to),
                "x" => short_decimal(texts, a.offset_mm[0], 3),
                "y" => short_decimal(texts, a.offset_mm[1], 3),
            )),
        ),
    };
    let cell = row.cell_mm.map_or_else(String::new, |c| {
        texts.get(
            "descriptions-row-cell",
            Some(&args!("cell" => short_decimal(texts, c, 3))),
        )
    });
    let columns = row.columns.map_or_else(String::new, |n| {
        texts.get("descriptions-row-columns", Some(&args!("count" => n)))
    });
    texts.get(
        "descriptions-row",
        Some(&args!(
            "at" => at,
            "fallback" => token(&row.fallback),
            "cell" => cell,
            "columns" => columns,
        )),
    )
}

/// What `descriptions set` and `accept` say after the row is written, or would be.
pub(crate) fn description_set_line(
    texts: &Texts,
    result: &ops::descriptions::DescriptionSet,
    accepted: bool,
) -> String {
    use ops::descriptions::Change;
    let id = match (result.dry_run, accepted, result.change) {
        (true, _, Change::Added) => "descriptions-dry-run-added",
        (true, _, Change::Changed) => "descriptions-dry-run-changed",
        (true, _, Change::Unchanged) => "descriptions-dry-run-unchanged",
        (false, true, _) => "descriptions-accepted",
        (false, false, Change::Added) => "descriptions-added",
        (false, false, Change::Changed) => "descriptions-changed",
        (false, false, Change::Unchanged) => "descriptions-unchanged",
    };
    texts.get(
        id,
        Some(&args!(
            "course" => printable(&result.row.course),
            "part" => result.row.part.unwrap_or(0),
            "path" => result.path.display().to_string(),
            "row" => description_row_text(texts, &result.row),
        )),
    )
}

/// The line of `descriptions` for one course: its row (or that the layout decides) and where the box went, with
/// the facts MCP `list_descriptions` returns.
pub(crate) fn description_line(texts: &Texts, line: &ops::descriptions::DescriptionLine) -> String {
    let course = printable(&line.course);
    let Some(row) = &line.row else {
        return texts.get("descriptions-line-no-row", Some(&args!("course" => course)));
    };
    let mode = description_row_text(texts, row);
    match &line.placed {
        Some(p) => {
            let r = p.rect_mm;
            texts.get(
                if p.fallback {
                    "descriptions-line-box-warn"
                } else {
                    "descriptions-line-box"
                },
                Some(&args!(
                    "course" => course,
                    "mode" => mode,
                    "x" => short_decimal(texts, r.x, 3),
                    "y" => short_decimal(texts, r.y, 3),
                    "width" => short_decimal(texts, r.width, 3),
                    "height" => short_decimal(texts, r.height, 3),
                    "cell" => short_decimal(texts, p.cell_mm, 3),
                )),
            )
        }
        None => texts.get(
            "descriptions-line-no-box",
            Some(&args!("course" => course, "mode" => mode)),
        ),
    }
}
