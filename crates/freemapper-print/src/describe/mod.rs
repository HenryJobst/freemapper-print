// SPDX-License-Identifier: AGPL-3.0-or-later

//! Control descriptions: the IOF description symbols and their texts, and the description box of a course
//! (ADR 0037). Terms follow `docs/glossary.md`.
//!
//! The box follows Purple Pen's `DescriptionFormatter.cs` (which rows) and `DescriptionRenderer.cs` (how they
//! are drawn), GitHub `petergolde/PurplePen`, commit `201417f97bb69302e3e0db123f428870e0914515` (2026-11-07),
//! the commit ADR 0036 takes the symbols from:
//!
//! - Rows: the event title and the course's secondary title, each split at `|` into several rows (an empty
//!   event title still gives one empty row), the course row (name, length, climb; for a score course name
//!   and number of controls), then per stop a control row (A to H) or an instruction row, eight cells wide. A start and a map
//!   exchange control show the start triangle in A; a control shows its number in A (not on score courses)
//!   and its code in B. A finish and a crossing point are instruction rows with their own symbol (14.3 and
//!   13.3 when the file gives none); the finish row shows the length of the leg into it, and a marked leg
//!   into the finish turns its symbol into 14.1. A marked leg elsewhere adds a 13.2 row with its length (13.1 when only its beginning is flagged) after
//!   its first control, a leg into a map exchange control a 13.5 row, and a map exchange at a control a
//!   13.5control row with "0 m", or a 15.6 row for a map flip (not in 2004). Score courses show only the start
//!   and the controls, sorted as Purple Pen sorts them ([`compare_codes`]). A crossing point right after
//!   another and a map exchange control at the end are left out.
//! - Distances are the leg through its bends, map mm × map scale ÷ 1000, rounded to 10 m (ties to even, as
//!   .NET's `Math.Round`).
//! - Lines (`DescriptionAppearance` in `Appearance.cs`): thick 5 % and thin 2.5 % of a cell, flat ends. Every
//!   row but a control row has a thick top line; control rows have one after the start and after every third
//!   control row. The outer sides and the line after columns B and E are thick, the other column lines thin;
//!   the last row has a thick bottom line.
//! - Text: Arimo, metric twin of Arial, at the sizes Purple Pen falls back to with Arial (em per cell): title,
//!   course row and instruction distance 0.56 bold, column A 0.63 bold, column B 0.56, column F 0.50, split
//!   column F 0.42. Text that does not fit its cells shrinks to 95 % of the fitting size. Column F text keeps
//!   Purple Pen's forms: `a|b` two lines, `a/b` a diagonal with one value above and one below, `x` printed
//!   as `×`.
//! - The box is black on white: a white background covers it and half a thick line around it.
//! - Text lines of a control stand around its row: those of the control outside, those of the visit inside. `|` starts
//!   a new row; rows of one group have no line between them. 0.50 bold, left.
//! - A description shows symbols, a sentence in their place (columns C to H, or C to G beside the points of a score
//!   course), or both, with the sentence in a column of five cells on the right: 0.40, left, wrapped, and shrunk by
//!   5 % steps until it fits. The sentences come from freemapper-core.
//! - With symbols alone a key follows the last row: "symbol = text" for each symbol of a start or control row whose own
//!   text the event marks for the key and has in the sheet's language. 0.52, left.
//! - Several columns stand 0.6 cells apart; the first ones take the rows left over. Each closes with a thick line.
//!   Unlike Purple Pen each also opens with one, when a title or a group of text lines runs on, and a box never has
//!   more columns than rows.

mod draw;
mod rows;
pub mod symbols;
mod texts;

use crate::course::{Course, FittedEvent};
use crate::omap::MapCoord;
use crate::project::SheetLang;
use crate::render::page::{PaperBox, Pt, Shape, SheetItem};
use crate::sheet::PlacedElement;
use symbols::Standard;

pub use rows::compare_codes;
pub use texts::{BoxShape, FileDescriptions};

/// The texts of the two header rows: the event title, and the course with its length and climb.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DescriptionHeader {
    pub event: String,
    pub course: String,
    /// The length in km as printed, without the unit (`4,3`); empty when unknown.
    pub length_km: String,
    /// The climb in metres as printed, without the unit (`25`); empty when unknown.
    pub climb_m: String,
}

/// A cell of a control row (columns A to H).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Cell {
    #[default]
    Empty,
    /// A description symbol, by the id the course file stores.
    Symbol(String),
    Text(String),
}

/// One row of the description box.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    /// A line of the event title; `|` in the title starts a new one.
    Title(String),
    /// A line of the course's secondary title.
    SecondaryTitle(String),
    /// Course name, length and climb (normal course), or course name and number of controls (score course).
    Header(Vec<String>),
    /// Columns A to H of a start, control or map exchange control, and its sentence.
    Control(Box<[Cell; 8]>, String),
    /// An instruction row eight cells wide: the symbol (`None` when the id is unknown), the distance text and the
    /// sentence.
    Instruction {
        symbol: Option<String>,
        text: String,
        sentence: String,
    },
    /// A text line above or below the row of a control.
    Text(TextGroup, String),
    /// A line of the key: the symbol and what it means.
    Key { symbol: String, text: String },
}

/// Whose text lines a row belongs to. Neighbours of one group have no line between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextGroup {
    BeforeControl,
    BeforeVisit,
    AfterVisit,
    AfterControl,
}

/// A drawn description box with its top-left corner at (0, 0).
#[derive(Debug, Clone, PartialEq)]
pub struct DescriptionBox {
    pub element: PlacedElement,
    pub rows: Vec<Row>,
    /// Symbol ids the course uses that the description standard does not know, each once, in row order.
    /// Their cells stay empty.
    pub unknown_symbols: Vec<String>,
    /// Symbol ids the box shows in words whose own texts the event has only in other languages, each once, in row
    /// order. They print the built-in text, and none in the key.
    pub other_language: Vec<String>,
}

/// Everything the rows of a description box come from.
#[derive(Debug, Clone, Copy)]
pub struct BoxSource<'a> {
    pub course: &'a Course<MapCoord>,
    pub event: &'a FittedEvent,
    pub descriptions: &'a FileDescriptions,
    pub header: &'a DescriptionHeader,
    pub lang: SheetLang,
    /// Turns leg lengths on the map into metres.
    pub map_scale: u32,
}

/// Whether any stop of `course` has a control with descriptions or with a text for them.
pub fn has_descriptions(
    course: &Course<MapCoord>,
    event: &FittedEvent,
    descriptions: &FileDescriptions,
) -> bool {
    course.stops.iter().enumerate().any(|(i, s)| {
        descriptions.has_control(&s.control)
            || descriptions.has_visit(course, i)
            || event
                .controls
                .iter()
                .any(|c| c.code == s.control && c.description.is_some())
    })
}

/// The description box of `source` in the form `shape`, `cell_mm` per cell, with its top-left corner at (0, 0).
/// The size does not depend on the print scale.
pub fn description_box(source: &BoxSource<'_>, shape: BoxShape, cell_mm: f64) -> DescriptionBox {
    let standard = course_standard(source.course, source.event);
    let rows::Rows {
        rows,
        unknown_symbols,
        other_language,
    } = rows::rows(source, shape.kind, standard);
    let points_in_h = source.course.kind == crate::course::CourseKind::Score
        && source.course.score_column == crate::course::ScoreColumn::H;
    let element = draw::draw(&rows, shape, cell_mm, standard, points_in_h);
    DescriptionBox {
        element,
        rows,
        unknown_symbols,
        other_language,
    }
}

/// `element` moved by `by` (mm).
pub fn moved(element: PlacedElement, by: Pt) -> PlacedElement {
    let p = |q: Pt| (q.0 + by.0, q.1 + by.1);
    let shape = |s: Shape| match s {
        Shape::Fill { rings, rule } => Shape::Fill {
            rings: rings
                .into_iter()
                .map(|r| r.into_iter().map(p).collect())
                .collect(),
            rule,
        },
        Shape::Stroke {
            path,
            closed,
            width,
            cap,
            join,
        } => Shape::Stroke {
            path: path.into_iter().map(p).collect(),
            closed,
            width,
            cap,
            join,
        },
        Shape::Text {
            origin,
            size,
            bold,
            italic,
            text,
            rotation,
            stroke,
        } => Shape::Text {
            origin: p(origin),
            size,
            bold,
            italic,
            text,
            rotation,
            stroke,
        },
        // The box draws no clipped shapes.
        other @ Shape::Clipped { .. } => other,
    };
    PlacedElement {
        items: element
            .items
            .into_iter()
            .map(|i| match i {
                SheetItem::Shape { colour, shape: s } => SheetItem::Shape {
                    colour,
                    shape: shape(s),
                },
                SheetItem::Image { rect, image } => SheetItem::Image {
                    rect: PaperBox {
                        min: p(rect.min),
                        max: p(rect.max),
                    },
                    image,
                },
            })
            .collect(),
        rect: PaperBox {
            min: p(element.rect.min),
            max: p(element.rect.max),
        },
    }
}

/// The description standard of the course: that of its first control with descriptions. A value no standard
/// matches takes the 2018 symbols, as 2024 does; Purple Pen itself writes only 2004 and 2018.
fn course_standard(course: &Course<MapCoord>, event: &FittedEvent) -> Standard {
    course
        .stops
        .iter()
        .find_map(|s| {
            event
                .controls
                .iter()
                .find(|c| c.code == s.control)?
                .description
                .as_ref()
        })
        .and_then(|d| Standard::from_description(&d.standard))
        .unwrap_or(Standard::Iof2018)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::course::{
        Control, ControlKind, CourseKind, CourseSource, Description, Leg, LegFlagKind,
        SourceFormat, Stop,
    };
    use crate::render::page::{Shape, SheetItem};

    /// A control at (`x`, `y`) map mm with the description symbols `cols` (columns C to H).
    pub(crate) fn control(
        code: &str,
        kind: ControlKind,
        at: (i32, i32),
        cols: [Option<&str>; 6],
    ) -> Control<MapCoord> {
        let any = cols.iter().any(Option::is_some);
        Control {
            id: None,
            code: code.into(),
            kind,
            position: Some(MapCoord::new(at.0 * 1000, at.1 * 1000)),
            geo: None,
            description: any.then(|| Description {
                columns: cols.map(|c| c.map(str::to_string)),
                standard: "2018".into(),
                column_f_text: None,
            }),
            map_issue: None,
        }
    }

    fn stop(code: &str) -> Stop {
        Stop {
            control: code.into(),
            kind: None,
            number: None,
            number_text_at: None,
            circle_gaps: Vec::new(),
            map_flip: false,
            points: None,
        }
    }

    /// A Purple Pen event with one normal course over `controls` in order, straight legs.
    pub(crate) fn event(controls: Vec<Control<MapCoord>>) -> FittedEvent {
        let stops: Vec<Stop> = controls.iter().map(|c| stop(&c.code)).collect();
        let legs = (1..stops.len())
            .map(|_| Leg {
                bends: Vec::new(),
                gaps: Vec::new(),
                marked_route: false,
                flag_part: None,
            })
            .collect();
        FittedEvent {
            controls,
            courses: vec![Course {
                id: None,
                name: "Lang".into(),
                family: None,
                load: None,
                hide_from_reports: false,
                first_control_number: 1,
                score_column: crate::course::ScoreColumn::A,
                part: None,
                kind: CourseKind::Normal,
                legs,
                stops,
                climb_m: Some(25.0),
                length_m: None,
                print_scale_hint: None,
                course_obj_ratio: None,
                secondary_title: None,
            }],
            specials: Vec::new(),
            source: CourseSource {
                format: SourceFormat::PurplePen,
                event_name: None,
                map_scale: Some(4000),
                item_scaling: None,
                event_date: None,
                organiser: None,
            },
            notes: Vec::new(),
        }
    }

    const D: [Option<&str>; 6] = [None, Some("1.1"), None, None, None, None];

    /// Start, seven controls 100 mm apart along x, finish.
    fn seven() -> FittedEvent {
        let mut cs = vec![control("STA1", ControlKind::Start, (0, 0), D)];
        for i in 1..=7 {
            cs.push(control(
                &format!("{}", 30 + i),
                ControlKind::Control,
                (100 * i, 0),
                [
                    Some("0.1N"),
                    Some("1.1"),
                    Some("8.1"),
                    None,
                    Some("11.1N"),
                    Some("12.1"),
                ],
            ));
        }
        cs.push(control(
            "FIN1",
            ControlKind::Finish,
            (800, 0),
            [Some("14.3"), None, None, None, None, None],
        ));
        event(cs)
    }

    fn header() -> DescriptionHeader {
        DescriptionHeader {
            event: "Lübeck Training".into(),
            course: "Lang".into(),
            length_km: "3,2".into(),
            climb_m: "25".into(),
        }
    }

    /// The instruction row of `symbol` with its German sentence.
    fn instruction(symbol: &str, text: &str) -> Row {
        Row::Instruction {
            symbol: Some(symbol.into()),
            text: text.into(),
            sentence: symbols::directive_text(symbol, text, symbols::TextLang::De).unwrap(),
        }
    }

    fn scaled(ev: &FittedEvent, map_scale: u32) -> DescriptionBox {
        let source = BoxSource {
            course: &ev.courses[0],
            event: ev,
            descriptions: &FileDescriptions::default(),
            header: &header(),
            lang: SheetLang::De,
            map_scale,
        };
        description_box(&source, BoxShape::default(), 6.0)
    }

    fn boxed(ev: &FittedEvent, cell: f64) -> DescriptionBox {
        boxed_with(ev, cell, SheetLang::De, &header())
    }

    fn boxed_with(
        ev: &FittedEvent,
        cell: f64,
        lang: SheetLang,
        header: &DescriptionHeader,
    ) -> DescriptionBox {
        shaped(
            ev,
            cell,
            lang,
            header,
            &FileDescriptions::default(),
            BoxShape::default(),
        )
    }

    fn shaped(
        ev: &FittedEvent,
        cell: f64,
        lang: SheetLang,
        header: &DescriptionHeader,
        descriptions: &FileDescriptions,
        shape: BoxShape,
    ) -> DescriptionBox {
        let source = BoxSource {
            course: &ev.courses[0],
            event: ev,
            descriptions,
            header,
            lang,
            map_scale: 4000,
        };
        description_box(&source, shape, cell)
    }

    /// Horizontal strokes as (y, width) and vertical ones as (x, width, top y).
    type Lines = (Vec<(f64, f64)>, Vec<(f64, f64, f64)>);

    fn lines(b: &DescriptionBox) -> Lines {
        let mut h = Vec::new();
        let mut v = Vec::new();
        for item in &b.element.items {
            if let SheetItem::Shape {
                shape: Shape::Stroke { path, width, .. },
                ..
            } = item
                && path.len() == 2
            {
                let (a, z) = (path[0], path[1]);
                if (a.1 - z.1).abs() < 1e-9 && (z.0 - a.0).abs() > 40.0 {
                    h.push((a.1, *width));
                } else if (a.0 - z.0).abs() < 1e-9 {
                    v.push((a.0, *width, a.1.min(z.1)));
                }
            }
        }
        (h, v)
    }

    fn texts(b: &DescriptionBox) -> Vec<(String, f64, f64, f64, bool)> {
        b.element
            .items
            .iter()
            .filter_map(|i| match i {
                SheetItem::Shape {
                    shape:
                        Shape::Text {
                            text,
                            origin,
                            size,
                            bold,
                            ..
                        },
                    ..
                } => Some((text.clone(), origin.0, origin.1, *size, *bold)),
                _ => None,
            })
            .collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn numbers_start_at_the_first_control_number() {
        let mut ev = seven();
        ev.courses[0].first_control_number = 5;
        let b = boxed(&ev, 6.0);
        let numbers: Vec<&Cell> = b.rows[3..10]
            .iter()
            .map(|r| match r {
                Row::Control(cells, _) => &cells[0],
                other => panic!("{other:?}"),
            })
            .collect();
        let want: Vec<Cell> = (5..=11).map(|n| Cell::Text(n.to_string())).collect();
        assert_eq!(numbers, want.iter().collect::<Vec<_>>());
    }

    #[test]
    fn box_rows_and_columns() {
        let ev = seven();
        let b = boxed(&ev, 6.0);
        // Title, header, start, seven controls, finish.
        assert_eq!(b.rows.len(), 11, "{:?}", b.rows);
        assert_eq!(b.rows[0], Row::Title("Lübeck Training".into()));
        assert_eq!(
            b.rows[1],
            Row::Header(vec!["Lang".into(), "3,2 km".into(), "25 m".into()])
        );
        let Row::Control(start, _) = &b.rows[2] else {
            panic!("{:?}", b.rows[2])
        };
        assert_eq!(start[0], Cell::Symbol("start".into()));
        assert_eq!(start[1], Cell::Empty);
        assert_eq!(start[3], Cell::Symbol("1.1".into()));
        let Row::Control(third, _) = &b.rows[5] else {
            panic!()
        };
        assert_eq!(third[0], Cell::Text("3".into()));
        assert_eq!(third[1], Cell::Text("33".into()));
        assert_eq!(third[2], Cell::Symbol("0.1N".into()));
        assert_eq!(third[7], Cell::Symbol("12.1".into()));
        // The finish row shows the length of the last leg, 100 mm at 1:4000, rounded to 10 m.
        assert_eq!(b.rows[10], instruction("14.3", "400 m"));
        assert!(b.unknown_symbols.is_empty(), "{:?}", b.unknown_symbols);

        // Cells of 6 mm; Purple Pen's lines are 5 % (thick) and 2.5 % (thin) of a cell.
        let (thick, thin) = (0.3, 0.15);
        let r = b.element.rect;
        assert_eq!(r.min, (0.0, 0.0));
        assert!(
            close(r.max.0, 48.0 + thick) && close(r.max.1, 66.0 + thick),
            "{r:?}"
        );
        // The white background covers the whole box first.
        let SheetItem::Shape { colour, shape } = &b.element.items[0] else {
            panic!()
        };
        assert_eq!(*colour, crate::render::page::DirectColour::WHITE);
        assert!(matches!(shape, Shape::Fill { .. }));

        let (h, v) = lines(&b);
        let top = |row: usize| thick / 2.0 + 6.0 * row as f64;
        let width_at = |y: f64| -> Vec<f64> {
            h.iter()
                .filter(|(hy, _)| close(*hy, y))
                .map(|(_, w)| *w)
                .collect()
        };
        let one = |ws: Vec<f64>, w: f64| ws.len() == 1 && close(ws[0], w);
        // The title has a thick top line; every row but a normal control row starts with one, and so does the
        // row after the start and after every third control (rows 3, 6 of the controls).
        for row in [0, 1, 2, 3, 6, 9, 10, 11] {
            assert!(one(width_at(top(row)), thick), "row {row}: {h:?}");
        }
        for row in [4, 5, 7, 8] {
            assert!(one(width_at(top(row)), thin), "row {row}: {h:?}");
        }
        assert_eq!(h.len(), 12);
        // Control rows: thin lines between A, B, C | D, E, F | G, H, thick after B and after E.
        let row_top = top(5) - thick / 2.0;
        let mut inner: Vec<(f64, f64)> = v
            .iter()
            .filter(|(x, _, y)| close(*y, row_top) && *x > 1.0 && *x < 47.0)
            .map(|(x, w, _)| ((x - thick / 2.0) / 6.0, *w))
            .collect();
        inner.sort_by(|a, b| a.0.total_cmp(&b.0));
        let expected = [
            (1.0, thin),
            (2.0, thin),
            (3.0, thick),
            (4.0, thin),
            (5.0, thin),
            (6.0, thick),
            (7.0, thin),
        ];
        assert_eq!(inner.len(), expected.len(), "{inner:?}");
        for ((x, w), (ex, ew)) in inner.iter().zip(expected) {
            assert!(close(*x, ex) && close(*w, ew), "{inner:?}");
        }
        // Texts: number bold in column A, code in column B, centred in their cells.
        let t = texts(&b);
        let three = t.iter().find(|x| x.0 == "3").unwrap();
        assert!(three.4 && close(three.3, 0.63 * 6.0), "{three:?}");
        let code = t.iter().find(|x| x.0 == "33").unwrap();
        assert!(!code.4 && close(code.3, 0.56 * 6.0), "{code:?}");
        let code_w =
            crate::render::fonts::text_width("33", crate::render::fonts::FontFace::Regular)
                * code.3;
        assert!(close(code.1 + code_w / 2.0, thick / 2.0 + 9.0), "{code:?}");
        assert!(t.iter().any(|x| x.0 == "Lübeck Training" && x.4));
        assert!(t.iter().any(|x| x.0 == "400 m" && x.4));

        // The size follows the cell: 5 mm cells give a 40 mm wide box.
        let b5 = boxed(&ev, 5.0);
        assert!(close(b5.element.rect.max.0, 40.0 + 0.25));
    }

    /// `seven` with a map issue point 100 mm (400 m) before the start.
    fn with_issue() -> FittedEvent {
        let mut ev = seven();
        let mut issue = control("ISSUE1", ControlKind::Start, (-100, 0), [None; 6]);
        issue.map_issue = Some(crate::course::extras::MapIssueAt::Beginning);
        let mut cs = std::mem::take(&mut ev.controls);
        cs.insert(0, issue);
        let mut ev = event(cs);
        ev.courses[0].legs[0].marked_route = true;
        ev
    }

    fn instructions(b: &DescriptionBox) -> Vec<(&str, &str)> {
        b.rows
            .iter()
            .filter_map(|r| match r {
                Row::Instruction { symbol, text, .. } => {
                    Some((symbol.as_deref().unwrap_or(""), text.as_str()))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_map_issue_point_has_a_row_with_the_length_to_the_start() {
        let ev = with_issue();
        let b = boxed(&ev, 6.0);
        // One row more than without it, directly before the start; the marked route has no row of its own.
        assert_eq!(b.rows.len(), boxed(&seven(), 6.0).rows.len() + 1);
        assert_eq!(instructions(&b), [("13.6", "400 m"), ("14.3", "400 m")]);
        assert!(
            matches!(b.rows[2], Row::Instruction { .. }),
            "{:?}",
            b.rows[2]
        );
        assert!(
            matches!(&b.rows[3], Row::Control(c, _) if c[0] == Cell::Symbol("start".into())),
            "{:?}",
            b.rows[3]
        );
    }

    #[test]
    fn a_score_course_starts_with_its_map_issue_point() {
        let mut ev = with_issue();
        ev.courses[0].kind = CourseKind::Score;
        // In Purple Pen's order the map issue point comes before the start, whatever the file says.
        ev.controls.swap(0, 1);
        let b = boxed(&ev, 6.0);
        assert_eq!(instructions(&b), [("13.6", "400 m")]);
        assert!(
            matches!(b.rows[2], Row::Instruction { .. }),
            "{:?}",
            b.rows[2]
        );
    }

    #[test]
    fn a_leg_flagged_in_part_has_the_rows_of_purple_pen() {
        use crate::course::LegFlagPart;
        // Control 32 to 33 (100 mm) flagged at its beginning, up to the bend 40 mm on: 160 m. Flagged at its end
        // it has no row.
        let at = MapCoord::new(240_000, 0);
        for (kind, want) in [
            (
                LegFlagKind::Beginning,
                vec![("13.1", "160 m"), ("14.3", "400 m")],
            ),
            (LegFlagKind::End, vec![("14.3", "400 m")]),
        ] {
            let mut ev = seven();
            ev.courses[0].legs[2].bends = vec![at];
            ev.courses[0].legs[2].flag_part = Some(LegFlagPart { kind, at });
            assert_eq!(instructions(&boxed(&ev, 6.0)), want, "{kind:?}");
        }
        // The last leg flagged at its end leads to the funnel: 14.2 with the length of the whole leg.
        let at = MapCoord::new(750_000, 0);
        for (kind, symbol) in [(LegFlagKind::End, "14.2"), (LegFlagKind::Beginning, "14.3")] {
            let mut ev = seven();
            ev.courses[0].legs[7].bends = vec![at];
            ev.courses[0].legs[7].flag_part = Some(LegFlagPart { kind, at });
            assert_eq!(
                instructions(&boxed(&ev, 6.0)),
                [(symbol, "400 m")],
                "{kind:?}"
            );
        }
    }

    #[test]
    fn marked_route_row_has_length() {
        let mut ev = seven();
        let course = &mut ev.courses[0];
        // Control 32 to 33 is a marked route with a bend 30 mm off the line: 2 × √(50² + 30²) mm = 116.62 mm,
        // 466.5 m at 1:4000, printed as 470 m.
        course.legs[2].marked_route = true;
        course.legs[2].bends = vec![MapCoord::new(250_000, 30_000)];
        // The marked route to the finish turns the finish symbol into 14.1.
        course.legs[7].marked_route = true;
        let b = boxed(&ev, 6.0);
        assert_eq!(b.rows.len(), 12);
        assert_eq!(b.rows[5], instruction("13.2", "470 m"));
        assert_eq!(b.rows[11], instruction("14.1", "400 m"));
        // The route row draws its symbol across all eight cells and its length in cells D and E.
        let t = texts(&b);
        let len = t.iter().find(|x| x.0 == "470 m").unwrap();
        let w =
            crate::render::fonts::text_width("470 m", crate::render::fonts::FontFace::Bold) * len.3;
        assert!(close(len.1 + w / 2.0, 0.15 + 24.0), "{len:?}");
        // An instruction row has a thick top line, and the control after it too.
        let (h, _) = lines(&b);
        for row in [5, 6] {
            let y = 0.15 + 6.0 * row as f64;
            assert!(
                h.iter().any(|(hy, w)| close(*hy, y) && close(*w, 0.3)),
                "{row}"
            );
        }
    }

    #[test]
    fn unknown_symbol_id_noted() {
        let mut ev = seven();
        ev.controls[2].description.as_mut().unwrap().columns[1] = Some("99.9".into());
        // 2.10 exists in 2018 only; in a 2004 file it is unknown.
        ev.controls[3].description.as_mut().unwrap().columns[1] = Some("2.10".into());
        for c in &mut ev.controls {
            if let Some(d) = &mut c.description {
                d.standard = "2004".into();
            }
        }
        let b = boxed(&ev, 6.0);
        assert_eq!(
            b.unknown_symbols,
            vec!["99.9".to_string(), "2.10".to_string()]
        );
        let Row::Control(cells, _) = &b.rows[4] else {
            panic!()
        };
        assert_eq!(cells[3], Cell::Empty);
        // Nothing is drawn in cell D of that row.
        let (x0, y0) = (0.15 + 18.0, 0.15 + 24.0);
        let inside =
            |p: &(f64, f64)| p.0 > x0 + 0.5 && p.0 < x0 + 5.5 && p.1 > y0 + 0.5 && p.1 < y0 + 5.5;
        let drawn = b.element.items.iter().any(|i| match i {
            SheetItem::Shape {
                shape: Shape::Stroke { path, .. },
                ..
            } => path.iter().any(inside),
            SheetItem::Shape {
                shape: Shape::Fill { rings, .. },
                ..
            } => rings.iter().flatten().any(inside),
            _ => false,
        });
        assert!(!drawn);
    }

    #[test]
    fn column_f_text_and_score_courses() {
        let mut ev = seven();
        ev.controls[1].description.as_mut().unwrap().column_f_text = Some("5x5|3".into());
        ev.controls[2].description.as_mut().unwrap().column_f_text = Some("2/4".into());
        let b = boxed(&ev, 6.0);
        let Row::Control(cells, _) = &b.rows[3] else {
            panic!()
        };
        assert_eq!(cells[5], Cell::Text("5x5|3".into()));
        let t = texts(&b);
        // Two half-height lines with the multiplication sign, in the small font.
        assert!(
            t.iter().any(|x| x.0 == "5×5" && close(x.3, 0.42 * 6.0)),
            "{t:?}"
        );
        assert!(t.iter().any(|x| x.0 == "3"));
        assert!(t.iter().any(|x| x.0 == "2") && t.iter().any(|x| x.0 == "4"));

        // A score course: header with the number of controls, column A empty, no finish row.
        ev.courses[0].kind = CourseKind::Score;
        let b = boxed_with(&ev, 6.0, SheetLang::En, &header());
        assert_eq!(
            b.rows[1],
            Row::Header(vec!["Lang".into(), "7 controls".into()])
        );
        assert_eq!(b.rows.len(), 10);
        let Row::Control(cells, _) = &b.rows[3] else {
            panic!()
        };
        assert_eq!(cells[0], Cell::Empty);
        assert_eq!(cells[1], Cell::Text("31".into()));
        assert!(matches!(b.rows[9], Row::Control(_, _)));
    }

    #[test]
    fn the_points_of_a_score_control_fill_the_score_column() {
        use crate::course::ScoreColumn;
        let mut ev = seven();
        ev.courses[0].kind = CourseKind::Score;
        // The last control, so its row stays the last with and without points.
        ev.courses[0].stops[7].points = Some(30);
        ev.courses[0].stops[3].points = Some(0);
        let cells = |ev: &FittedEvent| -> Vec<Cell> {
            let b = boxed_with(ev, 6.0, SheetLang::En, &header());
            let Row::Control(c, _) = &b.rows[9] else {
                panic!("{:?}", b.rows[9])
            };
            c.to_vec()
        };
        // Column A is the default; the code stays in B.
        let a = cells(&ev);
        assert_eq!(a[0], Cell::Text("30".into()));
        assert_eq!(a[1], Cell::Text("37".into()));
        // B replaces the code, H the extra text.
        ev.courses[0].score_column = ScoreColumn::B;
        let b = cells(&ev);
        assert_eq!(
            (b[0].clone(), b[1].clone()),
            (Cell::Empty, Cell::Text("30".into()))
        );
        ev.courses[0].score_column = ScoreColumn::H;
        assert_eq!(cells(&ev)[7], Cell::Text("30".into()));
        // None leaves the row as it is without points.
        let mut without = ev.clone();
        without.courses[0].stops[7].points = None;
        ev.courses[0].score_column = ScoreColumn::None;
        assert_eq!(cells(&ev), cells(&without));
        ev.courses[0].score_column = ScoreColumn::A;
        let b = boxed_with(&ev, 6.0, SheetLang::En, &header());
        let Row::Control(zero, _) = &b.rows[5] else {
            panic!()
        };
        assert_eq!(zero[0], Cell::Empty, "0 points show nothing");
    }

    /// `sampleevent8.ppen` read and its points taken as map mm (y flipped), without the fit.
    fn sample_event() -> FittedEvent {
        let path = format!(
            "{}/tests/fixtures/courses/ppen/sampleevent8.ppen",
            env!("CARGO_MANIFEST_DIR")
        );
        let raw = crate::course::read_ppen(&std::fs::read(path).unwrap()).unwrap();
        raw.map_points(
            |p| MapCoord::new((p.x_mm * 1000.0) as i32, (-p.y_mm * 1000.0) as i32),
            |o| o,
        )
    }

    /// The row after the control row with code `code`.
    fn after(b: &DescriptionBox, code: &str) -> Row {
        let i = b
            .rows
            .iter()
            .position(|r| matches!(r, Row::Control(c, _) if c[1] == Cell::Text(code.into())))
            .unwrap();
        b.rows[i + 1].clone()
    }

    #[test]
    fn titles_split_and_secondary_title() {
        let mut ev = seven();
        ev.courses[0].secondary_title = Some("Damen|Lang".into());
        let mut h = header();
        h.event = "Lübeck|Training".into();
        let b = boxed_with(&ev, 6.0, SheetLang::De, &h);
        assert_eq!(
            b.rows[..4],
            [
                Row::Title("Lübeck".into()),
                Row::Title("Training".into()),
                Row::SecondaryTitle("Damen".into()),
                Row::SecondaryTitle("Lang".into()),
            ]
        );
        // No line between lines of one title, a thick one between the two titles.
        let (lines_h, _) = lines(&b);
        let at = |row: usize| {
            lines_h
                .iter()
                .any(|(y, _)| close(*y, 0.15 + 6.0 * row as f64))
        };
        assert!(at(0) && !at(1) && at(2) && !at(3) && at(4));
        // An empty event title still takes its row.
        h.event = String::new();
        let b = boxed_with(&ev, 6.0, SheetLang::De, &h);
        assert_eq!(b.rows[0], Row::Title(String::new()));
    }

    #[test]
    fn score_rows_sorted_like_purple_pen() {
        use std::cmp::Ordering::*;
        assert_eq!(compare_codes("9", "31"), Less);
        assert_eq!(compare_codes("101", "31"), Greater);
        assert_eq!(compare_codes("101", "A1"), Less);
        assert_eq!(compare_codes("A1", "B"), Less);
        assert_eq!(compare_codes("+5", "4"), Greater);
        assert_eq!(compare_codes("99999999999", "1"), Greater);
        // NumberStyles.None: leading zeros are fine, spaces are not.
        assert_eq!(compare_codes("031", "31"), Equal);
        assert_eq!(compare_codes(" 5", "40"), Greater);
        let mut ev = seven();
        let codes = ["101", "31", "A1", "9", "32", "B2", "40"];
        for (c, code) in ev.controls[1..8].iter_mut().zip(codes) {
            c.code = code.into();
        }
        let course = &mut ev.courses[0];
        course.kind = CourseKind::Score;
        for (s, code) in course.stops[1..8].iter_mut().zip(codes) {
            s.control = code.into();
        }
        // The start last in the file still comes first.
        course.stops.rotate_left(1);
        let b = boxed_with(&ev, 6.0, SheetLang::De, &header());
        let order: Vec<Cell> = b.rows[2..]
            .iter()
            .map(|r| match r {
                Row::Control(c, _) => c[1].clone(),
                other => panic!("{other:?}"),
            })
            .collect();
        let text = |t: &str| Cell::Text(t.into());
        assert_eq!(
            order,
            [
                Cell::Empty,
                text("9"),
                text("31"),
                text("32"),
                text("40"),
                text("101"),
                text("A1"),
                text("B2")
            ]
        );
    }

    #[test]
    fn score_rows_go_by_points_before_codes() {
        // Purple Pen compares the points first, upwards; a control without points counts as 0.
        let mut ev = seven();
        let course = &mut ev.courses[0];
        course.kind = CourseKind::Score;
        // Codes 31 to 37 in file order.
        for (stop, points) in course.stops[1..8]
            .iter_mut()
            .zip([30, 10, 0, 20, 10, 0, 30])
        {
            stop.points = (points > 0).then_some(points);
        }
        let b = boxed_with(&ev, 6.0, SheetLang::De, &header());
        let codes: Vec<Cell> = b.rows[3..]
            .iter()
            .map(|r| match r {
                Row::Control(c, _) => c[1].clone(),
                other => panic!("{other:?}"),
            })
            .collect();
        let expected = ["33", "36", "32", "35", "34", "31", "37"];
        assert_eq!(codes, expected.map(|c| Cell::Text(c.into())));
    }

    #[test]
    fn score_start_rows_keep_the_file_order_of_their_controls() {
        // Purple Pen gives a start no code: two starts compare equal by code and then go by control id, the order
        // in which the file defines them, not the order of the course.
        let mut ev = seven();
        let mut second = ev.controls[0].clone();
        second.code = "STA2".into();
        second.description.as_mut().unwrap().columns[3] = Some("1.3".into());
        ev.controls.push(second);
        let course = &mut ev.courses[0];
        course.kind = CourseKind::Score;
        let mut stop = course.stops[0].clone();
        stop.control = "STA2".into();
        course.stops.insert(0, stop);
        course.legs.insert(0, course.legs[0].clone());
        let b = boxed_with(&ev, 6.0, SheetLang::De, &header());
        let starts: Vec<Option<Cell>> = b.rows[2..4]
            .iter()
            .map(|r| match r {
                Row::Control(c, _) => Some(c[5].clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            starts,
            [Some(Cell::Empty), Some(Cell::Symbol("1.3".into()))],
            "{:?}",
            &b.rows[2..4]
        );
    }

    #[test]
    fn map_flip_has_its_own_row() {
        // sampleevent8: 41 is a map exchange at the control, 75 a map exchange that flips the map (2018).
        let ev = sample_event();
        let b = scaled(&ev, 10_000);
        assert!(b.unknown_symbols.is_empty(), "{:?}", b.unknown_symbols);
        assert_eq!(after(&b, "75"), instruction("15.6", ""));
        assert_eq!(after(&b, "41"), instruction("13.5control", "0 m"));
        // 2004 has no 15.6: the flip is an ordinary exchange there.
        let mut ev = ev;
        for c in &mut ev.controls {
            if let Some(d) = &mut c.description {
                d.standard = "2004".into();
            }
        }
        let b = scaled(&ev, 10_000);
        assert_eq!(after(&b, "75"), instruction("13.5control", "0 m"));
    }

    #[test]
    fn map_exchanges_and_crossing_points() {
        let mut ev = seven();
        // 33 is a map exchange at the control; a crossing point between 35 and 36.
        ev.courses[0].stops[3].kind = Some(ControlKind::MapExchange);
        ev.controls.push(control(
            "CROSS1",
            ControlKind::CrossingPoint,
            (550, 0),
            [Some("13.3"), None, None, None, None, None],
        ));
        let course = &mut ev.courses[0];
        course.stops.insert(6, stop("CROSS1"));
        course.legs.insert(
            6,
            Leg {
                bends: Vec::new(),
                gaps: Vec::new(),
                marked_route: false,
                flag_part: None,
            },
        );
        let b = boxed(&ev, 6.0);
        assert_eq!(b.rows[6], instruction("13.5control", "0 m"));
        assert_eq!(b.rows[9], instruction("13.3", ""));
        // The crossing point does not count: the control after it is number 6.
        let Row::Control(cells, _) = &b.rows[10] else {
            panic!("{:?}", b.rows)
        };
        assert_eq!(cells[0], Cell::Text("6".into()));
    }

    use crate::course::extras::{CustomSymbol, StopExtras, SymbolText};
    use crate::course::{ControlTexts, DescriptionKind, DescriptionTexts, ScoreColumn};

    fn own_symbol(id: &str, show_key: bool, lang: &str, text: &str) -> CustomSymbol {
        CustomSymbol {
            iof_ref: id.into(),
            show_key,
            texts: vec![SymbolText {
                lang: lang.into(),
                plural: false,
                gender: String::new(),
                case: String::new(),
                modified_case: String::new(),
                text: text.into(),
            }],
        }
    }

    /// Lines around control 32 (stop 2): two of the control, two of the visit.
    fn with_lines(ev: &mut FittedEvent) -> FileDescriptions {
        ev.courses[0].id = Some(7);
        let n = ev.courses[0].stops.len() as i64;
        FileDescriptions {
            texts: DescriptionTexts {
                controls: [(
                    "32".to_string(),
                    ControlTexts {
                        description: None,
                        before: Some("a|b".into()),
                        after: Some("f".into()),
                    },
                )]
                .into(),
                visits: [(
                    102,
                    StopExtras {
                        text_before: Some("c".into()),
                        text_after: Some("d||e".into()),
                    },
                )]
                .into(),
                stops: [(7, (100..100 + n).collect())].into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn drawn(
        ev: &FittedEvent,
        d: &FileDescriptions,
        kind: DescriptionKind,
        n: u8,
    ) -> DescriptionBox {
        let shape = BoxShape { kind, columns: n };
        shaped(ev, 6.0, SheetLang::De, &header(), d, shape)
    }

    fn text_lines(b: &DescriptionBox) -> Vec<(TextGroup, &str)> {
        b.rows
            .iter()
            .filter_map(|r| match r {
                Row::Text(g, t) => Some((*g, t.as_str())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn text_lines_stand_around_their_control() {
        use TextGroup::*;
        let mut ev = seven();
        let d = with_lines(&mut ev);
        let b = drawn(&ev, &d, DescriptionKind::Symbols, 1);
        let at = |code: &str| {
            b.rows
                .iter()
                .position(|r| matches!(r, Row::Control(c, _) if c[1] == Cell::Text(code.into())))
                .unwrap()
        };
        let line = |g, t: &str| Row::Text(g, t.into());
        let (c31, c32) = (at("31"), at("32"));
        assert_eq!(
            b.rows[c31 + 1..c32],
            [
                line(BeforeControl, "a"),
                line(BeforeControl, "b"),
                line(BeforeVisit, "c")
            ]
        );
        assert_eq!(
            b.rows[c32 + 1..at("33")],
            [
                line(AfterVisit, "d"),
                line(AfterVisit, ""),
                line(AfterVisit, "e"),
                line(AfterControl, "f")
            ]
        );
        // No line between the rows of one group, a thick one between groups.
        let (h, _) = lines(&b);
        let top = |row: usize| {
            let y = 0.15 + row as f64 * 6.0;
            h.iter()
                .find(|(at, _)| close(*at, y))
                .map(|(_, w)| *w > 0.2)
        };
        assert_eq!(top(c31 + 1), Some(true));
        assert_eq!(top(c31 + 2), None);
        assert_eq!(top(c31 + 3), Some(true));
        assert_eq!(top(c32 + 2), None);
        assert_eq!(top(c32 + 4), Some(true));
        // Bold, from 0.2 of a cell on.
        let (_, x, _, size, bold) = texts(&b).into_iter().find(|t| t.0 == "f").unwrap();
        assert!(close(x, 0.15 + 1.2) && close(size, 3.0) && bold);
    }

    #[test]
    fn a_line_of_one_visit_prints_at_that_visit_only() {
        let mut ev = seven();
        let mut d = with_lines(&mut ev);
        d.texts.controls.clear();
        // Control 32 again at stop 4: the lines of visit 102 stay at stop 2.
        ev.courses[0].stops[4].control = "32".into();
        let b = drawn(&ev, &d, DescriptionKind::Symbols, 1);
        assert_eq!(text_lines(&b).len(), 4);
        // A variation has its own visits, found by its name.
        d.texts.stops.clear();
        assert!(text_lines(&drawn(&ev, &d, DescriptionKind::Symbols, 1)).is_empty());
        let name = ev.courses[0].name.clone();
        d.variations.insert(name, vec![1, 2, 3, 4, 102]);
        let b = drawn(&ev, &d, DescriptionKind::Symbols, 1);
        assert_eq!(text_lines(&b).len(), 4);
    }

    #[test]
    fn the_key_names_marked_symbols_when_no_text_is_shown() {
        let ev = seven();
        let used = ev.controls[1].description.as_ref().unwrap().columns[1]
            .clone()
            .unwrap();
        let of = |show, lang| FileDescriptions {
            texts: DescriptionTexts {
                symbols: vec![
                    own_symbol(&used, show, lang, "Ding"),
                    own_symbol("8.99", true, "de", "fremd"),
                ],
                ..Default::default()
            },
            ..Default::default()
        };
        let key = |b: &DescriptionBox| -> Vec<Row> {
            b.rows
                .iter()
                .filter(|r| matches!(r, Row::Key { .. }))
                .cloned()
                .collect()
        };
        let b = drawn(&ev, &of(true, "de"), DescriptionKind::Symbols, 1);
        let line = Row::Key {
            symbol: used.clone(),
            text: "Ding".into(),
        };
        assert_eq!(key(&b), std::slice::from_ref(&line));
        assert_eq!(b.rows.last(), Some(&line));
        let (_, x, _, size, bold) = texts(&b).into_iter().find(|t| t.0 == "= Ding").unwrap();
        assert!(close(x, 0.15 + 12.0) && close(size, 0.52 * 6.0) && !bold);
        for (d, kind, other) in [
            (of(false, "de"), DescriptionKind::Symbols, false),
            (of(false, "en"), DescriptionKind::Symbols, false),
            (of(true, "en"), DescriptionKind::Symbols, true),
            (of(true, "de"), DescriptionKind::Text, false),
            (of(true, "de"), DescriptionKind::SymbolsAndText, false),
            (of(false, "en"), DescriptionKind::Text, true),
        ] {
            let b = drawn(&ev, &d, kind, 1);
            assert!(key(&b).is_empty(), "{kind:?}");
            assert_eq!(b.other_language.len(), usize::from(other), "{kind:?}");
        }
    }

    #[test]
    fn width_and_lines_of_each_form() {
        let ev = seven();
        let d = FileDescriptions::default();
        let plain = drawn(&ev, &d, DescriptionKind::Symbols, 1);
        assert_eq!(plain, boxed(&ev, 6.0));
        let n = plain.rows.len();
        for (kind, columns, cells) in [
            (DescriptionKind::Symbols, 1, 8.0),
            (DescriptionKind::Text, 1, 8.0),
            (DescriptionKind::SymbolsAndText, 1, 13.0),
            (DescriptionKind::Symbols, 2, 16.6),
            (DescriptionKind::SymbolsAndText, 3, 40.2),
        ] {
            let b = drawn(&ev, &d, kind, columns);
            let (w, h) = b.element.rect.max;
            let rows = n.div_ceil(usize::from(columns));
            assert!(close(w, cells * 6.0 + 0.3), "{kind:?} {columns}: {w}");
            assert!(close(h, rows as f64 * 6.0 + 0.3), "{kind:?} {columns}: {h}");
        }
        // Text alone keeps the number and the code; the sentence starts right of them.
        let sentence = |b: &DescriptionBox, i: usize| match &b.rows[i] {
            Row::Control(_, s) => s.clone(),
            r => panic!("{r:?}"),
        };
        let b = drawn(&ev, &d, DescriptionKind::Text, 1);
        let words = sentence(&b, 3);
        assert!(!words.is_empty());
        let first = words.split(' ').next().unwrap();
        let t = texts(&b);
        assert!(t.iter().any(|t| t.0 == "31"));
        let line = t.iter().find(|t| t.0.starts_with(first)).unwrap();
        assert!(close(line.1, 0.15 + 2.15 * 6.0) && line.3 < 2.41 && !line.4);
        // Points in H keep their column, and nothing of C to G is drawn.
        let mut score = seven();
        score.courses[0].kind = CourseKind::Score;
        score.courses[0].score_column = ScoreColumn::H;
        score.courses[0].stops[1].points = Some(40);
        let b = drawn(&score, &d, DescriptionKind::Text, 1);
        assert!(texts(&b).iter().any(|t| t.0 == "40"));
        let (_, v) = lines(&b);
        assert!(v.iter().any(|l| close(l.0, 0.15 + 42.0)));
        assert!(!v.iter().any(|l| close(l.0, 0.15 + 24.0)));
    }

    #[test]
    fn columns_share_the_rows_and_close_with_a_thick_line() {
        assert_eq!(
            draw::places(7, 3),
            [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (2, 0), (2, 1)]
        );
        assert_eq!(draw::places(6, 3).last(), Some(&(2, 1)));
        let ev = seven();
        let d = FileDescriptions::default();
        let b = drawn(&ev, &d, DescriptionKind::Symbols, 2);
        let (long, short) = (b.rows.len().div_ceil(2), b.rows.len() / 2);
        let thick = |column: f64, row: usize| {
            b.element.items.iter().any(|i| {
                matches!(i, SheetItem::Shape { shape: Shape::Stroke { path, width, .. }, .. }
                    if path.len() == 2
                        && close(*width, 0.3)
                        && close(path[0].0, 0.15 + column * 8.6 * 6.0)
                        && close(path[1].0, 0.15 + (column * 8.6 + 8.0) * 6.0)
                        && close(path[0].1, 0.15 + row as f64 * 6.0))
            })
        };
        assert!(thick(0.0, 0) && thick(0.0, long) && thick(1.0, 0) && thick(1.0, short));
        // Never more columns than rows.
        let mut short = seven();
        short.courses[0].stops.truncate(1);
        short.courses[0].legs.clear();
        let b = drawn(&short, &d, DescriptionKind::Symbols, 4);
        assert_eq!(b.rows.len(), 3);
        assert!(close(b.element.rect.max.0, (3.0 * 8.0 + 1.2) * 6.0 + 0.3));
    }

    #[test]
    fn long_and_odd_texts_stay_in_their_row() {
        let long = "lang ".repeat(2000);
        let word = "x".repeat(400);
        for text in [long.as_str(), &word, " ", "||", "\t\n", "ä ö\u{301} ü"] {
            let mut ev = seven();
            let mut d = with_lines(&mut ev);
            let own = d.texts.controls.get_mut("32").unwrap();
            own.description = Some(text.into());
            own.before = Some(text.into());
            for kind in [DescriptionKind::Text, DescriptionKind::SymbolsAndText] {
                let b = drawn(&ev, &d, kind, 1);
                let (w, h) = b.element.rect.max;
                for (t, x, y, size, bold) in texts(&b) {
                    let right = x + crate::render::fonts::text_width(
                        &t,
                        crate::render::fonts::face(bold, false),
                    ) * size;
                    assert!(x >= 0.0 && right <= w + 1e-6, "{t}: {right}");
                    // A baseline and the ink around it lie in one row: 0.15 mm is half the thick line.
                    assert!(y > 0.0 && y < h && size > 0.0, "{t}");
                    let (top, bottom) = (
                        y - crate::render::fonts::ASCENT * size - 0.15,
                        y + crate::render::fonts::DESCENT * size - 0.15,
                    );
                    let row = ((top + 1e-6) / 6.0).floor();
                    assert!(bottom <= (row + 1.0) * 6.0 + 1e-6, "{t}: {top} to {bottom}");
                }
            }
        }
    }

    #[test]
    fn many_lines_of_one_text_stay_few_rows_and_lose_nothing() {
        let mut ev = seven();
        let mut d = with_lines(&mut ev);
        let own = d.texts.controls.get_mut("32").unwrap();
        own.before = Some("z|".repeat(4_000));
        let b = drawn(&ev, &d, DescriptionKind::Symbols, 1);
        let lines = text_lines(&b);
        let before: Vec<_> = lines
            .iter()
            .filter(|l| l.0 == TextGroup::BeforeControl)
            .collect();
        assert_eq!(before.len(), rows::MAX_TEXT_LINES);
        let letters: usize = before.iter().map(|l| l.1.matches('z').count()).sum();
        assert_eq!(letters, 4_000);
    }

    #[test]
    fn empty_texts_make_no_description() {
        let mut ev = seven();
        let mut d = with_lines(&mut ev);
        for c in &mut ev.controls {
            c.description = None;
        }
        assert!(d.any());
        let own = d.texts.controls.get_mut("32").unwrap();
        *own = ControlTexts {
            description: Some(String::new()),
            ..Default::default()
        };
        assert!(d.any() && has_descriptions(&ev.courses[0], &ev, &d));
        d.texts.visits.get_mut(&102).unwrap().text_before = None;
        d.texts.visits.get_mut(&102).unwrap().text_after = Some(String::new());
        assert!(!d.any() && !has_descriptions(&ev.courses[0], &ev, &d));
    }

    #[test]
    fn an_own_text_replaces_the_sentence_and_makes_a_description() {
        let mut ev = seven();
        let mut d = with_lines(&mut ev);
        d.texts.controls.get_mut("32").unwrap().description = Some("am Tor".into());
        let b = drawn(&ev, &d, DescriptionKind::SymbolsAndText, 1);
        assert!(
            b.rows
                .iter()
                .any(|r| matches!(r, Row::Control(_, s) if s == "am Tor"))
        );
        for c in &mut ev.controls {
            c.description = None;
        }
        assert!(has_descriptions(&ev.courses[0], &ev, &d));
        assert!(!has_descriptions(
            &ev.courses[0],
            &ev,
            &FileDescriptions::default()
        ));
    }
}
