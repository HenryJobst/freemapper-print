// SPDX-License-Identifier: AGPL-3.0-or-later

//! `render`, `frames`, `check` and `export`.

use std::path::Path;

use anyhow::{Context, bail};
use fluent_bundle::FluentArgs;
use freemapper_print::omap::MapDocument;
use freemapper_print::print::{PrintOptions, PrintReport, print_map};
use freemapper_print::scale::MapKind;

use crate::args::{CheckArgs, ExportArgs, FramesArgs, OrientationArg, PaperArg, RenderArgs};
use crate::errors::{op_error, output_error};
use crate::notes::{print_notes, render_note_line, sidecar_note};
use crate::text::Texts;
use crate::words::{code_list, page_word, printable, sheet_lang, variation_count};
use crate::{ops, report};

pub(crate) fn render(texts: &Texts, args: &RenderArgs) -> anyhow::Result<u8> {
    let map = read_map(texts, &args.map)?;
    // What the import of an OCAD file left out comes first, also when the kind cannot be told; an `.omap` has none.
    for note in ops::Notice::imports(&map) {
        eprintln!("{}", note.describe(texts).message);
    }
    let (kind, _) = ops::init::detect_kind(
        &map,
        &args.map,
        args.kind.map(MapKind::from),
        &mut |error| sidecar_note(texts, error),
    )
    .map_err(|e| op_error(texts, e))?;
    // The warning for a forest map needs the kind.
    if let Some(note) = ops::Notice::forest_symbols(&args.map, kind) {
        eprintln!("{}", note.describe(texts).message);
    }
    let parent = match args.out.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    if !parent.is_dir() {
        bail!(texts.get(
            "error-out-folder-missing",
            Some(&args!("path" => parent.display().to_string()))
        ));
    }
    if same_file(&args.map, &args.out) {
        bail!(texts.get(
            "error-out-is-map",
            Some(&args!("path" => args.map.display().to_string()))
        ));
    }
    // A training view leaves objects out of the map before it is drawn (ADR 0071); `render` has no layout, so no
    // north lines are generated and there is nothing else to switch off.
    let view = if args.view.is_empty() {
        freemapper_print::omap::View::default()
    } else {
        freemapper_print::omap::View::parse(&args.view.join("+")).map_err(|error| {
            op_error(
                texts,
                ops::OpError::BadView {
                    text: args.view.join("+"),
                    error,
                },
            )
        })?
    };
    let colours = freemapper_print::omap::SymbolColours::of(&map.symbol_set);
    let map = freemapper_print::sheet::without_view(std::borrow::Cow::Owned(map), &view, &colours)
        .into_owned();
    let options = PrintOptions {
        print_scale: args.scale,
        kind,
        paper: args.paper.into(),
        page_mm: None,
        orientation: args.orientation.into(),
        centre: None,
        show_sheet_objects: args.show_sheet_objects,
        frame_margin_mm: None,
    };
    let title = args
        .map
        .file_stem()
        .map_or_else(|| "map".into(), |s| s.to_string_lossy().into_owned());
    // Library errors keep their English text for now (ADR 0024); the lead-in is translated.
    let (pdf, report, footer_notes) = print_map(&map, &options, &title, sheet_lang(texts))
        .with_context(|| texts.plain("error-print"))?;
    freemapper_print::output::write_pdf_file(&args.out, &pdf)
        .map_err(|e| output_error(texts, &e))?;
    let mut lines = report_lines(
        texts,
        &report,
        args.paper,
        args.orientation,
        kind,
        map.georef.scale_denominator,
        &args.out,
    );
    // The footer notes go before the closing reminder.
    let reminder = lines.pop();
    lines.extend(footer_notes.iter().map(|n| render_note_line(texts, n)));
    lines.extend(reminder);
    for line in lines {
        eprintln!("{line}");
    }
    Ok(0)
}

pub(crate) fn read_map(texts: &Texts, path: &Path) -> anyhow::Result<MapDocument> {
    ops::read_map(path).map_err(|e| op_error(texts, e))
}

/// The lines about one sheet: the first line (message `id` with `keys`, the page size, scales and factors), then
/// its notes.
pub(crate) fn sheet_lines(
    texts: &Texts,
    id: &str,
    keys: &[(&'static str, String)],
    sheet: &ops::Sheet,
) -> Vec<String> {
    let mut lines = vec![summary_line(texts, id, keys, &sheet.print, sheet.map_scale)];
    lines.extend(sheet.notes.iter().map(|n| n.describe(texts).message));
    lines
}

/// What `check` prints for one sheet. A sheet that cannot be drawn gives its error line.
pub(crate) fn check_lines(texts: &Texts, sheet: &ops::check::SheetCheck) -> Vec<String> {
    match sheet {
        ops::check::SheetCheck::Drawn(s) => match &s.course {
            Some(course) => sheet_lines(
                texts,
                "check-course-summary",
                &[
                    ("course", printable(course)),
                    ("layout", printable(&s.layout)),
                ],
                s,
            ),
            None => sheet_lines(
                texts,
                "check-summary",
                &[("layout", printable(&s.layout))],
                s,
            ),
        },
        ops::check::SheetCheck::Failed { error, .. } => vec![error.describe(texts).message],
    }
}

/// Prints `value` as the one JSON document of `--json` on stdout.
pub(crate) fn print_json<T: serde::Serialize>(value: &T) -> anyhow::Result<()> {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, value)?;
    writeln!(out)?;
    out.flush()?;
    Ok(())
}

/// Prints the lines of `sheets` and returns how many of them need a look.
pub(crate) fn print_checks(texts: &Texts, sheets: &[ops::check::SheetCheck]) -> usize {
    let mut with_notes = 0;
    for sheet in sheets {
        for line in check_lines(texts, sheet) {
            eprintln!("{line}");
        }
        with_notes += usize::from(sheet.needs_attention());
    }
    with_notes
}

/// `frames`: one layout per paper frame of the map that no layout prints yet (ADR 0079).
pub(crate) fn frames(texts: &Texts, args: &FramesArgs) -> anyhow::Result<u8> {
    let result = ops::frames::frames(&ops::frames::FramesArgs {
        project: args.project.clone(),
        dry_run: args.dry_run,
    })
    .map_err(|e| op_error(texts, e))?;
    if result.found == 0 && result.skipped == 0 {
        eprintln!("{}", texts.plain("frames-none"));
        return Ok(0);
    }
    for layout in &result.added {
        let page = layout.portrait_mm();
        eprintln!(
            "{}",
            texts.get(
                if args.dry_run {
                    "frames-would-add"
                } else {
                    "frames-added"
                },
                Some(&args!(
                    "layout" => layout.id.clone(),
                    "width" => page.0,
                    "height" => page.1,
                    "scale" => result.map_scale,
                )),
            )
        );
    }
    if !result.present.is_empty() {
        eprintln!(
            "{}",
            texts.get(
                "frames-present",
                Some(&args!("layouts" => result.present.join(", "))),
            )
        );
    }
    if result.skipped > 0 {
        eprintln!(
            "{}",
            texts.get("frames-skipped", Some(&args!("count" => result.skipped)))
        );
    }
    Ok(0)
}

/// The document of `check --json`: the whole result, with no limit on the lists (the MCP server cuts at 200).
pub(crate) fn check_document(
    texts: &Texts,
    result: &ops::check::CheckResult,
) -> report::Versioned<report::CheckOut> {
    report::Versioned::new(report::check_out(
        texts,
        result,
        report::NO_LIMIT,
        report::NO_LIMIT,
    ))
}

/// The document of `export --json`, without limits.
pub(crate) fn export_document(
    texts: &Texts,
    result: &ops::export::ExportResult,
) -> report::Versioned<report::ExportOut> {
    report::Versioned::new(report::export_out(
        texts,
        result,
        report::NO_LIMIT,
        report::NO_LIMIT,
    ))
}

/// `check`: without a course file every layout; with one, the notes of the file once, then every course on its
/// layout, then every layout sheet without a course, as `export --layout` writes it (ruling R40). Exit code 1
/// when the file, a course or a layout sheet has notes that count.
pub(crate) fn check(texts: &Texts, args: &CheckArgs) -> anyhow::Result<u8> {
    let result = ops::check::check(&ops::check::CheckArgs {
        project: args.project.clone(),
    })
    .map_err(|e| op_error(texts, e))?;
    if args.json {
        let doc = check_document(texts, &result);
        let needs_attention = doc.body.needs_attention;
        print_json(&doc)?;
        return Ok(u8::from(needs_attention));
    }
    for note in &result.map_file {
        eprintln!("{}", note.describe(texts).message);
    }
    let map_notes = result.map_file_needs_attention();
    let Some(file_notes) = &result.course_file else {
        let total = result.layouts.len();
        let with_notes = print_checks(texts, &result.layouts);
        if map_notes {
            eprintln!("{}", texts.plain("check-map-file-notes"));
        }
        if with_notes == 0 && !map_notes {
            // Info notes of the map file do not count, but "no notes" would follow them as a contradiction.
            let id = if result.map_file.is_empty() {
                "check-clean"
            } else {
                "check-clean-info-only"
            };
            eprintln!("{}", texts.get(id, Some(&args!("count" => total))));
            return Ok(0);
        }
        if with_notes == 0 {
            return Ok(1);
        }
        eprintln!(
            "{}",
            texts.get(
                "check-with-notes",
                Some(&args!("count" => with_notes, "total" => total))
            )
        );
        return Ok(1);
    };
    for note in file_notes {
        eprintln!("{}", note.describe(texts).message);
    }
    for line in variation_lines(texts, &result.variations) {
        eprintln!("{line}");
    }
    let file_notes = result.course_file_needs_attention();
    let total = result.courses.len();
    let with_notes = print_checks(texts, &result.courses);
    let layouts = result.layouts.len();
    let layouts_with_notes = print_checks(texts, &result.layouts);
    if file_notes {
        eprintln!("{}", texts.plain("check-course-file-notes"));
    }
    if map_notes {
        eprintln!("{}", texts.plain("check-map-file-notes"));
    }
    if with_notes == 0 && layouts_with_notes == 0 && !file_notes && !map_notes {
        let id = if result.map_file.is_empty() {
            "check-courses-clean"
        } else {
            "check-courses-clean-info-only"
        };
        eprintln!(
            "{}",
            texts.get(id, Some(&args!("count" => total, "layouts" => layouts)))
        );
        Ok(0)
    } else if with_notes == 0 && layouts_with_notes == 0 && !file_notes {
        // Only the map file has notes; the line above says so, and "0 of N courses" would contradict it.
        Ok(1)
    } else {
        eprintln!(
            "{}",
            texts.get(
                "check-courses-with-notes",
                Some(&args!(
                    "count" => with_notes,
                    "total" => total,
                    "layouts" => layouts,
                    "layouts_with_notes" => layouts_with_notes,
                ))
            )
        );
        Ok(1)
    }
}

/// One line per course with forks or loops for `check`: how many variations it has, which print and its first
/// codes.
pub(crate) fn variation_lines(
    texts: &Texts,
    variations: &[freemapper_print::variations::CourseVariations],
) -> Vec<String> {
    variations
        .iter()
        .map(|v| {
            let (count, saturated) = variation_count(v.count);
            let printed = if v.chosen.is_empty() {
                texts.plain("check-variations-none")
            } else {
                code_list(&v.chosen)
            };
            texts.get(
                "check-variations",
                Some(&args!(
                    "course" => printable(&v.course),
                    "count" => count,
                    "saturated" => saturated,
                    "printed" => printed,
                    "codes" => code_list(&v.first_codes),
                )),
            )
        })
        .collect()
}

/// The lines about a page `export` drew.
pub(crate) fn export_page_lines(
    texts: &Texts,
    mode: ops::export::ExportMode,
    page: &ops::export::ExportedPage,
) -> Vec<String> {
    use ops::export::ExportMode;
    let sheet = &page.sheet;
    let course_keys = |out: String| {
        [
            ("out", out),
            (
                "course",
                printable(sheet.course.as_deref().unwrap_or_default()),
            ),
            ("layout", printable(&sheet.layout)),
            ("page", page.page.to_string()),
        ]
    };
    match mode {
        ExportMode::Layouts => sheet_lines(
            texts,
            "report-summary",
            &[("out", page.path.display().to_string())],
            sheet,
        ),
        ExportMode::Courses if page.sides.is_some() => {
            let mut lines = sheet_lines(
                texts,
                "report-course-page",
                &course_keys(String::new()),
                sheet,
            );
            // The file is named once, in front of its first page.
            if let Some([front, back]) = page.sides.as_ref().filter(|_| page.page == 1) {
                let args = args!(
                    "out" => page.path.display().to_string(),
                    "front" => printable(front),
                    "back" => printable(back),
                );
                lines.insert(0, texts.get("report-flip-pair", Some(&args)));
            }
            lines
        }
        ExportMode::Courses => sheet_lines(
            texts,
            "report-course-summary",
            &course_keys(page.path.display().to_string()),
            sheet,
        ),
        ExportMode::SingleFile => sheet_lines(
            texts,
            "report-course-page",
            &course_keys(String::new()),
            sheet,
        ),
    }
}

/// `export`: each page's lines as soon as it is written, then the single file and the reminder to print at
/// actual size.
pub(crate) fn export(texts: &Texts, args: &ExportArgs) -> anyhow::Result<u8> {
    use ops::export::ExportProgress;
    let result = ops::export::export(
        &ops::export::ExportArgs {
            project: args.project.clone(),
            layouts: args.layout.clone(),
            courses: args.course.clone(),
            sheets: Vec::new(),
            variants: args.variant.clone(),
            single_file: args.single_file,
            out_dir: args.out_dir.clone(),
            views: args.view.clone(),
        },
        &mut |progress| {
            if args.json {
                // The document comes once, at the end; no progress lines.
                return std::ops::ControlFlow::Continue(());
            }
            match progress {
                ExportProgress::MapFileNotes(notes) => {
                    for note in notes {
                        eprintln!("{}", note.describe(texts).message);
                    }
                }
                ExportProgress::CourseFileNotes(notes) => {
                    for note in notes {
                        eprintln!("{}", note.describe(texts).message);
                    }
                }
                ExportProgress::Page { mode, page } => {
                    for line in export_page_lines(texts, mode, page) {
                        eprintln!("{line}");
                    }
                }
            }
            std::ops::ControlFlow::Continue(())
        },
    )
    .map_err(|e| op_error(texts, e))?;
    if args.json {
        print_json(&export_document(texts, &result))?;
        return Ok(0);
    }
    if result.mode != ops::export::ExportMode::Layouts && result.pages.is_empty() {
        // Every course was left out by the reader: nothing to write, not even an empty PDF.
        eprintln!("{}", texts.plain("note-no-courses-to-export"));
        return Ok(0);
    }
    if result.mode == ops::export::ExportMode::SingleFile
        && let Some(file) = result.files.first()
    {
        eprintln!(
            "{}",
            texts.get(
                "report-single-file",
                Some(&args!(
                    "out" => file.path.display().to_string(),
                    "count" => result.pages.len(),
                ))
            )
        );
    }
    eprintln!("{}", texts.plain("reminder-actual-size"));
    Ok(0)
}

/// True when `out` names the same file as `map`, even through links or `..`.
pub(crate) fn same_file(map: &Path, out: &Path) -> bool {
    let Ok(map) = map.canonicalize() else {
        return false;
    };
    if out.canonicalize().is_ok_and(|out| out == map) {
        return true;
    }
    let parent = match out.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    match (parent.canonicalize(), out.file_name()) {
        (Ok(parent), Some(name)) => parent.join(name) == map,
        _ => false,
    }
}

/// The first line about a printed page: message `id` with `keys` (the PDF path, the layout id, the course)
/// and the page size, scales and factors.
pub(crate) fn summary_line(
    texts: &Texts,
    id: &str,
    keys: &[(&'static str, String)],
    report: &ops::PrintFacts,
    map_scale: u32,
) -> String {
    let (w, h) = report.page_mm;
    let orientation = texts.plain(if w > h {
        "word-landscape"
    } else {
        "word-portrait"
    });
    let mut a = args!(
        "paper" => page_word(report.page_mm),
        "orientation" => orientation,
        "print_scale" => report.print_scale.to_string(),
        "map_scale" => map_scale.to_string(),
        "geometry" => texts.decimal(&format!("{:.3}", report.geometry_factor)),
        "symbol" => texts.decimal(&format!("{:.3}", report.symbol_factor)),
    );
    for (key, value) in keys {
        a.set(*key, value.clone());
    }
    texts.get(id, Some(&a))
}

/// The messages for a finished print, in the order they appear on stderr.
pub(crate) fn report_lines(
    texts: &Texts,
    report: &PrintReport,
    paper: PaperArg,
    orientation_arg: OrientationArg,
    kind: MapKind,
    map_scale: u32,
    out: &Path,
) -> Vec<String> {
    let mut lines = vec![summary_line(
        texts,
        "report-summary",
        &[("out", out.display().to_string())],
        &ops::PrintFacts::from(report),
        map_scale,
    )];
    lines.extend(print_notes(
        texts,
        report,
        paper.into(),
        orientation_arg != OrientationArg::Auto,
        kind,
        false,
    ));
    lines.push(texts.plain("reminder-actual-size"));
    lines
}
