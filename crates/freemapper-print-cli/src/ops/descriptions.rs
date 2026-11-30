// SPDX-License-Identifier: AGPL-3.0-or-later

//! `descriptions`: the placement of the control description of a course (`[[description_placements]]`). `list`
//! draws the sheets and says where each description box went, `set` writes a row, and `accept` freezes the spot
//! the automatic found as a fixed row.

use std::path::{Path, PathBuf};

use freemapper_print::courses::layout_for;
use freemapper_print::export::course_sheet_report;
use freemapper_print::project::ElementKind;
use freemapper_print::project::{
    self, Anchor, AnchorTarget, Corner, DescriptionAt, DescriptionFallback, DescriptionPlacement,
    MAX_DESCRIPTION_CELL_MM, MIN_DESCRIPTION_CELL_MM,
};
use freemapper_print::render::page::PaperBox;
use freemapper_print::sheet::{
    DESCRIPTION_ID, DescriptionResult, LogoCache, SheetNote, layout_elements,
};
use serde::Serialize;

pub use freemapper_print::project::Change;

use super::edit::edit_error;
use super::masks::find_course;
use super::{Notice, OpError, load_project, read_courses, read_map};

/// Where a description goes, as `set` takes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AtSpec {
    /// The program looks for a free spot.
    Auto,
    /// An anchor of the person's choice.
    Fixed(Anchor),
}

impl From<AtSpec> for DescriptionAt {
    fn from(at: AtSpec) -> Self {
        match at {
            AtSpec::Auto => DescriptionAt::Auto,
            AtSpec::Fixed(a) => DescriptionAt::Fixed(a),
        }
    }
}

/// `--at`: `auto`, or `CORNER:X,Y` or `CORNER:X,Y:page|frame` (page by default); the offsets are mm inward from the
/// corner. A hyphen may stand for the underscore of a corner name. `None` when the text is neither.
pub fn parse_at(text: &str) -> Option<AtSpec> {
    let text = text.trim();
    if text == "auto" {
        return Some(AtSpec::Auto);
    }
    let mut parts = text.split(':');
    let corner = parts.next()?.trim().replace('-', "_");
    let corner: Corner = serde_json::from_value(serde_json::Value::String(corner)).ok()?;
    let (x, y) = parts.next()?.split_once(',')?;
    let offset = [x.trim().parse::<f64>().ok()?, y.trim().parse::<f64>().ok()?];
    let to = match parts.next().map(str::trim) {
        None | Some("page") => AnchorTarget::Page,
        Some("frame" | "map_frame") => AnchorTarget::MapFrame,
        Some(_) => return None,
    };
    if parts.next().is_some() || !offset.iter().all(|v| v.is_finite()) {
        return None;
    }
    Some(AtSpec::Fixed(Anchor {
        to,
        corner,
        offset_mm: offset,
    }))
}

/// What `set` takes. A key left out (`None`) keeps the value the row has, or the default for a new row.
#[derive(Debug, Clone)]
pub struct DescriptionArgs {
    /// The project file or its folder.
    pub project: PathBuf,
    pub course: String,
    pub at: Option<AtSpec>,
    pub fallback: Option<DescriptionFallback>,
    pub cell_mm: Option<f64>,
    /// Work out the row and report it, but write nothing.
    pub dry_run: bool,
}

/// The row `set` or `accept` wrote, or would write with `dry_run`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DescriptionSet {
    /// The project file.
    pub path: PathBuf,
    pub change: Change,
    /// Nothing was written.
    pub dry_run: bool,
    /// The row as the file holds it now.
    pub row: DescriptionPlacement,
}

/// A box on the page in mm, from the top left corner, y down.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RectMm {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectMm {
    fn of(b: PaperBox) -> Self {
        RectMm {
            x: b.min.0,
            y: b.min.1,
            width: b.max.0 - b.min.0,
            height: b.max.1 - b.min.1,
        }
    }
}

/// Where the description box of a sheet ended up, as `check_project` reports it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DescriptionPlaced {
    pub rect_mm: RectMm,
    pub cell_mm: f64,
    /// The program found the spot; `false` for a fixed `at`.
    pub auto: bool,
    /// No spot was free and the box sits where `warn` put it anyway.
    pub fallback: bool,
}

impl From<&DescriptionResult> for DescriptionPlaced {
    fn from(d: &DescriptionResult) -> Self {
        DescriptionPlaced {
            rect_mm: RectMm::of(d.rect),
            cell_mm: d.cell_mm,
            auto: d.auto,
            fallback: d.fallback,
        }
    }
}

/// One course in `list`.
#[derive(Debug, Serialize)]
pub struct DescriptionLine {
    pub course: String,
    /// The project file has a `[[description_placements]]` row for the course; without one the layout's element
    /// decides.
    pub has_row: bool,
    /// The row says `auto`.
    pub at_auto: bool,
    /// The box on the page; `None` without a row and when the box is left out or goes on a back page.
    pub rect_mm: Option<RectMm>,
    pub cell_mm: Option<f64>,
    /// The fallback of the row (`warn` without one).
    pub fallback: DescriptionFallback,
    /// The notes of the sheet that are about the description.
    pub notes: Vec<Notice>,
}

/// Why `accept` took nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// The project has no row for the course.
    NoRow,
    /// The row is fixed already.
    Fixed,
    /// The automatic found no free spot (`warn`, `omit` or `back` came into play).
    NoSpot,
}

/// The id of the description box on a course sheet of `layout`: the layout's first `control_descriptions` element,
/// else the id a placement row draws the box under.
pub(crate) fn box_id(loaded: &project::LoadedProject, layout: &project::LayoutSpec) -> String {
    layout_elements(loaded, layout)
        .find(|e| e.kind == ElementKind::ControlDescriptions)
        .map_or_else(|| DESCRIPTION_ID.to_owned(), |e| e.id.clone())
}

/// Whether the note is about the description box of a course sheet, whose id is `box_id`: its size, place and
/// fallback, and the course controls the box covers.
pub(crate) fn is_description_note(note: &SheetNote, box_id: &str) -> bool {
    match note {
        SheetNote::ElementCoversCourse { element, .. } => element == box_id,
        _ => matches!(
            note,
            SheetNote::NoDescriptionBox { .. }
                | SheetNote::DescriptionBelowStandard { .. }
                | SheetNote::DescriptionBelowMinimum { .. }
                | SheetNote::DescriptionOmitted { .. }
                | SheetNote::DescriptionOnBackPage { .. }
                | SheetNote::DescriptionCoversElement { .. }
                | SheetNote::DescriptionCoversNumber { .. }
                | SheetNote::UnknownDescriptionSymbol { .. }
        ),
    }
}

fn check_cell(cell_mm: Option<f64>) -> Result<(), OpError> {
    match cell_mm {
        Some(c)
            if !(c.is_finite()
                && (MIN_DESCRIPTION_CELL_MM..=MAX_DESCRIPTION_CELL_MM).contains(&c)) =>
        {
            Err(OpError::DescriptionCellValue)
        }
        _ => Ok(()),
    }
}

/// Writes `row`, or only works out what writing it would change.
fn write_row(
    loaded: &project::LoadedProject,
    row: DescriptionPlacement,
    dry_run: bool,
) -> Result<DescriptionSet, OpError> {
    let old = loaded.project.description_placement(&row.course);
    let (row, change) = if dry_run {
        let change = match old {
            None => Change::Added,
            Some(o) if *o == row => Change::Unchanged,
            Some(_) => Change::Changed,
        };
        (row, change)
    } else {
        let (lp, change) = project::set_description_placement(&loaded.path, &row)
            .map_err(|source| edit_error(&loaded.path, source))?;
        let written = lp
            .project
            .description_placement(&row.course)
            .cloned()
            .unwrap_or(row);
        (written, change)
    };
    Ok(DescriptionSet {
        path: loaded.path.clone(),
        change,
        dry_run,
        row,
    })
}

/// Sets the row of `args.course`: its position, fallback and start cell size.
pub fn set(args: &DescriptionArgs) -> Result<DescriptionSet, OpError> {
    let loaded = load_project(&args.project)?;
    let map = read_map(&loaded.map_path())?;
    let Some(courses) = read_courses(&loaded, &map)? else {
        return Err(OpError::DescriptionsNeedCourseFile);
    };
    let course = find_course(&courses, &args.course)?.name.clone();
    check_cell(args.cell_mm)?;
    let mut row = loaded
        .project
        .description_placement(&course)
        .cloned()
        .unwrap_or(DescriptionPlacement {
            course,
            at: DescriptionAt::Auto,
            fallback: DescriptionFallback::default(),
            cell_mm: None,
        });
    if let Some(at) = args.at {
        row.at = at.into();
    }
    if let Some(fallback) = args.fallback {
        row.fallback = fallback;
    }
    if let Some(cell) = args.cell_mm {
        row.cell_mm = Some(cell);
    }
    write_row(&loaded, row, args.dry_run)
}

/// The anchor that holds the box `r` where it is on a page of `page_mm` (width, height): the nearest corner of the
/// page, with the distances from it in mm to 0.001.
pub fn page_anchor(r: PaperBox, (page_w, page_h): (f64, f64)) -> Anchor {
    let left = (r.min.0 + r.max.0) / 2.0 < page_w / 2.0;
    let top = (r.min.1 + r.max.1) / 2.0 < page_h / 2.0;
    // `+ 0.0` turns a rounded -0.0 into 0.0.
    let round = |v: f64| (v * 1000.0).round() / 1000.0 + 0.0;
    Anchor {
        to: AnchorTarget::Page,
        corner: match (top, left) {
            (true, true) => Corner::TopLeft,
            (true, false) => Corner::TopRight,
            (false, true) => Corner::BottomLeft,
            (false, false) => Corner::BottomRight,
        },
        offset_mm: [
            round(if left { r.min.0 } else { page_w - r.max.0 }),
            round(if top { r.min.1 } else { page_h - r.max.1 }),
        ],
    }
}

/// Freezes the spot the automatic found for `course` as a fixed row.
pub fn accept(project: &Path, course: &str) -> Result<DescriptionSet, OpError> {
    accept_with(project, course, false)
}

/// [`accept`], or with `dry_run` only the row it would write.
pub fn accept_with(project: &Path, course: &str, dry_run: bool) -> Result<DescriptionSet, OpError> {
    let loaded = load_project(project)?;
    let map = read_map(&loaded.map_path())?;
    let Some(courses) = read_courses(&loaded, &map)? else {
        return Err(OpError::DescriptionsNeedCourseFile);
    };
    let course = find_course(&courses, course)?;
    let refuse = |reason| OpError::DescriptionNotAccepted {
        course: course.name.clone(),
        reason,
    };
    let Some(old) = loaded.project.description_placement(&course.name) else {
        return Err(refuse(Refusal::NoRow));
    };
    if matches!(old.at, DescriptionAt::Fixed(_)) {
        return Err(refuse(Refusal::Fixed));
    }
    let (_, report) = course_sheet_report(&loaded, &map, &courses, course, &LogoCache::new())
        .map_err(OpError::Export)?;
    let found = report
        .description
        .as_ref()
        .filter(|d| d.auto && !d.fallback)
        .ok_or_else(|| refuse(Refusal::NoSpot))?;
    let anchor = page_anchor(found.rect, report.print.page_mm);
    let row = DescriptionPlacement {
        course: course.name.clone(),
        at: DescriptionAt::Fixed(anchor),
        fallback: old.fallback,
        cell_mm: Some(found.cell_mm),
    };
    write_row(&loaded, row, dry_run)
}

/// Where the description box of each course (of `course` alone, when given) goes, and what the sheet says about it.
pub fn list(project: &Path, course: Option<String>) -> Result<Vec<DescriptionLine>, OpError> {
    let loaded = load_project(project)?;
    let map = read_map(&loaded.map_path())?;
    let Some(courses) = read_courses(&loaded, &map)? else {
        return Err(OpError::DescriptionsNeedCourseFile);
    };
    let wanted: Vec<_> = match &course {
        Some(name) => vec![find_course(&courses, name)?],
        None => courses.event.courses.iter().collect(),
    };
    let logos = LogoCache::new();
    let mut lines = Vec::new();
    for c in wanted {
        let (_, report) =
            course_sheet_report(&loaded, &map, &courses, c, &logos).map_err(OpError::Export)?;
        let row = loaded.project.description_placement(&c.name);
        let id = box_id(&loaded, layout_for(&loaded.project, &c.name).0);
        lines.push(DescriptionLine {
            course: c.name.clone(),
            has_row: row.is_some(),
            at_auto: row.is_some_and(|r| r.at == DescriptionAt::Auto),
            rect_mm: report.description.as_ref().map(|d| RectMm::of(d.rect)),
            cell_mm: report.description.as_ref().map(|d| d.cell_mm),
            fallback: row.map(|r| r.fallback).unwrap_or_default(),
            notes: report
                .notes
                .into_iter()
                .filter(|n| is_description_note(n, &id))
                .map(|n| Notice::sheet(Some(&c.name), n))
                .collect(),
        });
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::viktoriapark_copy;

    fn args(dir: &Path) -> DescriptionArgs {
        DescriptionArgs {
            project: dir.to_path_buf(),
            course: "Training".into(),
            at: None,
            fallback: None,
            cell_mm: None,
            dry_run: false,
        }
    }

    fn file(dir: &Path) -> String {
        std::fs::read_to_string(dir.join("freemapper-print.toml")).unwrap()
    }

    #[test]
    fn at_texts_parse() {
        assert_eq!(parse_at("auto"), Some(AtSpec::Auto));
        let fixed = |to, corner, offset_mm| {
            Some(AtSpec::Fixed(Anchor {
                to,
                corner,
                offset_mm,
            }))
        };
        assert_eq!(
            parse_at("top_right:5,2.5"),
            fixed(AnchorTarget::Page, Corner::TopRight, [5.0, 2.5])
        );
        assert_eq!(
            parse_at("bottom-left:-1,0:frame"),
            fixed(AnchorTarget::MapFrame, Corner::BottomLeft, [-1.0, 0.0])
        );
        for bad in [
            "",
            "middle:1,1",
            "top:1",
            "top:a,b",
            "top:1,1:sheet",
            "top:1,1:page:x",
            "top:inf,1",
        ] {
            assert_eq!(parse_at(bad), None, "{bad}");
        }
    }

    #[test]
    fn set_adds_a_row_and_the_project_loads() {
        let dir = viktoriapark_copy();
        let result = set(&DescriptionArgs {
            fallback: Some(DescriptionFallback::Omit),
            cell_mm: Some(5.0),
            ..args(dir.path())
        })
        .unwrap();
        assert_eq!(result.change, Change::Added);
        assert!(!result.dry_run);
        let loaded = project::load(&result.path).unwrap();
        let row = loaded.project.description_placement("Training").unwrap();
        assert_eq!(row.at, DescriptionAt::Auto);
        assert_eq!(row.fallback, DescriptionFallback::Omit);
        assert_eq!(row.cell_mm, Some(5.0));
        // A second call keeps what it was not asked to change, and notices when nothing changes.
        let again = set(&DescriptionArgs {
            at: Some(AtSpec::Auto),
            ..args(dir.path())
        })
        .unwrap();
        assert_eq!(again.change, Change::Unchanged);
        assert_eq!(again.row, *row);
    }

    #[test]
    fn dry_run_writes_nothing() {
        let dir = viktoriapark_copy();
        let before = file(dir.path());
        let result = set(&DescriptionArgs {
            dry_run: true,
            ..args(dir.path())
        })
        .unwrap();
        assert!(result.dry_run);
        assert_eq!(result.change, Change::Added);
        assert_eq!(file(dir.path()), before);
    }

    #[test]
    fn set_refuses_an_unknown_course_and_a_bad_cell() {
        let dir = viktoriapark_copy();
        let before = file(dir.path());
        let err = set(&DescriptionArgs {
            course: "Nope".into(),
            ..args(dir.path())
        })
        .unwrap_err();
        assert!(
            matches!(&err, OpError::UnknownCourse { name, .. } if name == "Nope"),
            "{err:?}"
        );
        for cell in [3.9, 10.1, f64::NAN] {
            let err = set(&DescriptionArgs {
                cell_mm: Some(cell),
                ..args(dir.path())
            })
            .unwrap_err();
            assert!(matches!(err, OpError::DescriptionCellValue), "{err:?}");
        }
        let err = set(&DescriptionArgs {
            project: dir.path().join("missing"),
            ..args(dir.path())
        })
        .unwrap_err();
        assert!(matches!(err, OpError::LoadProject { .. }), "{err:?}");
        assert_eq!(file(dir.path()), before);
    }

    #[test]
    fn list_shows_position_size_and_notes() {
        let dir = viktoriapark_copy();
        // Without a row the layout's element decides: no box is reported.
        let lines = list(dir.path(), None).unwrap();
        assert_eq!(lines.len(), 1);
        assert!(!lines[0].has_row && lines[0].rect_mm.is_none());
        set(&args(dir.path())).unwrap();
        let lines = list(dir.path(), Some("Training".into())).unwrap();
        let line = &lines[0];
        assert!(line.has_row && line.at_auto, "{line:?}");
        let rect = line.rect_mm.expect("a box");
        assert!(rect.width > 10.0 && rect.height > 10.0, "{rect:?}");
        assert!(line.cell_mm.unwrap() >= MIN_DESCRIPTION_CELL_MM);
        assert!(matches!(
            list(dir.path(), Some("Nope".into())).unwrap_err(),
            OpError::UnknownCourse { .. }
        ));
    }

    #[test]
    fn accept_freezes_the_automatic_spot() {
        let dir = viktoriapark_copy();
        // No row yet: nothing to accept.
        let err = accept(dir.path(), "Training").unwrap_err();
        assert!(
            matches!(
                err,
                OpError::DescriptionNotAccepted {
                    reason: Refusal::NoRow,
                    ..
                }
            ),
            "{err:?}"
        );
        set(&args(dir.path())).unwrap();
        let auto = list(dir.path(), None).unwrap().remove(0);
        let result = accept(dir.path(), "Training").unwrap();
        assert!(
            matches!(result.row.at, DescriptionAt::Fixed(_)),
            "{result:?}"
        );
        let fixed = list(dir.path(), None).unwrap().remove(0);
        assert!(!fixed.at_auto);
        let (a, f) = (auto.rect_mm.unwrap(), fixed.rect_mm.unwrap());
        for (x, y) in [
            (a.x, f.x),
            (a.y, f.y),
            (a.width, f.width),
            (a.height, f.height),
        ] {
            assert!((x - y).abs() < 0.002, "{auto:?} against {fixed:?}");
        }
        // A fixed row is not accepted again, and `dry_run` writes nothing.
        let err = accept(dir.path(), "Training").unwrap_err();
        assert!(
            matches!(
                err,
                OpError::DescriptionNotAccepted {
                    reason: Refusal::Fixed,
                    ..
                }
            ),
            "{err:?}"
        );
    }

    #[test]
    fn a_box_hangs_from_the_nearest_page_corner() {
        let page = (297.0, 210.0);
        let at = |x0: f64, y0: f64| {
            page_anchor(
                PaperBox {
                    min: (x0, y0),
                    max: (x0 + 40.0, y0 + 30.0),
                },
                page,
            )
        };
        let a = at(10.0, 20.0);
        assert_eq!(
            (a.to, a.corner, a.offset_mm),
            (AnchorTarget::Page, Corner::TopLeft, [10.0, 20.0])
        );
        let a = at(250.0, 20.0);
        assert_eq!((a.corner, a.offset_mm), (Corner::TopRight, [7.0, 20.0]));
        let a = at(10.0, 170.0);
        assert_eq!((a.corner, a.offset_mm), (Corner::BottomLeft, [10.0, 10.0]));
        let a = at(250.1234, 170.0);
        assert_eq!(
            (a.corner, a.offset_mm),
            (Corner::BottomRight, [6.877, 10.0])
        );
        // A box flush with the left edge gets 0, not -0.
        assert!(at(-0.0001, 20.0).offset_mm[0].is_sign_positive());
    }

    #[test]
    fn the_notes_of_the_box_include_the_controls_it_covers() {
        let covers = |element: &str| SheetNote::ElementCoversCourse {
            element: element.into(),
            controls: vec!["31".into()],
        };
        assert!(is_description_note(&covers("descriptions"), "descriptions"));
        assert!(!is_description_note(&covers("title"), "descriptions"));
        assert!(is_description_note(
            &SheetNote::DescriptionOmitted { course: "A".into() },
            "descriptions"
        ));
        let loaded =
            project::load(&crate::ops::testing::viktoriapark().join("freemapper-print.toml"))
                .unwrap();
        assert_eq!(box_id(&loaded, &loaded.project.layouts[0]), "descriptions");
    }

    #[test]
    fn accept_dry_run_writes_nothing() {
        let dir = viktoriapark_copy();
        set(&args(dir.path())).unwrap();
        let before = file(dir.path());
        let result = accept_with(dir.path(), "Training", true).unwrap();
        assert!(result.dry_run && matches!(result.row.at, DescriptionAt::Fixed(_)));
        assert_eq!(file(dir.path()), before);
    }
}
