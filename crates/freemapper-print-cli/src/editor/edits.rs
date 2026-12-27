// SPDX-License-Identifier: AGPL-3.0-or-later

//! The edits the page can ask for: `POST api/op/{name}` looks the name up in [`EDITOR_OPS`]. Each entry takes the
//! arguments as JSON and calls an `ops::*` function (ADR 0059); the project file is never named by the page.
//! Adding an op is one entry in the table and its argument type.

use std::path::{Path, PathBuf};

use freemapper_print::print::{Orientation, Paper};
use freemapper_print::project::{
    Anchor, Corner, DescriptionAt, DescriptionFallback, ElementKind, ElementSpec, LayoutSpec,
    NorthLines, ScorePoints,
};
use freemapper_print::render::page::PaperBox;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::preview;
use crate::ops::{self, OpError, SheetKey, descriptions, edit, frames, masks, numbers};
use crate::text::{Lang, Texts};

/// Why an edit did not happen.
#[derive(Debug)]
pub(super) enum EditError {
    /// The arguments do not have the form of this op.
    Form,
    /// The change was refused; the file is as it was.
    Op(OpError),
    /// Refused with a sentence of the editor itself: the Fluent id and the value it names.
    Say(&'static str, String),
    /// The edit was made on a sheet drawn from files that have changed since.
    SheetChanged,
}

const _: () = assert!(size_of::<EditError>() <= ops::error::MAX_ERROR_BYTES);

impl From<OpError> for EditError {
    fn from(error: OpError) -> Self {
        EditError::Op(error)
    }
}

/// One op: the project file and the JSON arguments in, the result as JSON out.
/// The language is the request's; it is the one of the comment an op writes into the file.
pub(super) type Run = fn(&Path, Value, &Lang, &Screen<'_>) -> Result<Value, EditError>;

/// The sheet on screen for the key of a course sheet and a layout: the cached one when the file has not changed, so an
/// edit that needs the sheet's geometry does not draw it again while the history is locked.
pub(super) type Sheets<'a> =
    &'a dyn Fn(Option<&SheetKey>, Option<&str>) -> Result<std::sync::Arc<preview::Drawn>, OpError>;

/// What an op can ask about the sheet the page shows.
pub(super) struct Screen<'a> {
    pub sheets: Sheets<'a>,
    /// The signature of the files the project names, as they are now (`sources` in a preview).
    pub sources: String,
}

impl Screen<'_> {
    /// Refuses an edit that depends on the geometry of a sheet drawn from other files than those there now. The key of
    /// the sheet does not tell: a course of the same name put before it in the course file takes its key.
    fn check(&self, drawn_from: &str) -> Result<(), EditError> {
        if drawn_from == self.sources {
            Ok(())
        } else {
            Err(EditError::SheetChanged)
        }
    }
}

/// The ops of the editor by name.
pub(super) const EDITOR_OPS: &[(&str, Run)] = &[
    ("set_layout", set_layout),
    ("set_element", set_element),
    ("add_frame_layouts", add_frame_layouts),
    ("assign_mask", assign_mask),
    ("move_element", move_element),
    ("mask_window", mask_window),
    ("mask_corridor", mask_corridor),
    ("numbers_accept", numbers_accept),
    ("set_description_placement", set_description_placement),
];

/// The op `name`, if the editor has it.
pub(super) fn find(name: &str) -> Option<Run> {
    EDITOR_OPS
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, run)| *run)
}

/// Reads the arguments as `A`, runs `f` and writes the result as JSON without the project file's path.
fn apply<A, R>(args: Value, f: impl FnOnce(A) -> Result<R, EditError>) -> Result<Value, EditError>
where
    A: DeserializeOwned,
    R: serde::Serialize,
{
    let args = serde_json::from_value(args).map_err(|_| EditError::Form)?;
    let mut value = serde_json::to_value(f(args)?).expect("an op result serialises");
    if let Some(object) = value.as_object_mut() {
        object.remove("path");
    }
    Ok(value)
}

/// Takes the key of a course sheet ([`SheetKey::FIELDS`]) out of a request that has it among its other fields; `None`
/// when it has none of them. Whether the key names a sheet is checked where it is used.
pub(super) fn take_sheet(args: &mut Value) -> Result<Option<SheetKey>, serde_json::Error> {
    let Some(object) = args.as_object_mut() else {
        return Ok(None);
    };
    let fields = SheetKey::FIELDS.iter();
    let key: serde_json::Map<String, Value> = fields
        .filter_map(|name| object.remove_entry(*name))
        .collect();
    if key.is_empty() {
        return Ok(None);
    }
    serde_json::from_value(Value::Object(key)).map(Some)
}

/// [`apply`] for an op on a course sheet, whose key stands beside the arguments.
fn apply_to_sheet<A, R>(
    mut args: Value,
    f: impl FnOnce(SheetKey, A) -> Result<R, EditError>,
) -> Result<Value, EditError>
where
    A: DeserializeOwned,
    R: serde::Serialize,
{
    let key = take_sheet(&mut args).ok().flatten();
    let key = key.ok_or(EditError::Form)?;
    apply(args, |a| f(key, a))
}

/// A field that can be left out (keep the value) or null (clear it).
fn nullable<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LayoutBody {
    id: String,
    paper: Option<Paper>,
    #[serde(default, deserialize_with = "nullable")]
    page_mm: Option<Option<[f64; 2]>>,
    orientation: Option<Orientation>,
    #[serde(default, deserialize_with = "nullable")]
    print_scale: Option<Option<u32>>,
    #[serde(default, deserialize_with = "nullable")]
    centre_map_mm: Option<Option<[f64; 2]>>,
    margin_mm: Option<f64>,
    border_mm: Option<f64>,
    crop: Option<bool>,
    north_lines: Option<NorthLines>,
    score_points: Option<ScorePoints>,
    hide_parts: Option<Vec<String>>,
    view: Option<Vec<String>>,
    hide_shared: Option<Vec<String>>,
}

fn set_layout(
    project: &Path,
    args: Value,
    _lang: &Lang,
    _screen: &Screen<'_>,
) -> Result<Value, EditError> {
    apply(args, |a: LayoutBody| {
        Ok(edit::set_layout(&edit::LayoutArgs {
            project: project.to_path_buf(),
            id: a.id,
            paper: a.paper,
            page_mm: a.page_mm,
            orientation: a.orientation,
            print_scale: a.print_scale,
            centre_map_mm: a.centre_map_mm,
            margin_mm: a.margin_mm,
            border_mm: a.border_mm,
            crop: a.crop,
            north_lines: a.north_lines,
            score_points: a.score_points,
            hide_parts: a.hide_parts,
            view: a.view,
            hide_shared: a.hide_shared,
        })?)
    })
}

/// The arguments of `add_frame_layouts`: none.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArgs {}

/// Adds a layout for each paper frame of the map that no layout prints yet (ADR 0079). The page shows what was
/// found; undo takes the layouts back.
fn add_frame_layouts(
    project: &Path,
    args: Value,
    _lang: &Lang,
    _screen: &Screen<'_>,
) -> Result<Value, EditError> {
    apply(args, |_: NoArgs| {
        Ok(frames::frames(&frames::FramesArgs {
            project: project.to_path_buf(),
            dry_run: false,
        })?)
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ElementBody {
    /// The layout; left out for a shared element.
    layout: Option<String>,
    id: String,
    kind: ElementKind,
    anchor: Anchor,
    #[serde(default)]
    lines: Vec<String>,
    size_pt: Option<f64>,
    box_white: Option<bool>,
    /// A logo's image, relative to the project file; the page cannot name a file elsewhere.
    file: Option<PathBuf>,
    width_mm: Option<f64>,
    cell_mm: Option<f64>,
    /// The form has no field for these two; the page sends back what the element has.
    content: Option<freemapper_print::project::DescriptionContent>,
    columns: Option<u8>,
}

/// A logo file the page names must lie inside the project folder: relative, no `..`.
fn inside_project(file: &Path) -> bool {
    use std::path::Component;
    file.components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

fn set_element(
    project: &Path,
    args: Value,
    _lang: &Lang,
    _screen: &Screen<'_>,
) -> Result<Value, EditError> {
    apply(args, |a: ElementBody| {
        if let Some(file) = &a.file
            && !inside_project(file)
        {
            return Err(EditError::Say("edit-logo-outside", String::new()));
        }
        Ok(edit::set_element(&edit::ElementArgs {
            project: project.to_path_buf(),
            layout: a.layout,
            element: ElementSpec {
                id: a.id,
                kind: a.kind,
                anchor: a.anchor,
                lines: a.lines,
                size_pt: a.size_pt,
                box_white: a.box_white,
                file: a.file,
                width_mm: a.width_mm,
                cell_mm: a.cell_mm,
                content: a.content,
                columns: a.columns,
            },
        })?)
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssignBody {
    mask: Option<String>,
    layout: Option<String>,
}

fn assign_mask(
    project: &Path,
    args: Value,
    _lang: &Lang,
    _screen: &Screen<'_>,
) -> Result<Value, EditError> {
    apply_to_sheet(args, |key, a: AssignBody| {
        Ok(edit::assign_mask(&edit::AssignArgs {
            project: project.to_path_buf(),
            course: key.into(),
            mask: a.mask,
            layout: a.layout,
        })?)
    })
}

/// Moving an element on the sheet: the shift on the page in mm (x right, y down).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveBody {
    /// The layout of the sheet on screen; the element is the layout's own, else the shared one of this id.
    layout: Option<String>,
    id: String,
    dx_mm: f64,
    dy_mm: f64,
}

/// The anchor moved by (`dx`, `dy`) on the page. The offset is measured inward from the corner, so from a right
/// or bottom edge it counts against the shift; from a left or top edge and from the middle it counts with it.
pub(super) fn moved(anchor: Anchor, dx: f64, dy: f64) -> Anchor {
    let sign = |towards_end: bool| if towards_end { -1.0 } else { 1.0 };
    let (right, bottom) = (
        matches!(
            anchor.corner,
            Corner::TopRight | Corner::Right | Corner::BottomRight
        ),
        matches!(
            anchor.corner,
            Corner::BottomLeft | Corner::Bottom | Corner::BottomRight
        ),
    );
    // 0.01 mm: a dragged value never shows float noise in the file.
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let [ox, oy] = anchor.offset_mm;
    Anchor {
        offset_mm: [round(ox + sign(right) * dx), round(oy + sign(bottom) * dy)],
        ..anchor
    }
}

fn find_element<'a>(
    layouts: &'a [LayoutSpec],
    shared: &'a [ElementSpec],
    layout: Option<&str>,
    id: &str,
) -> Option<(Option<String>, &'a ElementSpec)> {
    if let Some(layout) = layout
        && let Some(found) = layouts
            .iter()
            .find(|l| l.id == layout)
            .and_then(|l| l.elements.iter().find(|e| e.id == id))
    {
        return Some((Some(layout.to_owned()), found));
    }
    shared.iter().find(|e| e.id == id).map(|e| (None, e))
}

/// A shift on the page the editor takes: finite and below 10 m.
fn sane_shift(dx: f64, dy: f64) -> bool {
    dx.is_finite() && dy.is_finite() && dx.abs() < 1e4 && dy.abs() < 1e4
}

fn move_element(
    project: &Path,
    args: Value,
    _lang: &Lang,
    _screen: &Screen<'_>,
) -> Result<Value, EditError> {
    apply(args, |a: MoveBody| {
        if !sane_shift(a.dx_mm, a.dy_mm) {
            return Err(EditError::Form);
        }
        let loaded = ops::load_project(project)?;
        let Some((layout, element)) = find_element(
            &loaded.project.layouts,
            &loaded.project.shared,
            a.layout.as_deref(),
            &a.id,
        ) else {
            return Err(EditError::Say("edit-no-element", a.id));
        };
        let mut element = element.clone();
        element.anchor = moved(element.anchor, a.dx_mm, a.dy_mm);
        Ok(edit::set_element(&edit::ElementArgs {
            project: project.to_path_buf(),
            layout,
            element,
        })?)
    })
}

/// The control description of one course or part: a move of its box on the sheet on screen (`dx_mm` and `dy_mm`, page
/// mm, x right, y down), or the keys of its row as the form sets them. A move fixes the box at the nearest page corner,
/// so it writes the row of the course or part and never the layout's element.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DescriptionBody {
    /// The layout of the sheet on screen; without it the course's own.
    layout: Option<String>,
    dx_mm: Option<f64>,
    dy_mm: Option<f64>,
    /// For a move: the `sources` of the preview it was made on.
    sources: Option<String>,
    at: Option<DescriptionAt>,
    fallback: Option<DescriptionFallback>,
    cell_mm: Option<f64>,
}

fn set_description_placement(
    project: &Path,
    args: Value,
    _lang: &Lang,
    screen: &Screen<'_>,
) -> Result<Value, EditError> {
    apply_to_sheet(args, |key, a: DescriptionBody| {
        let (at, cell_mm) = match (a.dx_mm, a.dy_mm, a.at) {
            (None, None, None) if a.fallback.is_none() && a.cell_mm.is_none() => {
                return Err(EditError::Form);
            }
            (None, None, at) => (at.map(description_at), a.cell_mm),
            (Some(dx), Some(dy), None) if sane_shift(dx, dy) => {
                screen.check(a.sources.as_deref().ok_or(EditError::Form)?)?;
                let sheet = (screen.sheets)(Some(&key), a.layout.as_deref())?;
                // The row's anchor belongs to the page of the course's own layout.
                if sheet.course_layout.as_deref() != Some(sheet.sheet.layout.as_str()) {
                    return Err(EditError::Say("edit-description-other-layout", key.name()));
                }
                let Some(r) = sheet.description_box() else {
                    return Err(EditError::Say("edit-no-description", key.name()));
                };
                let (w, h) = sheet.page.page_mm;
                let (dx, dy) = (
                    within_page(r.min.0, r.max.0, w, dx),
                    within_page(r.min.1, r.max.1, h, dy),
                );
                let moved = PaperBox {
                    min: (r.min.0 + dx, r.min.1 + dy),
                    max: (r.max.0 + dx, r.max.1 + dy),
                };
                // A box the automatic placed keeps the cell size it got, as `descriptions accept` keeps it, and
                // under `[print] min_cell_mm` without a `cell_mm` of its own.
                let found = sheet.report.description.as_ref().filter(|d| d.auto);
                let min = sheet.min_cell_mm;
                (
                    Some(descriptions::AtSpec::Fixed(descriptions::page_anchor(
                        moved,
                        sheet.page.page_mm,
                    ))),
                    a.cell_mm
                        .or_else(|| found.and_then(|d| descriptions::pinned_cell(d.cell_mm, min))),
                )
            }
            _ => return Err(EditError::Form),
        };
        Ok(descriptions::set(&descriptions::DescriptionArgs {
            project: project.to_path_buf(),
            course: key.into(),
            at,
            fallback: a.fallback,
            cell_mm,
            columns: None,
            dry_run: false,
        })?)
    })
}

/// The shift `d` of a box from `lo` to `hi` on a page of length `size`, stopped at the page edge it would cross. A
/// box past an edge already may move back in, not further out.
pub(super) fn within_page(lo: f64, hi: f64, size: f64, d: f64) -> f64 {
    if d < 0.0 {
        d.max((-lo).min(0.0))
    } else {
        d.min((size - hi).max(0.0))
    }
}

fn description_at(at: DescriptionAt) -> descriptions::AtSpec {
    match at {
        DescriptionAt::Auto => descriptions::AtSpec::Auto,
        DescriptionAt::Fixed(anchor) => descriptions::AtSpec::Fixed(anchor),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WindowBody {
    /// The `sources` of the preview on screen: the windows lie around the controls of its course file.
    sources: String,
    /// Codes (`31,32`) or places (`2-5`); left out for every control.
    controls: Option<String>,
    /// Print mm.
    radius: Option<f64>,
    #[serde(default)]
    radius_for: Vec<String>,
    /// Print mm between two windows.
    gap: Option<f64>,
    #[serde(default)]
    no_start: bool,
    #[serde(default)]
    no_finish: bool,
    id: Option<String>,
    #[serde(default)]
    assign: bool,
}

fn mask_window(
    project: &Path,
    args: Value,
    lang: &Lang,
    screen: &Screen<'_>,
) -> Result<Value, EditError> {
    apply_to_sheet(args, |key, a: WindowBody| {
        screen.check(&a.sources)?;
        let texts = Texts::new(lang);
        Ok(masks::window(
            &masks::WindowArgs {
                project: project.to_path_buf(),
                course: key.into(),
                controls: a.controls,
                radius_mm: a.radius,
                radius_for: a.radius_for,
                gap_mm: a.gap,
                no_start: a.no_start,
                no_finish: a.no_finish,
                id: a.id,
                assign: a.assign,
            },
            &|r| crate::commands::masks::window_comment(&texts, r),
        )?)
    })
}

/// A corridor along a line: `points` as the op takes them (map mm, y up), or `page_points_mm` the page drew
/// (page mm, y down) on the sheet `drawn_on`, which the server turns into map mm with that sheet. The key beside them
/// names the course the corridor is for, which may be another one; its layout gives the print scale of the width.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CorridorBody {
    points: Option<String>,
    page_points_mm: Option<Vec<[f64; 2]>>,
    /// [`DrawnOn`], with the key of a course sheet beside its fields.
    drawn_on: Option<Value>,
    /// Print mm.
    width: Option<f64>,
    id: Option<String>,
    #[serde(default)]
    assign: bool,
}

/// The sheet on screen when a line was drawn: a course sheet by its key, a layout sheet by its layout alone.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawnOn {
    #[serde(skip)]
    sheet: Option<SheetKey>,
    layout: Option<String>,
    /// The `sources` of its preview.
    sources: String,
}

impl DrawnOn {
    fn read(mut value: Value) -> Result<Self, EditError> {
        let sheet = take_sheet(&mut value).map_err(|_| EditError::Form)?;
        let on: DrawnOn = serde_json::from_value(value).map_err(|_| EditError::Form)?;
        if sheet.is_none() && on.layout.is_none() {
            return Err(EditError::Form);
        }
        Ok(DrawnOn { sheet, ..on })
    }
}

fn mask_corridor(
    project: &Path,
    args: Value,
    lang: &Lang,
    screen: &Screen<'_>,
) -> Result<Value, EditError> {
    let mut args = args;
    let key = take_sheet(&mut args).map_err(|_| EditError::Form)?;
    apply(args, |a: CorridorBody| {
        let texts = Texts::new(lang);
        if a.assign && key.is_none() {
            return Err(EditError::Say("mcp-error-corridor-assign", String::new()));
        }
        let points = match (a.points, a.page_points_mm, a.drawn_on) {
            (Some(text), None, None) => text,
            (None, Some(drawn), Some(on)) => {
                let on = DrawnOn::read(on)?;
                screen.check(&on.sources)?;
                let sheet = (screen.sheets)(on.sheet.as_ref(), on.layout.as_deref())?;
                drawn
                    .iter()
                    .map(|[x, y]| {
                        let [mx, my] = sheet.map_mm(*x, *y);
                        format!("{mx},{my}")
                    })
                    .collect::<Vec<_>>()
                    .join(";")
            }
            _ => return Err(EditError::Form),
        };
        Ok(masks::corridor(
            &masks::CorridorArgs {
                project: project.to_path_buf(),
                points,
                width_mm: a.width,
                id: a.id,
                assign: a.assign,
                course: key.map(Into::into),
            },
            &|r| crate::commands::masks::corridor_comment(&texts, r),
        )?)
    })
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum ScopeBody {
    LayoutWide,
    Sheet,
}

/// A number's correction. The position is the proposal of `check` (nothing given), a direction with a gap, or the
/// page point `to_page_mm` the number was dropped at on the sheet of the key and `layout`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NumbersBody {
    control: String,
    scope: ScopeBody,
    direction: Option<f64>,
    gap: Option<f64>,
    to_page_mm: Option<[f64; 2]>,
    layout: Option<String>,
    /// The `sources` of the preview on screen: each of the three positions was chosen on it.
    sources: String,
}

fn numbers_accept(
    project: &Path,
    args: Value,
    _lang: &Lang,
    screen: &Screen<'_>,
) -> Result<Value, EditError> {
    apply_to_sheet(args, |key, a: NumbersBody| {
        screen.check(&a.sources)?;
        let position = match (a.direction, a.gap, a.to_page_mm) {
            (None, None, None) => None,
            (Some(direction), Some(gap), None) => Some((direction, gap)),
            (None, None, Some([x, y])) => {
                if !(x.is_finite() && y.is_finite()) {
                    return Err(EditError::Form);
                }
                let sheet = (screen.sheets)(Some(&key), a.layout.as_deref())?;
                match sheet.number_placement_at(&a.control, x, y) {
                    Some(position) => Some(position),
                    None => return Err(EditError::Say("edit-no-number", a.control)),
                }
            }
            _ => return Err(EditError::Form),
        };
        Ok(numbers::accept(&numbers::AcceptArgs {
            project: project.to_path_buf(),
            course: key.into(),
            control: a.control,
            scope: match a.scope {
                ScopeBody::LayoutWide => numbers::AcceptScope::Layout,
                ScopeBody::Sheet => numbers::AcceptScope::Sheet,
            },
            position,
        })?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_print::project::AnchorTarget;

    #[test]
    fn a_logo_file_must_stay_inside_the_project_folder() {
        for good in ["logo.png", "logos/a.svg", "./logo.png"] {
            assert!(inside_project(Path::new(good)), "{good}");
        }
        for bad in [
            "../x.png",
            "a/../../x",
            "a/../x",
            "/etc/x.png",
            "C:\\x.png",
            "\\\\host\\s\\x.png",
        ] {
            // On Windows these carry a prefix or root; elsewhere the absolute and `..` forms are caught.
            let refused = !inside_project(Path::new(bad));
            if cfg!(windows) || !bad.contains('\\') {
                assert!(refused, "{bad}");
            }
        }
    }

    #[test]
    fn a_move_stops_at_the_page_edge() {
        // A box from 10 to 50 on a page of 200.
        assert_eq!(within_page(10.0, 50.0, 200.0, -4.0), -4.0);
        assert_eq!(within_page(10.0, 50.0, 200.0, -30.0), -10.0);
        assert_eq!(within_page(10.0, 50.0, 200.0, 140.0), 140.0);
        assert_eq!(within_page(10.0, 50.0, 200.0, 180.0), 150.0);
        assert_eq!(within_page(10.0, 50.0, 200.0, 0.0), 0.0);
        // Past an edge already: back in is fine, further out is not.
        assert_eq!(within_page(-5.0, 35.0, 200.0, -1.0), 0.0);
        assert_eq!(within_page(-5.0, 35.0, 200.0, 3.0), 3.0);
        assert_eq!(within_page(170.0, 210.0, 200.0, 2.0), 0.0);
        assert_eq!(within_page(170.0, 210.0, 200.0, -2.0), -2.0);
    }

    #[test]
    fn a_shift_counts_inward_from_the_corner() {
        let at = |corner| Anchor {
            to: AnchorTarget::Page,
            corner,
            offset_mm: [10.0, 10.0],
        };
        // Moving 3 right and 2 down.
        assert_eq!(moved(at(Corner::TopLeft), 3.0, 2.0).offset_mm, [13.0, 12.0]);
        assert_eq!(moved(at(Corner::TopRight), 3.0, 2.0).offset_mm, [7.0, 12.0]);
        assert_eq!(
            moved(at(Corner::BottomLeft), 3.0, 2.0).offset_mm,
            [13.0, 8.0]
        );
        assert_eq!(
            moved(at(Corner::BottomRight), 3.0, 2.0).offset_mm,
            [7.0, 8.0]
        );
        assert_eq!(moved(at(Corner::Centre), 3.0, 2.0).offset_mm, [13.0, 12.0]);
        assert_eq!(moved(at(Corner::Top), 0.1, 0.2).offset_mm, [10.1, 10.2]);
    }
}
