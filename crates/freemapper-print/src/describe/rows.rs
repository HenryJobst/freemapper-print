// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rows of the description box, in the order of Purple Pen's `DescriptionFormatter.cs`.

use super::symbols::{
    Standard, control_text, custom_symbol_text, directive_text, symbol, symbol_text, text_lang,
};
use super::{BoxSource, Cell, Row, TextGroup};
use crate::course::{ControlKind, Course, CourseKind, DescriptionKind, FittedEvent, LegFlagKind};
use crate::omap::MapCoord;

/// The rows of a box and what could not be shown in them.
pub(super) struct Rows {
    pub rows: Vec<Row>,
    pub unknown_symbols: Vec<String>,
    pub other_language: Vec<String>,
}

/// Most rows of one text. The last row takes the rest, `|` included, so nothing is lost; without a limit one text
/// of 10,000 `|` at a control many courses visit would ask for millions of rows.
pub(super) const MAX_TEXT_LINES: usize = 50;

/// The rows of `text`, one per part between `|`; none for an empty or missing text.
fn text_rows(group: TextGroup, text: Option<&String>) -> impl Iterator<Item = Row> + '_ {
    text.filter(|t| !t.is_empty())
        .into_iter()
        .flat_map(|t| t.splitn(MAX_TEXT_LINES, '|'))
        .map(move |t| Row::Text(group, t.to_string()))
}

/// `id` when the standard knows it, else `None` with the id added to `unknown` once.
fn known(id: &str, standard: Standard, unknown: &mut Vec<String>) -> Option<String> {
    if symbol(id, standard).is_some() {
        Some(id.to_string())
    } else {
        if !unknown.iter().any(|u| u == id) {
            unknown.push(id.to_string());
        }
        None
    }
}

/// `metres` rounded to 10 m (ties to even, as .NET's `Math.Round`), as "400 m".
fn distance_text(metres: f64) -> String {
    format!("{} m", ((metres / 10.0).round_ties_even() * 10.0) as i64)
}

/// The box of a description row that holds the points of a score control: column A is box 0, B box 1, H box 7.
fn score_box(column: crate::course::ScoreColumn) -> Option<usize> {
    use crate::course::ScoreColumn;
    match column {
        ScoreColumn::A => Some(0),
        ScoreColumn::B => Some(1),
        ScoreColumn::H => Some(7),
        ScoreColumn::None => None,
    }
}

/// The stops of `course` in the order of their rows: file order, and for a score course the order of Purple
/// Pen's `CourseView.CreateScoreCourseView` (commit 201417f): by control kind (map issue point, start, map exchange,
/// control; the enum order of `ControlPointKind`), then by points (upwards, none
/// counts as 0), then by code ([`compare_codes`]), then by control id. Purple Pen gives starts and map exchanges no code, so they
/// compare equal there and go by control id; the position of the control in the file stands in for its id.
fn order(course: &Course<MapCoord>, event: &FittedEvent, score: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..course.stops.len()).collect();
    if !score {
        return order;
    }
    let control = |i: usize| {
        let code = &course.stops[i].control;
        event.controls.iter().position(|c| &c.code == code)
    };
    let rank = |i: usize| match control(i).map(|k| &event.controls[k]) {
        Some(c) if c.is_map_issue() => 0,
        Some(c) if c.kind == ControlKind::Start => 1,
        Some(c) if c.kind == ControlKind::MapExchange => 2,
        Some(c) if c.kind == ControlKind::Control => 3,
        _ => 4,
    };
    let points = |i: usize| course.stops[i].points.unwrap_or(0);
    order.sort_by(|&a, &b| {
        rank(a)
            .cmp(&rank(b))
            .then_with(|| points(a).cmp(&points(b)))
            .then_with(|| {
                if rank(a) == 3 && rank(b) == 3 {
                    compare_codes(&course.stops[a].control, &course.stops[b].control)
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| control(a).cmp(&control(b)))
    });
    order
}

/// Purple Pen's `Util.CompareCodes` (commit 201417f): codes that are whole numbers come first in numeric order,
/// then the others in text order. A whole number is what `int.TryParse` with `NumberStyles.None` takes: digits
/// only, no sign or spaces, within `i32`. Purple Pen compares the others by the current culture; this compares
/// them by Unicode code points.
pub fn compare_codes(a: &str, b: &str) -> std::cmp::Ordering {
    let int = |s: &str| {
        if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) {
            s.parse::<i32>().ok()
        } else {
            None
        }
    };
    match (int(a), int(b)) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.cmp(b),
    }
}

pub(super) fn rows(source: &BoxSource<'_>, shown: DescriptionKind, standard: Standard) -> Rows {
    let BoxSource {
        course,
        event,
        descriptions,
        header,
        lang,
        map_scale,
    } = *source;
    let mut unknown_symbols = Vec::new();
    let unknown = &mut unknown_symbols;
    let words = text_lang(lang);
    let instruction = |symbol: Option<String>, text: String| Row::Instruction {
        sentence: symbol
            .as_deref()
            .and_then(|id| directive_text(id, &text, words))
            .unwrap_or_default(),
        symbol,
        text,
    };
    let own_symbols = &descriptions.texts.symbols;
    let mut key: Vec<(String, String)> = Vec::new();
    let mut other_language: Vec<String> = Vec::new();
    // Purple Pen splits both titles at `|` and draws an empty event title as an empty row.
    let mut rows: Vec<Row> = header
        .event
        .split('|')
        .map(|t| Row::Title(t.to_string()))
        .collect();
    if let Some(secondary) = &course.secondary_title {
        rows.extend(
            secondary
                .split('|')
                .map(|t| Row::SecondaryTitle(t.to_string())),
        );
    }
    let score = course.kind == CourseKind::Score;
    rows.push(Row::Header(if score {
        let count = crate::overprint::control_count(course, event);
        let text = symbol_text("number_controls", lang).unwrap_or("{0}");
        vec![
            header.course.clone(),
            text.replace("{0}", &count.to_string()),
        ]
    } else {
        let unit = |v: &str, u: &str| {
            if v.is_empty() {
                String::new()
            } else {
                format!("{v} {u}")
            }
        };
        vec![
            header.course.clone(),
            unit(&header.length_km, "km"),
            unit(&header.climb_m, "m"),
        ]
    }));

    let control_of = |i: usize| {
        let code = &course.stops.get(i)?.control;
        event.controls.iter().find(|c| &c.code == code)
    };
    // The control kind of stop `i` as Purple Pen sees it: a map exchange at a normal control stays a control.
    let kind_of = |i: usize| {
        let control = control_of(i)?;
        Some(match course.stops[i].kind {
            None | Some(ControlKind::MapExchange) => control.kind,
            Some(k) => k,
        })
    };
    let is_issue = |i: usize| {
        kind_of(i) == Some(ControlKind::Start) && control_of(i).is_some_and(|c| c.is_map_issue())
    };
    // The length of leg `i`; `flagged` stops at the bend up to which its beginning is flagged.
    let length_m = |i: usize, flagged: bool| -> Option<f64> {
        let leg = course.legs.get(i)?;
        let mut points = vec![control_of(i)?.position?];
        points.extend(&leg.bends);
        points.push(control_of(i + 1)?.position?);
        let part = leg
            .flag_part
            .filter(|p| flagged && !leg.marked_route && p.kind == LegFlagKind::Beginning);
        if let Some(part) = part
            && let Some(bend) = leg.bends.iter().position(|b| *b == part.at)
        {
            points.truncate(bend + 2);
        }
        let mm: f64 = points
            .windows(2)
            .map(|w| {
                let dx = f64::from(w[1].x) - f64::from(w[0].x);
                let dy = f64::from(w[1].y) - f64::from(w[0].y);
                dx.hypot(dy) / 1000.0
            })
            .sum();
        Some(mm * f64::from(map_scale) / 1000.0)
    };
    let leg_m = |i: usize| length_m(i, false);
    // The same numbers as on the map: the overprint counts from the course's first control number.
    let mut number = u64::from(course.first_control_number).saturating_sub(1);
    let n = course.stops.len();
    for i in order(course, event, score) {
        let (Some(control), Some(kind)) = (control_of(i), kind_of(i)) else {
            continue;
        };
        let prev = i.checked_sub(1).and_then(kind_of);
        let next = kind_of(i + 1);
        let listed = if score {
            matches!(kind, ControlKind::Control | ControlKind::Start)
        } else {
            !(kind == ControlKind::CrossingPoint && prev == Some(ControlKind::CrossingPoint))
                && !(kind == ControlKind::MapExchange && i + 1 == n)
        };
        let columns = control.description.as_ref();
        let column = |c: usize| columns.and_then(|d| d.columns[c].clone());
        let own = descriptions.control(&control.code);
        let visit = descriptions.visit(course, i);
        if listed {
            rows.extend(text_rows(
                TextGroup::BeforeControl,
                own.and_then(|t| t.before.as_ref()),
            ));
            rows.extend(text_rows(
                TextGroup::BeforeVisit,
                visit.and_then(|t| t.text_before.as_ref()),
            ));
            match kind {
                ControlKind::Start if is_issue(i) => {
                    let id = column(0).unwrap_or_else(|| "13.6".into());
                    rows.push(instruction(
                        known(&id, standard, unknown),
                        leg_m(i).map(distance_text).unwrap_or_default(),
                    ));
                }
                ControlKind::Finish => {
                    // The way to the finish decides its symbol: flagged whole (14.1) or at its end (14.2).
                    let last = i.checked_sub(1).and_then(|l| course.legs.get(l));
                    let id = match last {
                        Some(l) if l.marked_route => "14.1".to_string(),
                        Some(l) if l.flag_part.is_some_and(|p| p.kind == LegFlagKind::End) => {
                            "14.2".to_string()
                        }
                        _ => column(0).unwrap_or_else(|| "14.3".into()),
                    };
                    rows.push(instruction(
                        known(&id, standard, unknown),
                        i.checked_sub(1)
                            .and_then(leg_m)
                            .map(distance_text)
                            .unwrap_or_default(),
                    ));
                }
                ControlKind::CrossingPoint => {
                    let id = column(0).unwrap_or_else(|| "13.3".into());
                    rows.push(instruction(known(&id, standard, unknown), String::new()));
                }
                _ => {
                    let mut cells: [Cell; 8] = Default::default();
                    if matches!(kind, ControlKind::Start | ControlKind::MapExchange) {
                        cells[0] = Cell::Symbol("start".into());
                    }
                    if kind == ControlKind::Control {
                        number += 1;
                        if !score {
                            cells[0] = Cell::Text(number.to_string());
                        }
                        cells[1] = Cell::Text(control.code.clone());
                    }
                    let own_sentence = own
                        .and_then(|t| t.description.as_deref())
                        .filter(|t| !t.is_empty());
                    for c in 0..6 {
                        if let Some(id) = column(c)
                            && let Some(id) = known(&id, standard, unknown)
                        {
                            let own_symbol = own_symbols.iter().rev().find(|s| s.iof_ref == id);
                            let in_words = match shown {
                                DescriptionKind::Symbols => own_symbol.is_some_and(|s| s.show_key),
                                _ => own_sentence.is_none(),
                            };
                            if in_words && own_symbol.is_some_and(|s| !s.texts.is_empty()) {
                                match custom_symbol_text(own_symbols, &id, words) {
                                    None if !other_language.contains(&id) => {
                                        other_language.push(id.clone());
                                    }
                                    Some(t)
                                        if shown == DescriptionKind::Symbols
                                            && !key.iter().any(|(k, _)| *k == id) =>
                                    {
                                        key.push((id.clone(), t.to_string()));
                                    }
                                    _ => {}
                                }
                            }
                            cells[c + 2] = Cell::Symbol(id);
                        }
                    }
                    if let Some(text) = columns.and_then(|d| d.column_f_text.clone()) {
                        cells[5] = Cell::Text(text);
                    }
                    // The points of a score control go into the box of the course's score column, in place of
                    // what it held (column B replaces the code, H the extra text), as Purple Pen does.
                    if score
                        && kind == ControlKind::Control
                        && let Some(points) = course.stops[i].points.filter(|p| *p > 0)
                        && let Some(box_index) = score_box(course.score_column)
                    {
                        cells[box_index] = Cell::Text(points.to_string());
                    }
                    let sentence = control_text(kind, columns, own_sentence, own_symbols, words);
                    rows.push(Row::Control(Box::new(cells), sentence));
                }
            }
            rows.extend(text_rows(
                TextGroup::AfterVisit,
                visit.and_then(|t| t.text_after.as_ref()),
            ));
            rows.extend(text_rows(
                TextGroup::AfterControl,
                own.and_then(|t| t.after.as_ref()),
            ));
        }
        if score {
            continue;
        }
        // Map exchange rows.
        if next == Some(ControlKind::MapExchange) {
            rows.push(instruction(
                known("13.5", standard, unknown),
                leg_m(i).map(distance_text).unwrap_or_default(),
            ));
        } else if course.stops[i].kind == Some(ControlKind::MapExchange)
            && kind == ControlKind::Control
            && i > 0
        {
            // A map flip has its own symbol from 2018 on (Purple Pen's `exchangeIsFlip`).
            rows.push(
                if course.stops[i].map_flip && standard != Standard::Iof2004 {
                    instruction(known("15.6", standard, unknown), String::new())
                } else {
                    instruction(known("13.5control", standard, unknown), "0 m".into())
                },
            );
        }
        // A marked route, or one at the beginning of the leg, that does not end at the finish or a map exchange.
        // The route from a map issue point stands in the point's own row.
        let flagged = course.legs.get(i).is_some_and(|l| {
            l.marked_route || l.flag_part.is_some_and(|p| p.kind != LegFlagKind::End)
        });
        if flagged
            && !is_issue(i)
            && !matches!(
                next,
                Some(ControlKind::Finish | ControlKind::MapExchange) | None
            )
        {
            let whole = course.legs.get(i).is_some_and(|l| l.marked_route);
            let symbol = if whole { "13.2" } else { "13.1" };
            rows.push(instruction(
                known(symbol, standard, unknown),
                length_m(i, true).map(distance_text).unwrap_or_default(),
            ));
        }
    }
    rows.extend(
        key.into_iter()
            .map(|(symbol, text)| Row::Key { symbol, text }),
    );
    Rows {
        rows,
        unknown_symbols,
        other_language,
    }
}
