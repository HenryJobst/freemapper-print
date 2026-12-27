// SPDX-License-Identifier: AGPL-3.0-or-later

//! The results of `check` and `export` as data: what the MCP tools `check_project` and `export_project` return and
//! what `check --json` and `export --json` print (ADR 0085). The builders take the limits as parameters; the MCP
//! server passes 200, the command line `usize::MAX`.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::ops;
use crate::ops::note::Note;
use crate::text::Texts;
use freemapper_print::print::Paper;

/// The version of the JSON documents of the command line. It rises with every incompatible change.
pub(crate) const JSON_VERSION: u32 = 1;

/// The limit of the command line: nothing is cut.
pub(crate) const NO_LIMIT: usize = usize::MAX;

/// A result with the `version` of its document in front, as `--json` prints it.
#[derive(Serialize)]
pub(crate) struct Versioned<T> {
    pub version: u32,
    #[serde(flatten)]
    pub body: T,
}

impl<T> Versioned<T> {
    pub(crate) fn new(body: T) -> Self {
        Versioned {
            version: JSON_VERSION,
            body,
        }
    }
}

pub(crate) fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// One sheet of `check_project`.
#[derive(Serialize)]
pub(crate) struct SheetOut {
    /// `drawn`, or `failed` when the sheet could not be drawn (its note says why).
    outcome: &'static str,
    course: Option<String>,
    /// The course a part was cut from, as the project file names it (`Gabel` for part 2 of `Gabel A`); `None` for a
    /// whole course.
    #[serde(skip_serializing_if = "Option::is_none")]
    base_course: Option<String>,
    /// The number of the part, from 1; `None` for a whole course.
    #[serde(skip_serializing_if = "Option::is_none")]
    part: Option<u32>,
    layout: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    paper: Option<Paper>,
    #[serde(skip_serializing_if = "Option::is_none")]
    print: Option<ops::PrintFacts>,
    needs_attention: bool,
    /// Where the description box went, for a course with a `[[description_placements]]` row.
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<ops::descriptions::DescriptionPlaced>,
    notes: Vec<Note>,
}

/// The result of `check_project`.
#[derive(Serialize)]
pub(crate) struct CheckOut {
    map_scale: u32,
    /// A note other than info, or a sheet that could not be drawn: the CLI's `check` exits with 1.
    pub(crate) needs_attention: bool,
    /// What the import of the map file left out (an OCAD file, ADR 0087); left out for an `.omap`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    map_file: Vec<Note>,
    /// The notes of the course file as a whole; `None` without a course file.
    course_file: Option<Vec<Note>>,
    /// The first sheets of the courses, then of the layouts without a course, the limit in all.
    courses: Vec<SheetOut>,
    layouts: Vec<SheetOut>,
    /// The courses with forks or loops: their number of variations, first codes and the codes that print. The first
    /// ones up to the sheet limit.
    variations: Vec<freemapper_print::variations::CourseVariations>,
    /// How many courses with forks or loops were left out past the limit.
    #[serde(skip_serializing_if = "is_zero")]
    more_variations: usize,
    /// How many sheets were left out past the limit.
    #[serde(skip_serializing_if = "is_zero")]
    more_sheets: usize,
    /// How many of the sheets left out need attention.
    #[serde(skip_serializing_if = "is_zero")]
    more_sheets_needing_attention: usize,
    /// How many notes were left out past the limit.
    #[serde(skip_serializing_if = "is_zero")]
    more: usize,
}

/// One PDF that `export_project` wrote.
#[derive(Serialize)]
pub(crate) struct FileOut {
    path: PathBuf,
    /// The size of the file; `None` when it could not be read back.
    bytes: Option<u64>,
    /// The course on the sheet; left out for a layout without a course and for the single file.
    #[serde(skip_serializing_if = "Option::is_none")]
    course: Option<String>,
    /// The course a part was cut from, as the project file names it (`Gabel` for part 2 of `Gabel A`); `None` for a
    /// whole course.
    #[serde(skip_serializing_if = "Option::is_none")]
    base_course: Option<String>,
    /// The number of the part, from 1; `None` for a whole course.
    #[serde(skip_serializing_if = "Option::is_none")]
    part: Option<u32>,
    /// The page of the course in a PDF that has a part on the front and a part on the back; each has its entry in
    /// `files`. Left out for a file with one sheet.
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<usize>,
    /// The layout of the sheet; left out for the single file, whose pages may use several.
    #[serde(skip_serializing_if = "Option::is_none")]
    layout: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    paper: Option<Paper>,
    #[serde(skip_serializing_if = "Option::is_none")]
    print: Option<ops::PrintFacts>,
    /// The number of pages of the single file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pages: Option<usize>,
}

/// The result of `export_project`.
#[derive(Serialize)]
pub(crate) struct ExportOut {
    out_dir: PathBuf,
    /// The files written, at most the limit, in the order written.
    files: Vec<FileOut>,
    /// How many files were written past the limit.
    #[serde(skip_serializing_if = "is_zero")]
    more_files: usize,
    /// The notes of the map file's import (an OCAD file), then those of the course file, then those of each sheet
    /// in the order drawn.
    notes: Vec<Note>,
    /// How many notes were left out past the limit.
    #[serde(skip_serializing_if = "is_zero")]
    more: usize,
    /// The reminder to print at actual size; left out when nothing was written.
    #[serde(skip_serializing_if = "Option::is_none")]
    reminder: Option<String>,
    /// Why nothing was written, when the course file has no course to export.
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

/// `path` as an absolute path, joined with the working folder when it is relative. The path need not exist.
fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

pub(crate) fn export_out(
    texts: &Texts,
    result: &ops::export::ExportResult,
    max_files: usize,
    max_notes: usize,
) -> ExportOut {
    use ops::export::ExportMode;
    let bytes = |path: &Path| {
        result
            .files
            .iter()
            .find(|f| f.path == path)
            .and_then(|f| f.bytes)
    };
    let files = match result.mode {
        ExportMode::SingleFile => result
            .files
            .iter()
            .map(|f| FileOut {
                path: absolute(&f.path),
                bytes: f.bytes,
                course: None,
                base_course: None,
                part: None,
                page: None,
                layout: None,
                paper: None,
                print: None,
                pages: Some(result.pages.iter().filter(|p| p.path == f.path).count()),
            })
            .collect(),
        ExportMode::Courses | ExportMode::Layouts => result
            .pages
            .iter()
            .map(|p| FileOut {
                path: absolute(&p.path),
                bytes: bytes(&p.path),
                course: p.sheet.course.clone(),
                base_course: p.sheet.base_course.clone(),
                part: p.sheet.part,
                page: p.sides.is_some().then_some(p.page),
                layout: Some(p.sheet.layout.clone()),
                paper: p.sheet.paper,
                print: Some(p.sheet.print),
                pages: None,
            })
            .collect(),
    };
    let mut file_budget = NoteBudget::new(max_files);
    let files = file_budget.take(files);
    let mut budget = NoteBudget::new(max_notes);
    let mut notes = budget.describe(texts, &result.map_file);
    notes.extend(
        result
            .course_file
            .as_ref()
            .map(|n| budget.describe(texts, n))
            .unwrap_or_default(),
    );
    for page in &result.pages {
        notes.extend(budget.describe(texts, &page.sheet.notes));
    }
    let written = !result.files.is_empty();
    ExportOut {
        out_dir: absolute(&result.out_dir),
        files,
        more_files: file_budget.cut,
        notes,
        more: budget.cut,
        reminder: written.then(|| texts.plain("reminder-actual-size")),
        message: (!written && result.mode != ExportMode::Layouts)
            .then(|| texts.plain("note-no-courses-to-export")),
    }
}

/// Keeps at most a fixed number of notes (or files) over several lists and counts the rest.
pub(crate) struct NoteBudget {
    left: usize,
    pub(crate) cut: usize,
}

impl NoteBudget {
    pub(crate) fn new(max: usize) -> Self {
        NoteBudget { left: max, cut: 0 }
    }

    /// The first items of `items` that still fit.
    pub(crate) fn take<T>(&mut self, mut items: Vec<T>) -> Vec<T> {
        if items.len() > self.left {
            self.cut += items.len() - self.left;
            items.truncate(self.left);
        }
        self.left -= items.len();
        items
    }

    /// The notes in words, as many as still fit.
    pub(crate) fn describe(&mut self, texts: &Texts, notices: &[ops::Notice]) -> Vec<Note> {
        let kept = self.take(notices.iter().collect());
        kept.into_iter().map(|n| n.describe(texts)).collect()
    }
}

pub(crate) fn sheet_out(
    texts: &Texts,
    budget: &mut NoteBudget,
    sheet: &ops::check::SheetCheck,
) -> SheetOut {
    let needs_attention = sheet.needs_attention();
    match sheet {
        ops::check::SheetCheck::Drawn(s) => SheetOut {
            outcome: "drawn",
            course: s.course.clone(),
            base_course: s.base_course.clone(),
            part: s.part,
            layout: s.layout.clone(),
            paper: s.paper,
            print: Some(s.print),
            needs_attention,
            description: s.description,
            notes: budget.describe(texts, &s.notes),
        },
        ops::check::SheetCheck::Failed {
            course,
            base_course,
            part,
            layout,
            error,
        } => SheetOut {
            outcome: "failed",
            course: course.clone(),
            base_course: base_course.clone(),
            part: *part,
            layout: layout.clone(),
            paper: None,
            print: None,
            needs_attention,
            description: None,
            notes: budget.describe(texts, std::slice::from_ref(error)),
        },
    }
}

/// The result of `check_project` with at most `max_sheets` sheets and `max_notes` notes; `needs_attention` covers every sheet.
pub(crate) fn check_out(
    texts: &Texts,
    result: &ops::check::CheckResult,
    max_sheets: usize,
    max_notes: usize,
) -> CheckOut {
    let mut budget = NoteBudget::new(max_notes);
    let mut sheets = NoteBudget::new(max_sheets);
    let map_file = budget.describe(texts, &result.map_file);
    let course_file = result
        .course_file
        .as_ref()
        .map(|notes| budget.describe(texts, notes));
    let mut described = |list: &[ops::check::SheetCheck]| -> Vec<SheetOut> {
        sheets
            .take(list.iter().collect())
            .into_iter()
            .map(|s| sheet_out(texts, &mut budget, s))
            .collect()
    };
    let courses = described(&result.courses);
    let layouts = described(&result.layouts);
    let more_sheets_needing_attention = result.courses[courses.len()..]
        .iter()
        .chain(&result.layouts[layouts.len()..])
        .filter(|s| s.needs_attention())
        .count();
    CheckOut {
        map_scale: result.map_scale,
        needs_attention: result.course_file_needs_attention()
            || result.map_file_needs_attention()
            || result
                .courses
                .iter()
                .chain(&result.layouts)
                .any(|s| s.needs_attention()),
        map_file,
        course_file,
        courses,
        layouts,
        variations: result.variations.iter().take(max_sheets).cloned().collect(),
        more_variations: result.variations.len().saturating_sub(max_sheets),
        more_sheets: sheets.cut,
        more_sheets_needing_attention,
        more: budget.cut,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::note::Notice;
    use crate::text::Lang;
    use freemapper_print::sheet::SheetNote;

    fn many_notes(count: usize) -> ops::check::CheckResult {
        ops::check::CheckResult {
            map_scale: 15000,
            map_file: Vec::new(),
            course_file: Some(
                (0..count)
                    .map(|_| {
                        Notice::sheet(
                            None,
                            SheetNote::DescriptionOmitted {
                                course: "A".to_string(),
                            },
                        )
                    })
                    .collect(),
            ),
            courses: Vec::new(),
            layouts: Vec::new(),
            variations: Vec::new(),
        }
    }

    #[test]
    fn json_has_no_more_fields_beyond_200() {
        let texts = Texts::for_agent(&Lang::english());
        let result = many_notes(250);
        // The command line passes no limit: every note is there and nothing counts the rest.
        let all = serde_json::to_value(Versioned::new(check_out(
            &texts,
            &result,
            usize::MAX,
            usize::MAX,
        )))
        .unwrap();
        assert_eq!(all["version"], 1, "{all}");
        assert_eq!(all["course_file"].as_array().unwrap().len(), 250);
        for field in ["more", "more_sheets", "more_sheets_needing_attention"] {
            assert!(all.get(field).is_none(), "{field}: {all}");
        }
        // The MCP limit of 200 cuts and counts, as before.
        let capped = serde_json::to_value(check_out(&texts, &result, 200, 200)).unwrap();
        assert_eq!(capped["course_file"].as_array().unwrap().len(), 200);
        assert_eq!(capped["more"], 50, "{capped}");
        assert!(capped.get("version").is_none(), "{capped}");
    }

    #[test]
    fn export_notes_are_cut_at_200_for_mcp_and_whole_on_the_command_line() {
        let texts = Texts::for_agent(&Lang::english());
        let notices = |count: usize| -> Vec<Notice> {
            (0..count)
                .map(|_| {
                    Notice::sheet(
                        None,
                        SheetNote::DescriptionOmitted {
                            course: "A".to_string(),
                        },
                    )
                })
                .collect()
        };
        let result = ops::export::ExportResult {
            mode: ops::export::ExportMode::Courses,
            out_dir: PathBuf::from("out"),
            map_file: Vec::new(),
            course_file: Some(notices(250)),
            pages: Vec::new(),
            files: Vec::new(),
        };
        let capped = serde_json::to_value(export_out(&texts, &result, 200, 200)).unwrap();
        assert_eq!(capped["notes"].as_array().unwrap().len(), 200, "{capped}");
        assert_eq!(capped["more"], 50, "{capped}");
        let all = serde_json::to_value(Versioned::new(export_out(
            &texts,
            &result,
            usize::MAX,
            usize::MAX,
        )))
        .unwrap();
        assert_eq!(all["notes"].as_array().unwrap().len(), 250, "{all}");
        for field in ["more", "more_files"] {
            assert!(all.get(field).is_none(), "{field}: {all}");
        }
        // Nothing written: no reminder, and the message says why.
        assert!(
            all.get("reminder").is_none() && all["message"].is_string(),
            "{all}"
        );
    }
}
