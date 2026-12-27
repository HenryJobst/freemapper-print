// SPDX-License-Identifier: AGPL-3.0-or-later

//! `descriptions`: the placement of the control description of a course (`[[description_placements]]`). `list`
//! draws the sheets and says where each description box went, `set` writes a row, and `accept` freezes the spot
//! the automatic found as a fixed row.

use std::path::{Path, PathBuf};

use freemapper_print::courses::layout_for;
use freemapper_print::export::{course_sheet_report, course_sheet_reports};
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
use super::{
    CourseRef, Notice, OpError, load_project, part_fields, read_courses, read_courses_for,
    read_map, sheet_course, unknown_course,
};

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

/// The text form of a position, as `--at` and the MCP `at` take it: `auto`, or `CORNER[:X,Y][:page|frame]`. The
/// offsets are mm inward from the corner (0, 0 when left out), the page is the default, and `map_frame` may stand
/// for `frame`. A hyphen may stand for the underscore of a corner name. `None` when the text is neither.
pub fn parse_at(text: &str) -> Option<AtSpec> {
    let text = text.trim();
    if text == "auto" {
        return Some(AtSpec::Auto);
    }
    let mut parts = text.split(':').map(str::trim).peekable();
    let corner = parts.next()?.replace('-', "_");
    let corner: Corner = serde_json::from_value(serde_json::Value::String(corner)).ok()?;
    let offset = match parts.next_if(|p| p.contains(',')) {
        Some(xy) => {
            let (x, y) = xy.split_once(',')?;
            [x.trim().parse::<f64>().ok()?, y.trim().parse::<f64>().ok()?]
        }
        None => [0.0, 0.0],
    };
    let to = match parts.next() {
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
    pub course: CourseRef,
    pub at: Option<AtSpec>,
    pub fallback: Option<DescriptionFallback>,
    pub cell_mm: Option<f64>,
    pub columns: Option<u8>,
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

/// `v` to 0.001 mm, the precision `descriptions` prints, so that the CLI and the MCP tools report the same numbers.
fn thousandth(v: f64) -> f64 {
    // `+ 0.0` turns a rounded -0.0 into 0.0.
    (v * 1000.0).round() / 1000.0 + 0.0
}

impl RectMm {
    fn of(b: PaperBox) -> Self {
        RectMm {
            x: thousandth(b.min.0),
            y: thousandth(b.min.1),
            width: thousandth(b.max.0 - b.min.0),
            height: thousandth(b.max.1 - b.min.1),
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
            cell_mm: thousandth(d.cell_mm),
            auto: d.auto,
            fallback: d.fallback,
        }
    }
}

/// One course in `list` (`descriptions list`, MCP `list_descriptions`).
#[derive(Debug, Serialize)]
pub struct DescriptionLine {
    pub course: String,
    /// The course a part was cut from, as the project file names it (`Gabel` for part 2 of `Gabel A`); `None` for a
    /// whole course.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_course: Option<String>,
    /// The number of the part, from 1; `None` for a whole course.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<u32>,
    /// The `[[description_placements]]` row of the course; `None` when the layout's element decides.
    pub row: Option<DescriptionPlacement>,
    /// Where the box went, as `check_project` reports it; `None` without a row and when the box is left out or goes
    /// on a back page.
    pub placed: Option<DescriptionPlaced>,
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
                | SheetNote::PartBackTaken { .. }
                | SheetNote::DescriptionCoversElement { .. }
                | SheetNote::DescriptionCoversNumber { .. }
                | SheetNote::UnknownDescriptionSymbol { .. }
                | SheetNote::DescriptionTextLanguage { .. }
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
    // The dry run makes every check of the write, so both refuse the same rows.
    let edit = if dry_run {
        project::try_description_placement
    } else {
        project::set_description_placement
    };
    let (lp, change) =
        edit(&loaded.path, &row).map_err(|source| edit_error(&loaded.path, source))?;
    // The edit checks that the file reads back as the project with `row`.
    debug_assert_eq!(lp.project.description_placement(row.key()), Some(&row));
    Ok(DescriptionSet {
        path: loaded.path.clone(),
        change,
        dry_run,
        row,
    })
}

/// Sets the row of `args.course`: its position, fallback and start cell size. The new row of a part starts from the
/// row of its course, which applied to the part until now.
pub fn set(args: &DescriptionArgs) -> Result<DescriptionSet, OpError> {
    let loaded = load_project(&args.project)?;
    let map = read_map(&loaded.map_path())?;
    let Some(courses) = args.course.read(&loaded, &map)? else {
        return Err(OpError::DescriptionsNeedCourseFile);
    };
    // A variation has no row of its own: the row of its course with forks or loops places its box.
    let key = args.course.rows(&courses)?;
    check_cell(args.cell_mm)?;
    if args
        .columns
        .is_some_and(|n| !(1..=project::MAX_DESCRIPTION_COLUMNS).contains(&n))
    {
        return Err(OpError::DescriptionColumnsValue);
    }
    let mut row = loaded
        .project
        .description_placement(key.key())
        .cloned()
        .unwrap_or(DescriptionPlacement {
            course: key.course,
            part: None,
            at: DescriptionAt::Auto,
            fallback: DescriptionFallback::default(),
            cell_mm: None,
            columns: None,
        });
    row.part = key.part;
    if let Some(at) = args.at {
        row.at = at.into();
    }
    if let Some(fallback) = args.fallback {
        row.fallback = fallback;
    }
    if let Some(cell) = args.cell_mm {
        row.cell_mm = Some(cell);
    }
    if let Some(columns) = args.columns {
        row.columns = Some(columns);
    }
    write_row(&loaded, row, args.dry_run)
}

/// The anchor that holds the box `r` where it is on a page of `page_mm` (width, height): the nearest corner of the
/// page, with the distances from it in mm to 0.001.
pub fn page_anchor(r: PaperBox, (page_w, page_h): (f64, f64)) -> Anchor {
    let left = (r.min.0 + r.max.0) / 2.0 < page_w / 2.0;
    let top = (r.min.1 + r.max.1) / 2.0 < page_h / 2.0;
    let round = thousandth;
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

/// The `cell_mm` a box pinned from its automatic spot keeps in its row: the size the automatic used, or none when
/// that lies under `[print] min_cell_mm`. Such a size can only be the start size from the element or the profile (the
/// ladder never goes under the minimum), and a fixed row without `cell_mm` takes that size too, so the box keeps its
/// size; a row's own `cell_mm` under the minimum would not load.
pub fn pinned_cell(cell_mm: f64, min_cell_mm: f64) -> Option<f64> {
    (cell_mm >= min_cell_mm).then_some(cell_mm)
}

/// Freezes the spot the automatic found for `course` as a fixed row; with `dry_run` only works out that row.
pub fn accept(project: &Path, course: &str, dry_run: bool) -> Result<DescriptionSet, OpError> {
    let loaded = load_project(project)?;
    let map = read_map(&loaded.map_path())?;
    let Some(courses) = read_courses_for(&loaded, &map, course)? else {
        return Err(OpError::DescriptionsNeedCourseFile);
    };
    let course = sheet_course(&courses, course)?;
    // The spot is found on the sheet of `course`; the row is the one of its course with forks or loops.
    let key = courses.row_key(course);
    let refuse = |reason| OpError::DescriptionNotAccepted {
        course: key.course.to_string(),
        part: key.part,
        reason,
    };
    let Some(old) = loaded.project.description_placement(key) else {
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
        course: key.course.to_string(),
        part: key.part,
        at: DescriptionAt::Fixed(anchor),
        fallback: old.fallback,
        cell_mm: pinned_cell(found.cell_mm, loaded.project.print.min_cell_mm()),
        columns: old.columns,
    };
    write_row(&loaded, row, dry_run)
}

/// Where the description box of each course (of `course` alone, when given) goes, and what the sheet says about it.
pub fn list(project: &Path, course: Option<String>) -> Result<Vec<DescriptionLine>, OpError> {
    let loaded = load_project(project)?;
    let map = read_map(&loaded.map_path())?;
    let read = match &course {
        Some(name) => read_courses_for(&loaded, &map, name)?,
        None => read_courses(&loaded, &map)?,
    };
    let Some(courses) = read else {
        return Err(OpError::DescriptionsNeedCourseFile);
    };
    let wanted: Vec<_> = match &course {
        // The name of a course with forks or loops lists its printed variations in the order chosen, that of a course
        // in parts its parts.
        Some(name) if courses.named(name).is_none() => {
            return Err(unknown_course(&courses, name));
        }
        Some(name) => match courses.sheets_of(name) {
            sheets if sheets.is_empty() => vec![sheet_course(&courses, name)?],
            sheets => sheets,
        },
        None => courses.event.courses.iter().collect(),
    };
    let logos = LogoCache::new();
    let mut lines = Vec::new();
    for (c, sheet) in course_sheet_reports(&loaded, &map, &courses, &wanted, &logos) {
        let (_, report) = sheet.map_err(OpError::Export)?;
        let key = courses.row_key(c);
        let row = loaded.project.description_placement(key);
        let id = box_id(&loaded, layout_for(&loaded.project, key).0);
        let (base_course, part) = part_fields(key);
        lines.push(DescriptionLine {
            course: c.name.clone(),
            base_course,
            part,
            row: row.cloned(),
            placed: report.description.as_ref().map(DescriptionPlaced::from),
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
            columns: None,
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
        assert_eq!(
            parse_at("left:2,3:map_frame"),
            fixed(AnchorTarget::MapFrame, Corner::Left, [2.0, 3.0])
        );
        // The offset may be left out, as in the MCP anchor: 0, 0.
        assert_eq!(
            parse_at("top_right"),
            fixed(AnchorTarget::Page, Corner::TopRight, [0.0, 0.0])
        );
        assert_eq!(
            parse_at("centre:frame"),
            fixed(AnchorTarget::MapFrame, Corner::Centre, [0.0, 0.0])
        );
        for bad in [
            "",
            "middle:1,1",
            "top:1",
            "top:a,b",
            "top:1,1:sheet",
            "top:1,1:page:x",
            "top:inf,1",
            "top:page:frame",
            "top:frame:1,1",
            "top_right:",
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
            columns: None,
            ..args(dir.path())
        })
        .unwrap();
        assert_eq!(result.change, Change::Added);
        assert!(!result.dry_run);
        let loaded = project::load(&result.path).unwrap();
        let row = loaded
            .project
            .description_placement(freemapper_print::project::RowKey::whole("Training"))
            .unwrap();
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
                columns: None,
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
        assert!(lines[0].row.is_none() && lines[0].placed.is_none());
        set(&args(dir.path())).unwrap();
        let lines = list(dir.path(), Some("Training".into())).unwrap();
        let line = &lines[0];
        assert!(
            line.row
                .as_ref()
                .is_some_and(|r| r.at == DescriptionAt::Auto),
            "{line:?}"
        );
        let placed = line.placed.expect("a box");
        assert!(placed.auto && !placed.fallback, "{placed:?}");
        let rect = placed.rect_mm;
        assert!(rect.width > 10.0 && rect.height > 10.0, "{rect:?}");
        assert!(placed.cell_mm >= MIN_DESCRIPTION_CELL_MM);
        // The numbers are to 0.001 mm.
        for v in [rect.x, rect.y, rect.width, rect.height, placed.cell_mm] {
            assert_eq!(v, thousandth(v), "{v}");
        }
        assert!(matches!(
            list(dir.path(), Some("Nope".into())).unwrap_err(),
            OpError::UnknownCourse { .. }
        ));
    }

    #[test]
    fn accept_freezes_the_automatic_spot() {
        let dir = viktoriapark_copy();
        // No row yet: nothing to accept.
        let err = accept(dir.path(), "Training", false).unwrap_err();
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
        let result = accept(dir.path(), "Training", false).unwrap();
        assert!(
            matches!(result.row.at, DescriptionAt::Fixed(_)),
            "{result:?}"
        );
        let fixed = list(dir.path(), None).unwrap().remove(0);
        assert!(matches!(
            fixed.row.as_ref().unwrap().at,
            DescriptionAt::Fixed(_)
        ));
        assert!(!fixed.placed.unwrap().auto);
        let (a, f) = (auto.placed.unwrap().rect_mm, fixed.placed.unwrap().rect_mm);
        for (x, y) in [
            (a.x, f.x),
            (a.y, f.y),
            (a.width, f.width),
            (a.height, f.height),
        ] {
            assert!((x - y).abs() < 0.002, "{auto:?} against {fixed:?}");
        }
        // A fixed row is not accepted again, and `dry_run` writes nothing.
        let err = accept(dir.path(), "Training", false).unwrap_err();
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
        let result = accept(dir.path(), "Training", true).unwrap();
        assert!(result.dry_run && matches!(result.row.at, DescriptionAt::Fixed(_)));
        assert_eq!(file(dir.path()), before);
    }

    #[test]
    fn the_box_id_is_the_first_description_element_of_the_layout() {
        let dir = viktoriapark_copy();
        let path = dir.path().join("freemapper-print.toml");
        let text = file(dir.path());
        let second = "[[layouts.elements]]\nid = \"descriptions-2\"\nkind = \"control_descriptions\"\n\
                      anchor = { to = \"page\", corner = \"bottom_left\", offset_mm = [5.0, 5.0] }\n\n";
        // The first element gets an id other than the program's own, so the two cannot be mixed up.
        assert!(text.contains("\n[[assignments]]") && text.contains("id = \"descriptions\"\n"));
        let text = text
            .replacen("id = \"descriptions\"\n", "id = \"cd-1\"\n", 1)
            .replacen(
                "\n[[assignments]]",
                &format!("\n{second}[[assignments]]"),
                1,
            );
        std::fs::write(&path, text).unwrap();
        let loaded = project::load(&path).unwrap();
        assert_eq!(box_id(&loaded, &loaded.project.layouts[0]), "cd-1");
        // A fixed row draws one box, under that id, where the row says; the second element is not drawn.
        set(&DescriptionArgs {
            at: parse_at("top_left:20,20"),
            ..args(dir.path())
        })
        .unwrap();
        let loaded = project::load(&path).unwrap();
        let map = read_map(&loaded.map_path()).unwrap();
        let courses = read_courses(&loaded, &map).unwrap().unwrap();
        let course = &courses.event.courses[0];
        let (_, report) =
            course_sheet_report(&loaded, &map, &courses, course, &LogoCache::new()).unwrap();
        let rect = report.description.as_ref().unwrap().rect;
        assert_eq!(rect.min, (20.0, 20.0));
        let ids: Vec<&str> = report
            .elements
            .iter()
            .filter(|(id, _)| id.starts_with("cd-") || id.starts_with("descriptions"))
            .map(|(id, _)| id.as_str())
            .collect();
        assert_eq!(ids, ["cd-1"]);
        assert_eq!(
            report
                .elements
                .iter()
                .find(|(id, _)| id == "cd-1")
                .unwrap()
                .1,
            rect
        );
        // Without any description element the row draws the box under the program's id.
        let mut layout = loaded.project.layouts[0].clone();
        layout
            .elements
            .retain(|e| e.kind != ElementKind::ControlDescriptions);
        assert_eq!(box_id(&loaded, &layout), DESCRIPTION_ID);
    }

    #[test]
    fn accept_of_a_box_under_the_minimum_keeps_its_size_without_a_cell() {
        // The element asks for 4.5 mm cells and the project for at least 5: the automatic prints the start size,
        // under the minimum. Accept pins it without a `cell_mm` of its own (which would not load) and the box
        // keeps its size.
        assert_eq!(pinned_cell(4.5, 5.0), None);
        assert_eq!(pinned_cell(5.0, 5.0), Some(5.0));
        let dir = viktoriapark_copy();
        let path = dir.path().join("freemapper-print.toml");
        let text = file(dir.path());
        assert!(text.contains("kind = \"control_descriptions\"\n") && text.contains("[print]\n"));
        let text = text
            .replacen(
                "kind = \"control_descriptions\"\n",
                "kind = \"control_descriptions\"\ncell_mm = 4.5\n",
                1,
            )
            .replacen("[print]\n", "[print]\nmin_cell_mm = 5.0\n", 1);
        std::fs::write(&path, text).unwrap();
        set(&args(dir.path())).unwrap();
        let auto = list(dir.path(), None).unwrap().remove(0);
        let placed = auto.placed.expect("a box");
        assert!(
            placed.auto && !placed.fallback && placed.cell_mm == 4.5,
            "{auto:?}"
        );
        let dry = accept(dir.path(), "Training", true).unwrap();
        assert_eq!(dry.row.cell_mm, None);
        let result = accept(dir.path(), "Training", false).unwrap();
        assert_eq!(result.row.cell_mm, None);
        assert!(matches!(result.row.at, DescriptionAt::Fixed(_)));
        let fixed = list(dir.path(), None).unwrap().remove(0).placed.unwrap();
        assert_eq!(fixed.cell_mm, 4.5);
        assert!((fixed.rect_mm.width - placed.rect_mm.width).abs() < 1e-9);
        assert!((fixed.rect_mm.x - placed.rect_mm.x).abs() < 0.002);
    }

    #[test]
    fn the_name_of_a_course_in_parts_lists_its_parts() {
        let rows = crate::ops::testing::variations_row("Gabel", &["A"]);
        let dir = crate::ops::testing::variations_copy("luebeck-parts.ppen", false, &rows);
        let listed = |course: &str| -> Vec<String> {
            let lines = list(dir.path(), Some(course.into())).unwrap();
            lines.into_iter().map(|l| l.course).collect()
        };
        assert_eq!(listed("Wende"), ["Wende-1", "Wende-2"]);
        assert_eq!(listed("Wende-2"), ["Wende-2"]);
        assert_eq!(listed("Gabel"), ["Gabel A-1", "Gabel A-2"]);
        assert_eq!(listed("Wechsel-2"), ["Wechsel-2"]);
        // The message about an unknown name lists the courses, which are names this command takes as well.
        let err = list(dir.path(), Some("Weg".into())).unwrap_err();
        let OpError::UnknownCourse { known, .. } = &err else {
            panic!("{err:?}");
        };
        let has = |name: &str| known.iter().any(|k| k == name);
        assert!(has("Wende") && has("Gabel"), "{known:?}");
    }
}
