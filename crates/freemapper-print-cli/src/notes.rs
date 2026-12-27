// SPDX-License-Identifier: AGPL-3.0-or-later

//! The notes of `check` and `export` in words.

use std::path::Path;

use fluent_bundle::FluentArgs;
use freemapper_print::appearance::{AppearanceNote, Difference, MAX_LOOK_MM, RATIO_RANGE, Setting};
use freemapper_print::course::fit::{SkipReason, YAxis};
use freemapper_print::course::{CourseNote, FitNote};
use freemapper_print::courses::{CorrectionScope, MaskNote, Stale};
use freemapper_print::numbers::{Conflict, NumberConflict};
use freemapper_print::parts::{MAX_PARTS_PER_COURSE, MAX_PRINTED_PARTS, PartNote};
use freemapper_print::print::{Paper, PrintReport};
use freemapper_print::scale::{MapKind, is_standard};
use freemapper_print::sheet::{
    LogoSimplification, LogoSkipReason, MaskedObject, MissingItem, NoBoxReason, PartMaskRemedy,
    PlaceholderProblem, SheetNote,
};
use freemapper_print::variations::VariationNote;

use crate::errors::{export_error, variation_error_text};
use crate::text::Texts;
use crate::words::{
    code_list, control_option, course_option, cut_text, footer_content, join_and, kind_word_id,
    printable, quoted_list, short_decimal, stops_phrase, variation_count,
};
use crate::{import_text, ops};

/// The message for a note about `render`'s footer. `render` has no layout and no passe-partout
/// to widen, so two notes get their own text.
pub(crate) fn render_note_line(texts: &Texts, note: &SheetNote) -> String {
    match note {
        SheetNote::FooterOverlapsMap { content } => texts.get(
            "note-render-footer-on-map",
            Some(&args!("content" => footer_content(*content))),
        ),
        SheetNote::CopyrightTruncated { total, shown, .. } => texts.get(
            "note-render-copyright-truncated",
            Some(&args!("total" => *total, "shown" => *shown)),
        ),
        other => sheet_note_line(texts, other),
    }
}

/// The note about a map's `freemapper.toml` that could not be read: the kind is inferred instead.
pub(crate) fn sidecar_note(texts: &Texts, error: &str) {
    eprintln!("{}", sidecar_note_line(texts, error));
}

pub(crate) fn sidecar_note_line(texts: &Texts, error: &str) -> String {
    texts.get("note-sidecar", Some(&args!("error" => printable(error))))
}

/// The message for one sheet note. No wildcard arm: a new kind of note does not compile until it
/// has a text.
pub(crate) fn sheet_note_line(texts: &Texts, note: &SheetNote) -> String {
    match note {
        SheetNote::ElementOutsidePage { id } => texts.get(
            "note-element-outside-page",
            Some(&args!("id" => printable(id))),
        ),
        SheetNote::ElementOverlapsMap { id } => texts.get(
            "note-element-overlaps-map",
            Some(&args!("id" => printable(id))),
        ),
        SheetNote::LargerThanA3 => texts.plain("note-larger-than-a3"),
        SheetNote::MissingScaleOrContour { layout, missing } => {
            let items: Vec<String> = missing
                .iter()
                .map(|item| {
                    let id = match item {
                        MissingItem::PrintScaleText => "missing-print-scale-text",
                        MissingItem::ContourText => "missing-contour-text",
                        MissingItem::ContourValue => "missing-contour-value",
                    };
                    texts.get(id, Some(&args!("name" => item.name())))
                })
                .collect();
            let count = items.len();
            texts.get(
                "note-missing-scale-or-contour",
                Some(&args!(
                    "layout" => printable(layout),
                    "missing" => join_and(texts, items),
                    "count" => count,
                )),
            )
        }
        SheetNote::MapCropped {
            overflow_mm: (x, y),
        } => texts.get(
            "note-map-cropped",
            Some(&args!("cut" => cut_text(texts, *x, *y))),
        ),
        SheetNote::MapCroppedToCourse {
            overflow_mm: (x, y),
        } => texts.get(
            "note-map-cropped-to-course",
            Some(&args!("cut" => cut_text(texts, *x, *y))),
        ),
        SheetNote::NorthLinesAdded { count } => {
            texts.get("note-north-lines-added", Some(&args!("count" => *count)))
        }
        SheetNote::NorthLinesWithoutSymbol { count } => texts.get(
            "note-north-lines-without-symbol",
            Some(&args!("count" => *count)),
        ),
        SheetNote::CopyrightTruncated {
            layout,
            total,
            shown,
        } => texts.get(
            "note-copyright-truncated",
            Some(&args!(
                "layout" => printable(layout),
                "total" => *total,
                "shown" => *shown,
            )),
        ),
        SheetNote::LogoSkipped { id, file, reason } => texts.get(
            "note-logo-skipped",
            Some(&args!(
                "id" => printable(id),
                "reason" => logo_skip_reason(texts, file.as_deref(), reason),
            )),
        ),
        SheetNote::LogoSimplified { id, reason } => texts.get(
            "note-logo-simplified",
            Some(&args!("id" => printable(id), "reason" => logo_simplification(texts, *reason))),
        ),
        SheetNote::UnknownPlaceholder { id, name } => texts.get(
            "note-unknown-placeholder",
            Some(&args!("id" => printable(id), "name" => printable(&format!("{{{name}}}")))),
        ),
        SheetNote::UnknownPart { layout, name } => texts.get(
            "note-unknown-part",
            Some(&args!("layout" => printable(layout), "name" => printable(name))),
        ),
        SheetNote::CopyrightLineCut { line } => texts.get(
            "note-copyright-line-cut",
            Some(&args!("line" => printable(line))),
        ),
        SheetNote::FooterOverlapsMap { content } => texts.get(
            "note-footer-overlaps-map",
            Some(&args!("content" => footer_content(*content))),
        ),
        SheetNote::FooterOutsidePage { content } => texts.get(
            "note-footer-outside-page",
            Some(&args!("content" => footer_content(*content))),
        ),
        SheetNote::FooterCoversElement { id, content } => texts.get(
            "note-footer-covers-element",
            Some(&args!("id" => printable(id), "content" => footer_content(*content))),
        ),
        SheetNote::MissingScaleCheckBar { layout } => texts.get(
            "note-missing-scale-check-bar",
            Some(&args!("layout" => printable(layout))),
        ),
        SheetNote::CreditLineMoved { id } => texts.get(
            "note-credit-line-moved",
            Some(&args!("id" => printable(id))),
        ),
        SheetNote::CourseOutsideFrame { course, controls } => texts.get(
            "note-course-outside-frame",
            Some(&args!(
                "course" => printable(course),
                "controls" => printable(&controls.join(", ")),
                "count" => controls.len(),
            )),
        ),
        SheetNote::DefaultLayout { course, layout } => texts.get(
            "note-default-layout",
            Some(&args!("course" => printable(course), "layout" => printable(layout))),
        ),
        SheetNote::NoDescriptionBox { course, reason } => texts.get(
            match reason {
                NoBoxReason::IofXml => "note-no-description-box-iof-xml",
                NoBoxReason::NoElement => "note-no-description-box-no-element",
                NoBoxReason::OutsidePage => "note-no-description-box-outside-page",
                NoBoxReason::NoDescriptions => "note-no-description-box-no-descriptions",
            },
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::DescriptionBelowStandard { course, cell_mm } => texts.get(
            "note-description-below-standard",
            Some(&args!(
                "course" => printable(course),
                "cell_mm" => short_decimal(texts, *cell_mm, 2),
            )),
        ),
        SheetNote::DescriptionBelowMinimum {
            course,
            cell_mm,
            min_mm,
        } => texts.get(
            "note-description-below-minimum",
            Some(&args!(
                "course" => printable(course),
                "cell_mm" => short_decimal(texts, *cell_mm, 2),
                "min_mm" => short_decimal(texts, *min_mm, 2),
            )),
        ),
        SheetNote::DescriptionOmitted { course } => texts.get(
            "note-description-omitted",
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::DescriptionOnBackPage { course } => texts.get(
            "note-description-on-back-page",
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::PartBackTaken { course } => texts.get(
            "note-part-back-taken",
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::DescriptionCoversElement { course, id } => texts.get(
            "note-description-covers-element",
            Some(&args!("course" => printable(course), "id" => printable(id))),
        ),
        SheetNote::DescriptionCoversNumber {
            course,
            controls,
            back_taken,
        } => texts.get(
            "note-description-covers-number",
            Some(&args!(
                "course" => printable(course),
                "controls" => printable(&controls.join(", ")),
                "count" => controls.len(),
                "back" => if *back_taken { "taken" } else { "free" },
            )),
        ),
        SheetNote::ElementCoversCourse { element, controls } => texts.get(
            "note-element-covers-course",
            Some(&args!(
                "id" => printable(element),
                "controls" => printable(&controls.join(", ")),
                "count" => controls.len(),
            )),
        ),
        SheetNote::UnknownDescriptionSymbol { course, id } => texts.get(
            "note-unknown-description-symbol",
            Some(&args!("course" => printable(course), "id" => printable(id))),
        ),
        SheetNote::DescriptionTextLanguage { course, symbols } => texts.get(
            "note-description-text-language",
            Some(&args!(
                "course" => printable(course),
                "symbols" => printable(&symbols.join(", ")),
                "count" => symbols.len(),
            )),
        ),
        SheetNote::CourseTextPlaceholder {
            course,
            problem,
            names,
        } => texts.get(
            match problem {
                PlaceholderProblem::Unknown => "note-course-text-placeholder-unknown",
                PlaceholderProblem::NoValue => "note-course-text-value-unknown",
                PlaceholderProblem::Relay => "note-course-text-relay",
            },
            Some(&args!(
                "course" => printable(course),
                "names" => printable(&names.join(", ")),
                "count" => names.len(),
            )),
        ),
        SheetNote::DescriptionTextsNotRead(reason) => texts.get(
            "note-description-texts-unread",
            Some(&args!("reason" => printable(reason))),
        ),
        SheetNote::OverprintCut { course } => texts.get(
            "note-overprint-cut",
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::MasksCapped {
            course,
            applied,
            total,
        } => texts.get(
            "note-masks-capped",
            Some(&args!(
                "course" => printable(course),
                "applied" => *applied,
                "total" => *total,
            )),
        ),
        SheetNote::OverprintInMaskedArea {
            course,
            kind,
            count,
        } => {
            let id = match kind {
                MaskedObject::MarkedRoute => "masked-marked-route",
                MaskedObject::CrossingPoint => "masked-crossing-point",
                MaskedObject::ForbiddenRoute => "masked-forbidden-route",
                MaskedObject::Boundary => "masked-boundary",
                MaskedObject::OutOfBoundsArea => "masked-out-of-bounds-area",
                MaskedObject::DangerousArea => "masked-dangerous-area",
                MaskedObject::Text => "masked-text",
            };
            texts.get(
                "note-overprint-in-masked-area",
                Some(&args!(
                    "course" => printable(course),
                    "objects" => texts.get(id, Some(&args!("count" => *count))),
                    "count" => *count,
                )),
            )
        }
        SheetNote::ControlInMaskedArea { course, controls } => texts.get(
            "note-control-in-masked-area",
            Some(&args!(
                "course" => printable(course),
                "controls" => stops_phrase(texts, controls, false),
                "count" => controls.len(),
            )),
        ),
        SheetNote::MaskCoversNothing { course, mask } => texts.get(
            "note-mask-covers-nothing",
            Some(&args!("course" => printable(course), "mask" => printable(mask))),
        ),
        SheetNote::WhiteOutsCoverNothing { course, ids } => {
            // A course file can hold thousands: the first few by id, the rest counted.
            let mut shown: Vec<String> = ids
                .iter()
                .take(MAX_LISTED_WHITE_OUTS)
                .map(|id| printable(id))
                .collect();
            if ids.len() > MAX_LISTED_WHITE_OUTS {
                shown.push(texts.get(
                    "list-more",
                    Some(&args!("count" => ids.len() - MAX_LISTED_WHITE_OUTS)),
                ));
            }
            texts.get(
                "note-white-outs-cover-nothing",
                Some(&args!(
                    "course" => printable(course),
                    "ids" => join_and(texts, shown),
                    "count" => ids.len(),
                )),
            )
        }
        SheetNote::ElementCoversWindow {
            course,
            element,
            mask,
        } => texts.get(
            "note-element-covers-window",
            Some(&args!(
                "course" => printable(course),
                "id" => printable(element),
                "mask" => printable(mask),
            )),
        ),
        SheetNote::MaskLeavesNoWindow { course, mask } => texts.get(
            "note-mask-leaves-no-window",
            Some(&args!("course" => printable(course), "mask" => printable(mask))),
        ),
        SheetNote::PartMaskUncovers {
            course,
            controls,
            remedy,
        } => texts.get(
            "note-part-mask-uncovers",
            Some(&args!(
                "course" => printable(course),
                "stops" => stops_phrase(texts, controls, false),
                "count" => controls.len(),
                "remedy" => part_mask_remedy(texts, course, remedy),
            )),
        ),
        SheetNote::MaskCheckLimited { course } => texts.get(
            "note-mask-check-limited",
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::CourseValueUnknown { course, id, name } => texts.get(
            "note-course-value-unknown",
            Some(&args!(
                "course" => printable(course),
                "id" => printable(id),
                "name" => format!("{{{name}}}"),
            )),
        ),
        SheetNote::CoursePlaceholderNotFilled { element, name } => texts.get(
            "note-course-placeholder-not-filled",
            Some(&args!("id" => printable(element), "name" => format!("{{{name}}}"))),
        ),
        SheetNote::NumberConflict(c) => number_conflict_line(texts, c),
        SheetNote::NumberSearchLimited { course } => texts.get(
            "note-number-search-limited",
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::NumberGapOutOfRange {
            course,
            control,
            gap_mm,
            min,
            max,
        } => texts.get(
            "note-number-gap-out-of-range",
            Some(&args!(
                "course" => printable(course),
                "control" => printable(control),
                "gap" => short_decimal(texts, *gap_mm, 2),
                "min" => short_decimal(texts, *min, 2),
                "max" => short_decimal(texts, *max, 2),
            )),
        ),
        SheetNote::Course(note) => course_note_line(texts, note),
        SheetNote::Fit(note) => fit_note_line(texts, note),
        SheetNote::Stale(stale) => stale_line(texts, stale),
        SheetNote::Mask(note) => mask_note_line(texts, note),
        SheetNote::Variation(note) => variation_note_line(texts, note),
        SheetNote::Part(note) => part_note_line(texts, note),
        SheetNote::Appearance(note) => appearance_note_line(texts, note),
    }
}

/// A flag as the catalogs select on it.
fn yes_no(flag: bool) -> &'static str {
    if flag { "yes" } else { "no" }
}

/// What to do about the mask of the part with the printed name `name`.
fn part_mask_remedy(texts: &Texts, name: &str, remedy: &PartMaskRemedy) -> String {
    let id = match (remedy.own_mask, remedy.rows.by_name) {
        (false, true) => "note-part-mask-build",
        (false, false) => "note-part-mask-row",
        (true, true) => "note-part-mask-smaller",
        (true, false) => "note-part-mask-edit",
    };
    let option = course_option(texts, name);
    texts.get(
        id,
        Some(&args!(
            "name" => printable(name),
            "option" => option.text,
            "hint" => option.hint,
            "course" => printable(&remedy.rows.course),
            "n" => remedy.rows.part.unwrap_or(0),
            "taken" => yes_no(remedy.rows.taken),
            "shared" => yes_no(remedy.rows.shared),
        )),
    )
}

/// The message for a note about the parts of a course. No wildcard arm: a new note does not compile until it has a
/// text.
pub(crate) fn part_note_line(texts: &Texts, note: &PartNote) -> String {
    match note {
        PartNote::TooMany { course, parts } => texts.get(
            "note-parts-too-many",
            Some(&args!(
                "course" => printable(course),
                "count" => *parts,
                "max" => MAX_PARTS_PER_COURSE,
                "max_all" => MAX_PRINTED_PARTS,
            )),
        ),
        PartNote::Parts {
            course,
            settings,
            parts,
            files,
        } => texts.get(
            "note-course-parts",
            Some(&args!(
                "course" => printable(course),
                "count" => *parts,
                "files" => printable(&files.join(", ")),
                "row" => printable(settings),
            )),
        ),
        PartNote::FlipPageDiffers {
            course,
            front,
            back,
        } => texts.get(
            "note-part-flip-page-differs",
            Some(&args!("course" => printable(course), "first" => *front, "second" => *back)),
        ),
        PartNote::FlipThirdSide { course, part } => texts.get(
            "note-part-flip-third-side",
            Some(&args!("course" => printable(course), "n" => *part)),
        ),
        PartNote::StaleRow {
            table,
            course,
            part,
            last,
            control,
        } => texts.get(
            "note-stale-part-row",
            Some(&args!(
                "table" => table.to_string(),
                "course" => printable(course),
                "n" => *part,
                "last" => last.unwrap_or(0),
                "row" => if control.is_some() { "control" } else { "plain" },
                "control" => printable(control.as_deref().unwrap_or_default()),
            )),
        ),
    }
}

pub(crate) fn appearance_note_line(texts: &Texts, note: &AppearanceNote) -> String {
    let list = |differences: &[Difference]| {
        let words: Vec<String> = differences.iter().map(|d| difference(texts, d)).collect();
        words.join(", ")
    };
    match note {
        AppearanceNote::Applied(d) => {
            texts.get("note-appearance", Some(&args!("differences" => list(d))))
        }
        AppearanceNote::Unused(d) => texts.get(
            "note-appearance-unused",
            Some(&args!("differences" => list(d))),
        ),
        AppearanceNote::OutOfRange { setting, value } => {
            // In full, so that a value just outside the limits does not read like the limit.
            let value = if *value == 0.0 || (1e-6..1e6).contains(&value.abs()) {
                texts.decimal(&value.to_string())
            } else {
                texts.decimal(&format!("{value:e}"))
            };
            let (id, min, max) = match setting {
                Setting::Circle => ("note-appearance-range-circle", RATIO_RANGE.0, RATIO_RANGE.1),
                Setting::Line => ("note-appearance-range-line", RATIO_RANGE.0, RATIO_RANGE.1),
                Setting::Number => ("note-appearance-range-number", RATIO_RANGE.0, RATIO_RANGE.1),
                Setting::Outline => ("note-appearance-range-outline", 0.0, MAX_LOOK_MM),
                Setting::CentreDot => ("note-appearance-range-dot", 0.0, MAX_LOOK_MM),
                Setting::Purple => ("note-appearance-range-purple", 0.0, 1.0),
            };
            texts.get(
                id,
                Some(&args!(
                    "value" => value,
                    "min" => short_decimal(texts, min, 2),
                    "max" => short_decimal(texts, max, 2),
                )),
            )
        }
        AppearanceNote::NotRead(reason) => texts.get(
            "note-appearance-unread",
            Some(&args!("reason" => printable(reason))),
        ),
    }
}

/// One setting of the course file that differs from the standard, in words.
fn difference(texts: &Texts, d: &Difference) -> String {
    let percent = |id, ratio: f64| {
        let percent = short_decimal(texts, ratio * 100.0, 1);
        texts.get(id, Some(&args!("percent" => percent)))
    };
    let size = |id, mm: f64| texts.get(id, Some(&args!("size" => short_decimal(texts, mm, 2))));
    match *d {
        Difference::Circle(r) => percent("appearance-circle", r),
        Difference::Line(r) => percent("appearance-line", r),
        Difference::Number(r) => percent("appearance-number", r),
        Difference::BoldNumbers => texts.plain("appearance-bold"),
        Difference::Outline(v) => size("appearance-outline", v),
        Difference::CentreDot(v) => size("appearance-dot", v),
        Difference::Purple(cmyk) => {
            let parts = cmyk.map(|v| short_decimal(texts, v * 100.0, 1));
            texts.get("appearance-purple", Some(&args!("cmyk" => parts.join("/"))))
        }
    }
}

/// The message for a remark about the choice of course variations. No wildcard arm.
pub(crate) fn variation_note_line(texts: &Texts, note: &VariationNote) -> String {
    match note {
        VariationNote::Unchosen {
            course,
            count,
            codes,
        } => {
            let (count, saturated) = variation_count(*count);
            let option = course_option(texts, course);
            if codes.is_empty() {
                texts.get(
                    "note-course-variations-many",
                    Some(&args!(
                        "course" => printable(course),
                        "option" => option.text,
                        "hint" => option.hint,
                        "count" => count,
                        "saturated" => saturated,
                    )),
                )
            } else {
                texts.get(
                    "note-course-variations",
                    Some(&args!(
                        "course" => printable(course),
                        "option" => option.text,
                        "hint" => option.hint,
                        "count" => count,
                        "codes" => code_list(codes),
                    )),
                )
            }
        }
        VariationNote::Unreadable { course, reason } => texts.get(
            "note-course-variations-unreadable",
            Some(&args!(
                "course" => printable(course),
                "reason" => variation_error_text(texts, reason),
            )),
        ),
        VariationNote::Unknown {
            course,
            code,
            valid,
        } => texts.get(
            "note-variation-unknown",
            Some(&args!(
                "course" => printable(course),
                "code" => printable(code),
                "valid" => code_list(valid),
            )),
        ),
        VariationNote::TooMany {
            course,
            chosen,
            max,
        } => texts.get(
            "note-variation-too-many",
            Some(&args!(
                "course" => printable(course),
                "count" => *chosen,
                "max" => *max,
            )),
        ),
        VariationNote::AssignmentsUnmatched { course, codes } => {
            let names: Vec<String> = codes
                .iter()
                .map(|code| freemapper_print::course::variation_name(course, code))
                .collect();
            texts.get(
                "note-variation-assignments-unmatched",
                Some(&args!(
                    "course" => printable(course),
                    "names" => quoted_list(texts, &names),
                )),
            )
        }
        VariationNote::FamilyUnknown { families, more } => texts.get(
            "note-variation-family-unknown",
            Some(&args!(
                "families" => quoted_list(texts, families),
                "more" => *more,
            )),
        ),
        VariationNote::TeamRowsUnmatched { rows, courses } => texts.get(
            "note-variation-team-rows-unmatched",
            Some(&args!("rows" => *rows, "names" => quoted_list(texts, courses))),
        ),
        VariationNote::TooManyInAll { chosen, max } => texts.get(
            "note-variation-too-many-in-all",
            Some(&args!("count" => *chosen, "max" => *max)),
        ),
        VariationNote::NameTaken { course, name } => texts.get(
            "note-variation-name-taken",
            Some(&args!("course" => printable(course), "name" => printable(name))),
        ),
        VariationNote::ControlNotVisited { course, control } => texts.get(
            "note-variation-control-not-visited",
            Some(&args!("course" => printable(course), "control" => printable(control))),
        ),
    }
}

/// Most white-out ids one line names; the rest are counted.
pub(crate) const MAX_LISTED_WHITE_OUTS: usize = 10;

/// The message for a remark about the mask variants. No wildcard arm.
pub(crate) fn mask_note_line(texts: &Texts, note: &MaskNote) -> String {
    match note {
        MaskNote::MaskUnused { id } => {
            texts.get("note-mask-unused", Some(&args!("id" => printable(id))))
        }
        MaskNote::WhiteOutByNumber {
            course,
            id,
            centre,
            stand_in,
        } => texts.get(
            if *stand_in {
                "note-white-out-stand-in"
            } else {
                "note-white-out-by-number"
            },
            Some(&args!(
                "course" => printable(course),
                "id" => printable(id),
                "x" => short_decimal(texts, centre[0], 1),
                "y" => short_decimal(texts, centre[1], 1),
            )),
        ),
    }
}

/// The message for a control number in conflict, with what it overlaps and the proposal. No wildcard arm.
pub(crate) fn number_conflict_line(texts: &Texts, c: &NumberConflict) -> String {
    let parts: Vec<String> = c
        .conflicts
        .iter()
        .map(|conflict| match conflict {
            Conflict::Symbol(control) => texts.get(
                "number-conflict-symbol",
                Some(&args!("control" => printable(control))),
            ),
            Conflict::Leg(from, to) => texts.get(
                "number-conflict-leg",
                Some(&args!("from" => printable(from), "to" => printable(to))),
            ),
            Conflict::Number(control) => texts.get(
                "number-conflict-number",
                Some(&args!("control" => printable(control))),
            ),
            Conflict::Element(id) => texts.get(
                "number-conflict-element",
                Some(&args!("id" => printable(id))),
            ),
            Conflict::OutsideFrame => texts.plain("number-conflict-outside"),
            Conflict::MapSymbol { line, code, count } => texts.get(
                if *line {
                    "number-conflict-line-symbol"
                } else {
                    "number-conflict-point-symbol"
                },
                Some(&args!("code" => printable(code), "count" => *count)),
            ),
        })
        .collect();
    let rows = &c.rows;
    if !c.searched {
        return texts.get(
            if rows.by_name {
                "note-number-conflict-unsearched"
            } else {
                "note-number-conflict-unsearched-row"
            },
            Some(&args!(
                "course" => printable(&c.course),
                "control" => printable(&c.control),
                "conflicts" => parts.join(", "),
                "base" => printable(&rows.course),
                "n" => rows.part.unwrap_or(0),
                "taken" => yes_no(rows.taken),
                "shared" => yes_no(rows.shared),
            )),
        );
    }
    let proposal = texts.get(
        if c.free {
            "number-proposal-free"
        } else {
            "number-proposal-none"
        },
        Some(&args!(
            "direction" => short_decimal(texts, c.proposal.direction, 1),
            "gap" => short_decimal(texts, c.proposal.gap_mm, 2),
        )),
    );
    if !rows.by_name {
        return texts.get(
            "note-number-conflict-row",
            Some(&args!(
                "course" => printable(&c.course),
                "control" => printable(&c.control),
                "conflicts" => parts.join(", "),
                "proposal" => proposal,
                "base" => printable(&rows.course),
                "n" => rows.part.unwrap_or(0),
                "taken" => yes_no(rows.taken),
                "shared" => yes_no(rows.shared),
                // As the project file writes them, with a point in every language.
                "direction" => format!("{:.1}", c.proposal.direction),
                "gap" => format!("{:.2}", c.proposal.gap_mm),
            )),
        );
    }
    let course = course_option(texts, &c.course);
    let control = control_option(texts, &c.control);
    texts.get(
        "note-number-conflict",
        Some(&args!(
            "option" => format!("{} {}", course.text, control.text),
            "hint" => course.hint + &control.hint,
            "course" => printable(&c.course),
            "control" => printable(&c.control),
            "conflicts" => parts.join(", "),
            "proposal" => proposal,
            "base" => printable(&rows.course),
            "shared" => yes_no(rows.shared),
        )),
    )
}

/// The message for a note of the course reader. No wildcard arm, as for sheet notes.
pub(crate) fn course_note_line(texts: &Texts, note: &CourseNote) -> String {
    match note {
        CourseNote::UnknownElement(name) => texts.get(
            "note-course-unknown-element",
            Some(&args!("name" => printable(name))),
        ),
        CourseNote::Forked { family, variants } => texts.get(
            "note-course-forked",
            Some(&args!(
                "family" => printable(family),
                "variants" => quoted_list(texts, variants),
            )),
        ),
        CourseNote::AlternativeControls(course) => texts.get(
            "note-course-alternative-controls",
            Some(&args!("course" => printable(course))),
        ),
        CourseNote::NotesTruncated => texts.plain("note-course-notes-truncated"),
        CourseNote::WhiteOutLaterInM4 => texts.plain("note-course-white-out"),
        CourseNote::NoDescriptions => texts.plain("note-course-no-descriptions"),
        CourseNote::MapIssueAsStart(code) => texts.get(
            "note-course-map-issue-as-start",
            Some(&args!("code" => printable(code))),
        ),
        CourseNote::Variations(course) => texts.get(
            "note-course-variations-left-out",
            Some(&args!("course" => printable(course))),
        ),
    }
}

/// The message for a note of fitting the course file to the map. No wildcard arm.
pub(crate) fn fit_note_line(texts: &Texts, note: &FitNote) -> String {
    match note {
        FitNote::YUpDetected => texts.plain("note-fit-y-up"),
        FitNote::OrientationAssumed => texts.plain("note-fit-orientation-assumed"),
        FitNote::AxisAgainstFormat { set, .. } => texts.get(
            "note-fit-axis-against-format",
            Some(&args!("set" => match set {
                YAxis::Up => "up",
                YAxis::Down => "down",
            })),
        ),
        FitNote::ScaleUnchecked => texts.plain("note-fit-scale-unchecked"),
        FitNote::GeorefChecked { controls, metres } => texts.get(
            "note-fit-georef-checked",
            Some(&args!(
                "count" => *controls,
                "metres" => texts.decimal(&format!("{metres:.1}")),
            )),
        ),
        FitNote::GeorefSkipped(reason) => {
            let reason = match reason {
                SkipReason::NotGeoreferenced => texts.plain("fit-skip-not-georeferenced"),
                SkipReason::UnsupportedCrs(crs) => texts.get(
                    "fit-skip-unsupported-crs",
                    Some(&args!("crs" => printable(crs))),
                ),
                SkipReason::NoLatLng => texts.plain("fit-skip-no-lat-lng"),
                SkipReason::CheckOff => texts.plain("fit-skip-check-off"),
            };
            texts.get("note-fit-georef-skipped", Some(&args!("reason" => reason)))
        }
        FitNote::GeorefCheckOff => texts.plain("note-fit-georef-check-off"),
        FitNote::PlacedByGeoref(controls) => texts.get(
            "note-fit-placed-by-georef",
            Some(&args!(
                "controls" => printable(&controls.join(", ")),
                "count" => controls.len(),
            )),
        ),
    }
}

/// The message for an entry of the project file that no longer matches the course file. No wildcard arm.
pub(crate) fn stale_line(texts: &Texts, stale: &Stale) -> String {
    match stale {
        Stale::Assignment { course } => texts.get(
            "note-stale-assignment",
            Some(&args!("course" => printable(course))),
        ),
        Stale::Correction { control, scope } => {
            let scope = match scope {
                CorrectionScope::Layout(l) => {
                    texts.get("stale-scope-layout", Some(&args!("name" => printable(l))))
                }
                CorrectionScope::Course(c) => {
                    texts.get("stale-scope-course", Some(&args!("name" => printable(c))))
                }
                CorrectionScope::Part { course, part } => texts.get(
                    "stale-scope-part",
                    Some(&args!("name" => printable(course), "n" => *part)),
                ),
            };
            texts.get(
                "note-stale-correction",
                Some(&args!("control" => printable(control), "scope" => scope)),
            )
        }
        Stale::CorrectionOverridesChangedBase { control } => texts.get(
            "note-stale-changed-base",
            Some(&args!("control" => printable(control))),
        ),
        Stale::Mask { course, mask } => texts.get(
            "note-stale-mask",
            Some(&args!("course" => printable(course), "mask" => printable(mask))),
        ),
        Stale::VariationRow {
            table,
            course,
            base,
        } => texts.get(
            "note-stale-variation-row",
            Some(&args!(
                "table" => table.to_string(),
                "course" => printable(course),
                "base" => printable(base),
            )),
        ),
        Stale::VariationsOnPlainCourse { course } => texts.get(
            "note-stale-variations",
            Some(&args!("course" => printable(course))),
        ),
    }
}

/// Why a logo is left out, in the program language. Details from the operating system, the
/// image decoder or the SVG check stay as they come (ADR 0024). No wildcard arm: a new reason
/// does not compile until it has a text.
pub(crate) fn logo_skip_reason(
    texts: &Texts,
    file: Option<&Path>,
    reason: &LogoSkipReason,
) -> String {
    use LogoSkipReason::*;
    let file = file.map_or_else(String::new, |f| printable(&f.display().to_string()));
    let with_file = |id: &str| texts.get(id, Some(&args!("file" => file.clone())));
    let with_detail = |id: &str, name: &str, detail: &str| {
        let mut a = args!("file" => file.clone());
        a.set(name.to_string(), printable(detail));
        texts.get(id, Some(&a))
    };
    let with_size = |id: &str, width: u32, height: u32| {
        texts.get(
            id,
            Some(&args!(
                "file" => file.clone(),
                "width" => width.to_string(),
                "height" => height.to_string(),
            )),
        )
    };
    match reason {
        NeedsFileAndWidth => texts.plain("logo-reason-needs-file-and-width"),
        NotFound => with_file("logo-reason-not-found"),
        Unreadable { error } => with_detail("logo-reason-unreadable", "error", error),
        NotAFile => with_file("logo-reason-not-a-file"),
        FileTooLarge => with_file("logo-reason-file-too-large"),
        UnknownFormat => with_file("logo-reason-unknown-format"),
        TooManyPixels { width, height } => {
            with_size("logo-reason-too-many-pixels", *width, *height)
        }
        TooWideOrHigh { width, height } => with_size("logo-reason-too-wide", *width, *height),
        Undecodable { error } => with_detail("logo-reason-undecodable", "error", error),
        DecoderLimit => with_file("logo-reason-decoder-limit"),
        SvgNotUtf8 => with_file("logo-reason-svg-not-utf8"),
        SvgUnreadable { error } => with_detail("logo-reason-svg-unreadable", "error", error),
        SvgUnsupported { what } => with_detail("logo-reason-svg-unsupported", "detail", what),
        SvgTooComplex { what } => with_detail("logo-reason-svg-too-complex", "detail", what),
        CannotSize => with_file("logo-reason-cannot-size"),
        PixelBudget => with_file("logo-reason-pixel-budget"),
        SvgBudget => with_file("logo-reason-svg-budget"),
    }
}

/// How an SVG logo is drawn simpler, in the program language.
pub(crate) fn logo_simplification(texts: &Texts, reason: LogoSimplification) -> String {
    texts.plain(match reason {
        LogoSimplification::Gradient => "logo-simplified-gradient",
        LogoSimplification::Pattern => "logo-simplified-pattern",
        LogoSimplification::Opacity => "logo-simplified-opacity",
        LogoSimplification::Dashes => "logo-simplified-dashes",
        LogoSimplification::Image => "logo-simplified-image",
        LogoSimplification::Text => "logo-simplified-text",
        LogoSimplification::ClipPath => "logo-simplified-clip-path",
    })
}

/// The notes of a print report, without the summary and the reminder. `explicit_orientation`:
/// the orientation was chosen, so trying the other one is worth a hint. `in_layout`: the page is
/// a layout's sheet, so the overflow warning also points at `centre_map_mm` and `crop`.
pub(crate) fn print_notes(
    texts: &Texts,
    report: &PrintReport,
    paper: Paper,
    explicit_orientation: bool,
    kind: MapKind,
    in_layout: bool,
) -> Vec<String> {
    ops::note::print_notes(report, paper, explicit_orientation, kind, in_layout)
        .iter()
        .map(|n| print_note_line(texts, n))
        .collect()
}

/// The message of one note of the import of the map file; `mapped_percent` is the share that mapped.
pub(crate) fn import_note_line(
    texts: &Texts,
    note: &freemapper_print::omap::ImportNote,
    mapped_percent: Option<u32>,
) -> String {
    let info = note.severity == freemapper_print::omap::ImportSeverity::Info;
    import_text::import_message(
        texts,
        note.code,
        &note.symbols,
        note.count,
        mapped_percent,
        info,
    )
}

/// The message for one note of a print report. No wildcard arm.
pub(crate) fn print_note_line(texts: &Texts, note: &ops::note::PrintNote) -> String {
    use ops::note::PrintNote as P;
    match note {
        P::NonStandardScale { print_scale, kind } => texts.get(
            // A free scale below the base number enlarges the symbols by the formula; the standard's
            // reductions (and any scale above the base) keep the base size.
            if freemapper_print::scale::standard_enlargement(*kind, *print_scale)
                .is_some_and(|enlargement| enlargement > 1.0)
            {
                "warning-non-standard-scale-enlarged"
            } else {
                "warning-non-standard-scale"
            },
            Some(&args!(
                "print_scale" => print_scale.to_string(),
                "kind" => texts.plain(kind_word_id(*kind)),
                "base_scale" => kind.base_scale().to_string(),
            )),
        ),
        P::Overflow {
            x_mm,
            y_mm,
            paper,
            explicit_orientation,
            kind,
            print_scale,
            in_layout,
        } => {
            let cut = cut_text(texts, *x_mm, *y_mm);
            let mut hints = Vec::new();
            if matches!(paper, Paper::A6 | Paper::A5 | Paper::A4) {
                hints.push(texts.plain("hint-paper-a3"));
            }
            // Auto already took the orientation that cuts off less.
            if *explicit_orientation {
                hints.push(texts.plain("hint-other-orientation"));
            }
            // The next larger allowed number shrinks the map on the page.
            match freemapper_print::scale::allowed_scales(*kind)
                .into_iter()
                .find(|&s| s > *print_scale)
            {
                Some(next) => {
                    let id = if is_standard(*kind, next) {
                        "hint-scale-example"
                    } else {
                        "hint-scale-example-non-standard"
                    };
                    hints.push(texts.get(id, Some(&args!("next" => next.to_string()))));
                }
                None => hints.push(texts.plain("hint-scale-larger")),
            }
            let last = hints.pop().unwrap_or_default();
            let mut warning = if hints.is_empty() {
                texts.get(
                    "warning-overflow-single",
                    Some(&args!("cut" => cut, "last" => last)),
                )
            } else {
                texts.get(
                    "warning-overflow",
                    Some(&args!("cut" => cut, "hints" => hints.join(", "), "last" => last)),
                )
            };
            if *in_layout {
                warning.push(' ');
                warning.push_str(&texts.plain("hint-crop"));
            }
            warning
        }
        P::Skipped(count) => texts.get("note-skipped", Some(&args!("count" => *count))),
        P::UnknownType(count) => texts.get("note-unknown-type", Some(&args!("count" => *count))),
        P::Truncated(count) => texts.get("note-truncated", Some(&args!("count" => *count))),
        P::PageLimit(count) => texts.get("note-page-limit", Some(&args!("count" => *count))),
        P::DroppedPattern(count) => {
            texts.get("note-dropped-pattern", Some(&args!("count" => *count)))
        }
        P::SubstitutedFonts(fonts) => {
            let names: Vec<String> = fonts.iter().map(|f| printable(f)).collect();
            texts.get("note-fonts", Some(&args!("names" => names.join(", "))))
        }
        P::MissingGlyphs(glyphs) => {
            let chars: String = glyphs
                .iter()
                .map(|c| printable(&c.to_string()))
                .collect::<Vec<_>>()
                .join(" ");
            texts.get("note-missing-glyphs", Some(&args!("chars" => chars)))
        }
    }
}

impl ops::Notice {
    /// The note in words, with the message the CLI prints: the one conversion the CLI and the MCP server share.
    pub(crate) fn describe(&self, texts: &Texts) -> ops::note::Note {
        let message = match &self.value {
            ops::NoteValue::Sheet(note) => sheet_note_line(texts, note),
            ops::NoteValue::Print(note) => print_note_line(texts, note),
            ops::NoteValue::Import {
                note,
                mapped_percent,
            } => import_note_line(texts, note, *mapped_percent),
            ops::NoteValue::OcdForestSymbols => import_text::forest_message(texts),
            ops::NoteValue::SheetFailed(err) => {
                let message = printable(&format!("{:#}", export_error(texts, err)));
                texts.get("error-line", Some(&args!("message" => message)))
            }
        };
        ops::note::Note {
            kind: self.kind(),
            severity: self.severity(),
            course: self.course.clone(),
            message,
        }
    }
}
