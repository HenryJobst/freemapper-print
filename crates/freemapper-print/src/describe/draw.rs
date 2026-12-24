// SPDX-License-Identifier: AGPL-3.0-or-later

//! The drawing of the description box, as Purple Pen's `DescriptionRenderer.cs` lays it out.

use super::symbols::{Standard, SymbolGeometry, symbol};
use super::{BoxShape, Cell, Row};
use crate::course::DescriptionKind;
use crate::render::fonts::{ASCENT, DESCENT, FontFace, face, text_width};
use crate::render::page::{Cap, DirectColour, FillRule, Join, PaperBox, Pt, Shape, SheetItem};
use crate::sheet::PlacedElement;

/// Line widths in cells (Purple Pen's `thickDescriptionLine` 5 and `thinDescriptionLine` 2.5 per 100).
const THICK: f64 = 0.05;
const THIN: f64 = 0.025;
/// Text sizes in em per cell (Purple Pen's sizes with Arial, whose metrics Arimo shares).
const TITLE_EM: f64 = 0.56;
const COLUMN_A_EM: f64 = 0.63;
const COLUMN_B_EM: f64 = 0.56;
const COLUMN_F_EM: f64 = 0.50;
const COLUMN_F_SMALL_EM: f64 = 0.42;
const INSTRUCTION_EM: f64 = 0.56;
const TEXT_EM: f64 = 0.40;
const KEY_EM: f64 = 0.52;
const TEXT_LINE_EM: f64 = 0.50;
/// Distance of two lines of wrapped text, em (Arial's ascent, descent and line gap).
const LINE_SPACING: f64 = 2355.0 / 2048.0;
/// Width of the symbol columns A to H in cells.
const WIDTH: f64 = 8.0;
/// Width of a row with symbols and text in cells.
const WIDTH_WITH_TEXT: f64 = 13.0;
/// Space between two columns of the box in cells.
const COLUMN_GAP: f64 = 0.6;
/// Segments of a circle of a symbol drawn as a polygon.
const CIRCLE_SEGMENTS: usize = 48;

/// Whether `row` goes on where `before` stopped, without a line between them.
fn runs_on(before: &Row, row: &Row) -> bool {
    match (before, row) {
        (Row::Title(_), Row::Title(_)) | (Row::SecondaryTitle(_), Row::SecondaryTitle(_)) => true,
        (Row::Text(a, _), Row::Text(b, _)) => a == b,
        _ => false,
    }
}

/// The column of each of `n` rows and its place there: the first columns take the rows left over.
pub(super) fn places(n: usize, columns: usize) -> Vec<(usize, usize)> {
    let (short, long) = (n / columns, n % columns);
    (0..columns)
        .flat_map(|c| (0..short + usize::from(c < long)).map(move |r| (c, r)))
        .collect()
}

/// The vertical lines of `row`: place and width in cells.
fn verticals(row: &Row, kind: DescriptionKind, points_in_h: bool) -> Vec<(f64, f64)> {
    let mut lines = vec![(0.0, THICK)];
    if kind == DescriptionKind::SymbolsAndText {
        if !matches!(row, Row::Title(_) | Row::SecondaryTitle(_) | Row::Text(..)) {
            lines.push((WIDTH, THICK));
        }
        lines.push((WIDTH_WITH_TEXT, THICK));
    } else {
        lines.push((WIDTH, THICK));
    }
    match row {
        Row::Header(boxes) if boxes.len() == 3 => lines.extend([(3.0, THICK), (6.0, THICK)]),
        Row::Header(_) => lines.push((3.0, THICK)),
        Row::Control(..) if kind == DescriptionKind::Text => {
            lines.extend([(1.0, THIN), (2.0, THICK)]);
            if points_in_h {
                lines.push((7.0, THICK));
            }
        }
        Row::Control(..) => lines.extend([
            (1.0, THIN),
            (2.0, THIN),
            (3.0, THICK),
            (4.0, THIN),
            (5.0, THIN),
            (6.0, THICK),
            (7.0, THIN),
        ]),
        _ => {}
    }
    lines
}

/// The drawing of `rows`: white background, lines, symbols and texts. `points_in_h` keeps column H beside the
/// sentences of a box with text alone.
pub(super) fn draw(
    rows: &[Row],
    shape: BoxShape,
    cell: f64,
    standard: Standard,
    points_in_h: bool,
) -> PlacedElement {
    let columns = usize::from(shape.columns).clamp(1, rows.len().max(1));
    let places = places(rows.len(), columns);
    let with_text = shape.kind == DescriptionKind::SymbolsAndText;
    let text_only = shape.kind == DescriptionKind::Text;
    let full = if with_text { WIDTH_WITH_TEXT } else { WIDTH };
    let thick = THICK * cell;
    let thin = THIN * cell;
    let (ox, oy) = (thick / 2.0, thick / 2.0);
    let gaps = (columns - 1) as f64;
    let width = (full * columns as f64 + COLUMN_GAP * gaps) * cell + thick;
    let height = rows.len().div_ceil(columns) as f64 * cell + thick;
    let rect = PaperBox {
        min: (0.0, 0.0),
        max: (width, height),
    };
    let mut items = vec![SheetItem::Shape {
        colour: DirectColour::WHITE,
        shape: Shape::Fill {
            rings: vec![vec![
                (0.0, 0.0),
                (width, 0.0),
                (width, height),
                (0.0, height),
            ]],
            rule: FillRule::EvenOdd,
        },
    }];
    let mut line = |a: Pt, b: Pt, w: f64| {
        items.push(SheetItem::Shape {
            colour: DirectColour::BLACK,
            shape: Shape::Stroke {
                path: vec![a, b],
                closed: false,
                width: w,
                cap: Cap::Flat,
                join: Join::Miter,
            },
        });
    };
    // Purple Pen's thick line counter: a thick top line whenever it is 0.
    let mut counter = 0;
    for (r, row) in rows.iter().enumerate() {
        let (column, place) = places[r];
        let y0 = oy + place as f64 * cell;
        let left = column as f64 * (full + COLUMN_GAP);
        let x = |cells: f64| ox + (left + cells) * cell;
        if place == 0 {
            counter = 0;
        }
        if place == 0 || !runs_on(&rows[r - 1], row) {
            let w = if !matches!(row, Row::Control(..)) || counter == 0 {
                thick
            } else {
                thin
            };
            line((x(0.0), y0), (x(full), y0), w);
        }
        if places.get(r + 1).is_none_or(|next| next.0 != column) {
            line((x(0.0), y0 + cell), (x(full), y0 + cell), thick);
        }
        let (top, bottom) = (y0 - thick / 2.0, y0 + cell + thick / 2.0);
        for (at, w) in verticals(row, shape.kind, points_in_h) {
            line((x(at), top), (x(at), bottom), w * cell);
        }
        counter = match row {
            Row::Control(cells, _) if matches!(cells[0], Cell::Symbol(_)) => 0,
            Row::Control(..) => (counter + 1) % 3,
            _ => 0,
        };
    }

    for (row, (column, place)) in rows.iter().zip(places) {
        let y0 = oy + place as f64 * cell;
        let left = column as f64 * (full + COLUMN_GAP);
        let x = |cells: f64| ox + (left + cells) * cell;
        let span = |from: f64, to: f64| (x(from), y0, x(to), y0 + cell);
        let sentence =
            |s: &str, from: f64, to: f64| wrapped(s, span(from, to), TEXT_EM * cell, false);
        match row {
            Row::Title(t) | Row::SecondaryTitle(t) => {
                items.extend(text(t, span(0.0, full), TITLE_EM * cell, true));
            }
            Row::Header(boxes) => {
                let edges: &[f64] = if boxes.len() == 3 {
                    &[0.0, 3.0, 6.0, 8.0]
                } else {
                    &[0.0, 3.0, 8.0]
                };
                for (i, b) in boxes.iter().enumerate() {
                    items.extend(text(b, span(edges[i], edges[i + 1]), TITLE_EM * cell, true));
                }
            }
            Row::Control(cells, words) => {
                if text_only {
                    let to = if points_in_h { 6.85 } else { 7.85 };
                    items.extend(sentence(words, 2.15, to));
                } else if with_text {
                    items.extend(sentence(words, 8.15, 12.85));
                }
                for (i, c) in cells.iter().enumerate() {
                    if text_only && !(i < 2 || i == 7 && points_in_h) {
                        continue;
                    }
                    let at = span(i as f64, i as f64 + 1.0);
                    match c {
                        Cell::Empty => {}
                        Cell::Symbol(id) => {
                            if let Some(g) = symbol(id, standard) {
                                items.extend(symbol_items(g, (at.0, at.1), cell));
                            }
                        }
                        Cell::Text(t) if i == 0 => {
                            items.extend(text(t, at, COLUMN_A_EM * cell, true));
                        }
                        Cell::Text(t) if i == 5 => {
                            items.extend(column_f(t, at, cell, thin));
                        }
                        Cell::Text(t) => items.extend(text(t, at, COLUMN_B_EM * cell, false)),
                    }
                }
            }
            Row::Text(_, t) => {
                items.extend(wrapped(t, span(0.20, full), TEXT_LINE_EM * cell, true));
            }
            Row::Key {
                symbol: id,
                text: t,
            } => {
                if let Some(g) = symbol(id, standard) {
                    items.extend(symbol_items(g, (x(1.0), y0), cell));
                }
                let line = format!("= {t}").replace(char::is_whitespace, " ");
                items.extend(line_of(&line, span(2.0, WIDTH), KEY_EM * cell, false, true));
            }
            Row::Instruction {
                sentence: words, ..
            } if text_only => {
                items.extend(sentence(words, 0.15, 7.85));
            }
            Row::Instruction {
                symbol: id,
                text: t,
                sentence: words,
            } => {
                if with_text {
                    items.extend(sentence(words, 8.15, 12.85));
                }
                if let Some(g) = id.as_deref().and_then(|id| symbol(id, standard)) {
                    items.extend(symbol_items(g, (x(0.0), y0), cell));
                }
                items.extend(text(t, span(3.0, 5.0), INSTRUCTION_EM * cell, true));
            }
        }
    }
    PlacedElement { items, rect }
}

/// One line of `s` centred in `rect` (left, top, right, bottom) as Purple Pen's `DrawSingleLineText` places it:
/// the middle of ascent and descent on the middle of the rectangle. Text wider than the rectangle shrinks to
/// 95 % of the size that fits. `None` for an empty text.
fn text(s: &str, rect: (f64, f64, f64, f64), em: f64, bold: bool) -> Option<SheetItem> {
    line_of(s, rect, em, bold, false)
}

/// [`text`], flush `left` when asked for.
fn line_of(
    s: &str,
    rect: (f64, f64, f64, f64),
    em: f64,
    bold: bool,
    left: bool,
) -> Option<SheetItem> {
    if s.is_empty() {
        return None;
    }
    let f = face(bold, false);
    let available = rect.2 - rect.0;
    let mut size = em;
    let mut w = text_width(s, f) * size;
    if w > available {
        size *= available / w * 0.95;
        w = text_width(s, f) * size;
    }
    let cx = (rect.0 + rect.2) / 2.0;
    let cy = (rect.1 + rect.3) / 2.0;
    let x = if left { rect.0 } else { cx - w / 2.0 };
    let baseline = cy + (ASCENT - DESCENT) / 2.0 * size;
    Some(text_item(s, (x, baseline), size, bold))
}

fn text_item(s: &str, origin: Pt, size: f64, bold: bool) -> SheetItem {
    SheetItem::Shape {
        colour: DirectColour::BLACK,
        shape: Shape::Text {
            origin,
            size,
            bold,
            italic: false,
            text: s.to_string(),
            rotation: 0.0,
            stroke: None,
        },
    }
}

/// `s` flush left in `rect`, wrapped at spaces and centred in height, as Purple Pen's `RenderWrappedText`: the size
/// shrinks from `em` by 5 % steps until the lines fit.
fn wrapped(s: &str, rect: (f64, f64, f64, f64), em: f64, bold: bool) -> Vec<SheetItem> {
    if s.trim().is_empty() {
        return Vec::new();
    }
    let s = s.replace(char::is_whitespace, " ");
    let f = face(bold, false);
    let (width, height) = (rect.2 - rect.0, rect.3 - rect.1);
    let height_of =
        |lines: f64, size: f64| (ASCENT + DESCENT + (lines - 1.0) * LINE_SPACING) * size;
    // No size at which even lines without a gap are too many needs wrapping, so a long text costs few rounds.
    let ink = text_width(&s.replace(' ', ""), f);
    let mut size = em;
    let lines = loop {
        if height_of((ink * size / width - 1e-9).ceil().max(1.0), size) <= height {
            let lines = wrap(&s, f, width / size);
            if height_of(lines.len() as f64, size) <= height {
                break lines;
            }
        }
        size *= 0.95;
    };
    let top = (rect.1 + rect.3 - height_of(lines.len() as f64, size)) / 2.0;
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| !l.is_empty())
        .map(|(i, l)| {
            let baseline = top + (ASCENT + i as f64 * LINE_SPACING) * size;
            text_item(l, (rect.0, baseline), size, bold)
        })
        .collect()
}

/// `s` in lines of at most `width` em. A line ends at a space; a word wider than a line is cut between letters.
fn wrap(s: &str, f: FontFace, width: f64) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut rest = s;
    loop {
        let (mut end, mut used, mut letters) = (0, 0.0, false);
        while end < rest.len() {
            let tail = &rest[end..];
            let first = tail.chars().next().map_or(1, char::len_utf8);
            let len = if letters || tail.starts_with(' ') {
                first
            } else {
                tail.find(' ').unwrap_or(tail.len())
            };
            let w = text_width(&tail[..len], f);
            if used + w > width {
                if end > 0 {
                    break;
                }
                if len > first {
                    letters = true;
                    continue;
                }
            }
            end += len;
            used += w;
        }
        let (line, tail) = rest.split_at(end);
        if tail.is_empty() {
            lines.push(line);
            return lines;
        }
        lines.push(line.trim_end_matches(' '));
        rest = tail.trim_start_matches(' ');
        if rest.is_empty() {
            return lines;
        }
    }
}

/// Column F text in the forms of Purple Pen's `RenderColumnFText`: `a|b` as two lines, `a/b` with a diagonal
/// from the top right to the bottom left, `a` above it in the top left and `b` below in the bottom right;
/// otherwise one line. Every `x` prints as `×`.
fn column_f(s: &str, rect: (f64, f64, f64, f64), cell: f64, thin: f64) -> Vec<SheetItem> {
    let s = s.replace('x', "\u{d7}");
    let (l, t, r, b) = rect;
    let (w, h) = (r - l, b - t);
    let small = COLUMN_F_SMALL_EM * cell;
    if let Some((first, second)) = s.split_once('|') {
        let mid = t + h / 2.0;
        return [
            text(first, (l, t, r, mid), small, false),
            text(second, (l, mid, r, b), small, false),
        ]
        .into_iter()
        .flatten()
        .collect();
    }
    if let Some((first, second)) = s.split_once('/') {
        let mid = t + h / 2.0;
        let mut items = vec![SheetItem::Shape {
            colour: DirectColour::BLACK,
            shape: Shape::Stroke {
                path: vec![(r, t), (l, b)],
                closed: false,
                width: thin,
                cap: Cap::Flat,
                join: Join::Miter,
            },
        }];
        items.extend(text(first, (l, t, l + w * 0.63, mid), small, false));
        items.extend(text(second, (l + w * 0.37, mid, r, b), small, false));
        return items;
    }
    text(&s, rect, COLUMN_F_EM * cell, false)
        .into_iter()
        .collect()
}

/// The shapes of symbol `g` with its top-left corner at `at`, `cell` mm per cell.
fn symbol_items(g: &SymbolGeometry, at: Pt, cell: f64) -> Vec<SheetItem> {
    let p = |q: &Pt| (at.0 + q.0 * cell, at.1 + q.1 * cell);
    let black = |shape| SheetItem::Shape {
        colour: DirectColour::BLACK,
        shape,
    };
    let mut items = Vec::new();
    for ring in &g.fills {
        items.push(black(Shape::Fill {
            rings: vec![ring.iter().map(p).collect()],
            rule: FillRule::EvenOdd,
        }));
    }
    for s in &g.strokes {
        items.push(black(Shape::Stroke {
            path: s.points.iter().map(p).collect(),
            closed: s.closed,
            width: s.width * cell,
            cap: if s.round_ends { Cap::Round } else { Cap::Flat },
            join: if s.round_corners {
                Join::Round
            } else {
                Join::Miter
            },
        }));
    }
    for c in &g.circles {
        let centre = p(&c.centre);
        let ring: Vec<Pt> = (0..CIRCLE_SEGMENTS)
            .map(|i| {
                let a = i as f64 / CIRCLE_SEGMENTS as f64 * std::f64::consts::TAU;
                (
                    centre.0 + c.radius * cell * a.cos(),
                    centre.1 + c.radius * cell * a.sin(),
                )
            })
            .collect();
        items.push(black(match c.stroke {
            Some(w) => Shape::Stroke {
                path: ring,
                closed: true,
                width: w * cell,
                cap: Cap::Flat,
                join: Join::Round,
            },
            None => Shape::Fill {
                rings: vec![ring],
                rule: FillRule::EvenOdd,
            },
        }));
    }
    items
}
