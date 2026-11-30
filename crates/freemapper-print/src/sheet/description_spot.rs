// SPDX-License-Identifier: AGPL-3.0-or-later

//! The automatic spot of the control description box: a deterministic grid search over the page that avoids
//! other elements and course symbols and prefers the least map ink. Pure geometry; the caller supplies the
//! obstacles and the ink measure.

use super::layout::overlap;
use crate::render::page::{PaperBox, Pt};

/// The grid step (mm) of the search on a page up to A2.
const STEP_MM: f64 = 2.0;
/// At most this many grid positions along one side of the searched area; a larger page gets a coarser step, so
/// the search stays as fast as on A2.
const MAX_STEPS: f64 = 300.0;
const EPSILON_MM: f64 = 1e-9;

/// What the search needs to know about the sheet.
pub struct SpotQuery<'a> {
    /// The whole page (mm).
    pub page: PaperBox,
    /// The margin kept free at the page edge (mm).
    pub margin_mm: f64,
    /// The map frame; ties go to the candidate nearest one of its corners.
    pub frame: PaperBox,
    /// Boxes no candidate may touch (other elements, control numbers).
    pub hard: &'a [PaperBox],
    /// Course symbols as centre and radius (mm); a candidate must keep the radius away from each centre.
    pub round: &'a [(Pt, f64)],
    /// Course lines (legs) as two ends and half their width (mm); a candidate must keep the half width away.
    pub lines: &'a [(Pt, Pt, f64)],
    /// How much map ink a box covers; called only for candidates that survive the hard exclusions.
    pub ink: &'a dyn Fn(PaperBox) -> f64,
}

fn hits_circle(b: PaperBox, (c, r): (Pt, f64)) -> bool {
    point_box_distance(b, c) < r
}

fn point_box_distance(b: PaperBox, p: Pt) -> f64 {
    let dx = (b.min.0 - p.0).max(0.0).max(p.0 - b.max.0);
    let dy = (b.min.1 - p.1).max(0.0).max(p.1 - b.max.1);
    dx.hypot(dy)
}

fn point_segment_distance(p: Pt, a: Pt, c: Pt) -> f64 {
    let (dx, dy) = (c.0 - a.0, c.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.0 - (a.0 + t * dx)).hypot(p.1 - (a.1 + t * dy))
}

/// Whether the segment from `a` to `c` passes through the inside of the box (Liang-Barsky clipping). A segment
/// that only touches the edge does not: a line of no width along the edge leaves the box free, so a box can sit
/// flush against a map frame line of `border_mm = 0`. A line with width reaches the box through its distance.
fn crosses(b: PaperBox, a: Pt, c: Pt) -> bool {
    let (dx, dy) = (c.0 - a.0, c.1 - a.1);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-dx, a.0 - b.min.0),
        (dx, b.max.0 - a.0),
        (-dy, a.1 - b.min.1),
        (dy, b.max.1 - a.1),
    ] {
        if p == 0.0 {
            if q <= 0.0 {
                return false;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
        }
    }
    t0 < t1
}

/// Whether a line from `a` to `c`, `hw` to each side, reaches into the box.
fn hits_segment(b: PaperBox, (a, c, hw): (Pt, Pt, f64)) -> bool {
    if crosses(b, a, c) {
        return true;
    }
    let corners = [b.min, (b.max.0, b.min.1), (b.min.0, b.max.1), b.max];
    let d = corners
        .iter()
        .map(|&k| point_segment_distance(k, a, c))
        .chain([point_box_distance(b, a), point_box_distance(b, c)])
        .fold(f64::INFINITY, f64::min);
    d < hw
}

/// The distance from a box to the nearest frame corner, measuring each box corner to the matching frame corner.
/// The nearest of the four pairs has the nearer of the two sides in x and the nearer in y.
fn corner_distance(b: PaperBox, f: PaperBox) -> f64 {
    let dx = (b.min.0 - f.min.0).abs().min((b.max.0 - f.max.0).abs());
    let dy = (b.min.1 - f.min.1).abs().min((b.max.1 - f.max.1).abs());
    dx.hypot(dy)
}

/// The best free box of `width_mm` by `height_mm`: the least ink, then the nearest frame corner, then the
/// first in row-major order. `None` when no grid position is free, or when the size is not a positive finite
/// number.
pub fn find_spot(q: &SpotQuery<'_>, width_mm: f64, height_mm: f64) -> Option<PaperBox> {
    let size_ok = |v: f64| v.is_finite() && v > 0.0;
    if !(size_ok(width_mm) && size_ok(height_mm)) {
        return None;
    }
    let (x0, y0) = (q.page.min.0 + q.margin_mm, q.page.min.1 + q.margin_mm);
    let (x1, y1) = (q.page.max.0 - q.margin_mm, q.page.max.1 - q.margin_mm);
    let step = STEP_MM.max((x1 - x0).max(y1 - y0) / MAX_STEPS);
    let mut best: Option<(f64, f64, PaperBox)> = None;
    let mut iy = 0u32;
    loop {
        let y = y0 + f64::from(iy) * step;
        if y + height_mm > y1 + EPSILON_MM {
            break;
        }
        iy += 1;
        let mut ix = 0u32;
        loop {
            let x = x0 + f64::from(ix) * step;
            if x + width_mm > x1 + EPSILON_MM {
                break;
            }
            ix += 1;
            let b = PaperBox {
                min: (x, y),
                max: (x + width_mm, y + height_mm),
            };
            if q.hard.iter().any(|h| overlap(b, *h))
                || q.round.iter().any(|c| hits_circle(b, *c))
                || q.lines.iter().any(|l| hits_segment(b, *l))
            {
                continue;
            }
            let ink = (q.ink)(b);
            let corner = corner_distance(b, q.frame);
            let better = match &best {
                None => true,
                Some((bi, bc, _)) => ink.total_cmp(bi).then(corner.total_cmp(bc)).is_lt(),
            };
            if better {
                best = Some((ink, corner, b));
            }
        }
    }
    best.map(|(_, _, b)| b)
}

/// The first cell size of `ladder` (largest first) that has a free spot, with that spot. `size_of` gives the
/// box width and height for a cell size.
pub fn find_with_ladder(
    q: &SpotQuery<'_>,
    ladder: &[f64],
    size_of: &dyn Fn(f64) -> (f64, f64),
) -> Option<(f64, PaperBox)> {
    ladder.iter().find_map(|&cell| {
        let (w, h) = size_of(cell);
        find_spot(q, w, h).map(|b| (cell, b))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bx(x0: f64, y0: f64, x1: f64, y1: f64) -> PaperBox {
        PaperBox {
            min: (x0, y0),
            max: (x1, y1),
        }
    }

    const PAGE: PaperBox = PaperBox {
        min: (0.0, 0.0),
        max: (210.0, 297.0),
    };
    const FRAME: PaperBox = PaperBox {
        min: (8.0, 8.0),
        max: (202.0, 289.0),
    };

    fn zero(_: PaperBox) -> f64 {
        0.0
    }

    fn query<'a>(
        hard: &'a [PaperBox],
        round: &'a [(Pt, f64)],
        ink: &'a dyn Fn(PaperBox) -> f64,
    ) -> SpotQuery<'a> {
        SpotQuery {
            page: PAGE,
            margin_mm: 8.0,
            frame: FRAME,
            hard,
            round,
            lines: &[],
            ink,
        }
    }

    #[test]
    fn a_line_keeps_its_half_width_away() {
        // A leg across the top-left corner: the box moves to the top-right one.
        let lines = [((0.0, 30.0), (100.0, 30.0), 1.0)];
        let q = SpotQuery {
            lines: &lines,
            ..query(&[], &[], &zero)
        };
        let spot = find_spot(&q, 40.0, 60.0).unwrap();
        assert!(!hits_segment(spot, lines[0]));
        assert_eq!(spot, bx(162.0, 8.0, 202.0, 68.0));
    }

    #[test]
    fn segment_against_a_box() {
        let b = bx(10.0, 10.0, 20.0, 20.0);
        // Through the box, both ends outside.
        assert!(hits_segment(b, ((0.0, 0.0), (30.0, 30.0), 0.1)));
        // Wholly inside.
        assert!(hits_segment(b, ((12.0, 12.0), (14.0, 15.0), 0.1)));
        // Past the corner (20, 20) at a distance of √2 / 2 ≈ 0.707 mm.
        let past = ((21.0, 20.0), (20.0, 21.0), 0.0);
        assert!(!hits_segment(b, (past.0, past.1, 0.7)));
        assert!(hits_segment(b, (past.0, past.1, 0.71)));
        // Along the top side, 1 mm above it.
        assert!(!hits_segment(b, ((0.0, 9.0), (30.0, 9.0), 1.0)));
        assert!(hits_segment(b, ((0.0, 9.0), (30.0, 9.0), 1.01)));
        // An end near the left side.
        assert!(hits_segment(b, ((9.5, 15.0), (0.0, 15.0), 0.6)));
        assert!(!hits_segment(b, ((9.5, 15.0), (0.0, 15.0), 0.4)));
        // A point (zero length).
        assert!(hits_segment(b, ((15.0, 15.0), (15.0, 15.0), 0.0)));
        // A line of no width along an edge, or through a corner only, touches but does not hit.
        assert!(!hits_segment(b, ((10.0, 0.0), (10.0, 30.0), 0.0)));
        assert!(!hits_segment(b, ((0.0, 20.0), (30.0, 20.0), 0.0)));
        assert!(!hits_segment(b, ((10.0, 30.0), (30.0, 10.0), 0.0)));
        // With width it does.
        assert!(hits_segment(b, ((10.0, 0.0), (10.0, 30.0), 0.01)));
        // A line of no width just inside the edge hits.
        assert!(hits_segment(b, ((10.001, 0.0), (10.001, 30.0), 0.0)));
    }

    #[test]
    fn a_box_sits_flush_against_a_frame_line_of_no_width() {
        let (a, b) = (FRAME.min, FRAME.max);
        let frame_line = [
            (a, (b.0, a.1), 0.0),
            ((b.0, a.1), b, 0.0),
            (b, (a.0, b.1), 0.0),
            ((a.0, b.1), a, 0.0),
        ];
        let q = SpotQuery {
            lines: &frame_line,
            ..query(&[], &[], &zero)
        };
        assert_eq!(find_spot(&q, 40.0, 60.0), Some(bx(8.0, 8.0, 48.0, 68.0)));
        // A line 0.25 mm wide keeps the box its half width away.
        let wide = frame_line.map(|(p, q, _)| (p, q, 0.125));
        let q = SpotQuery {
            lines: &wide,
            ..query(&[], &[], &zero)
        };
        let spot = find_spot(&q, 40.0, 60.0).unwrap();
        assert!(!wide.iter().any(|l| hits_segment(spot, *l)), "{spot:?}");
        assert_ne!(spot.min, (8.0, 8.0));
    }

    #[test]
    fn empty_page_takes_the_top_left_frame_corner() {
        let q = query(&[], &[], &zero);
        assert_eq!(find_spot(&q, 40.0, 60.0), Some(bx(8.0, 8.0, 48.0, 68.0)));
    }

    #[test]
    fn hard_box_over_the_top_left_moves_to_another_corner() {
        let hard = [bx(0.0, 0.0, 60.0, 80.0)];
        let q = query(&hard, &[], &zero);
        let spot = find_spot(&q, 40.0, 60.0).unwrap();
        assert!(!overlap(spot, hard[0]));
        assert_eq!(spot, bx(162.0, 8.0, 202.0, 68.0));
    }

    #[test]
    fn least_ink_wins() {
        let ink = |b: PaperBox| {
            if b.min.0 >= 150.0 && b.min.1 >= 220.0 {
                0.0
            } else {
                1.0
            }
        };
        let q = query(&[], &[], &ink);
        let spot = find_spot(&q, 40.0, 60.0).unwrap();
        assert_eq!(spot, bx(162.0, 228.0, 202.0, 288.0));
    }

    #[test]
    fn circle_on_the_only_free_area_removes_it() {
        let q = query(&[], &[((105.0, 148.0), 400.0)], &zero);
        assert_eq!(find_spot(&q, 40.0, 60.0), None);
    }

    #[test]
    fn circle_keeps_its_radius_away() {
        // Ink rises to the right and down, so the box wants the top-left corner. The circle centre is 15 mm left
        // of x = 44: the box at x = 44 lies exactly a radius away and is free; at x = 42 it is 13 mm away.
        let round = [((29.0, 38.0), 15.0)];
        let ink = |b: PaperBox| b.min.0 + b.min.1;
        let q = query(&[], &round, &ink);
        let spot = find_spot(&q, 40.0, 60.0).unwrap();
        assert_eq!(spot, bx(44.0, 8.0, 84.0, 68.0));
        assert_eq!(spot.min.0 - round[0].0.0, round[0].1);
    }

    #[test]
    fn circle_exactly_a_radius_away_does_not_hit() {
        let b = bx(10.0, 10.0, 20.0, 20.0);
        assert!(!hits_circle(b, ((25.0, 15.0), 5.0)));
        assert!(hits_circle(b, ((25.0, 15.0), 5.0 + 1e-6)));
        assert!(!hits_circle(b, ((23.0, 24.0), 5.0)));
        assert!(hits_circle(b, ((23.0, 24.0), 5.0 + 1e-6)));
    }

    #[test]
    fn ties_go_to_the_frame_corner_not_the_page_corner() {
        let frame = bx(50.0, 50.0, 150.0, 200.0);
        let q = SpotQuery {
            frame,
            ..query(&[], &[], &zero)
        };
        assert_eq!(find_spot(&q, 40.0, 60.0), Some(bx(50.0, 50.0, 90.0, 110.0)));
        // The left half taken: the top-right frame corner.
        let hard = [bx(0.0, 0.0, 100.0, 297.0)];
        let q = SpotQuery {
            frame,
            ..query(&hard, &[], &zero)
        };
        assert_eq!(
            find_spot(&q, 40.0, 60.0),
            Some(bx(110.0, 50.0, 150.0, 110.0))
        );
        // The top taken as well: the bottom-right frame corner.
        let hard = [bx(0.0, 0.0, 100.0, 297.0), bx(0.0, 0.0, 210.0, 139.0)];
        let q = SpotQuery {
            frame,
            ..query(&hard, &[], &zero)
        };
        assert_eq!(
            find_spot(&q, 40.0, 60.0),
            Some(bx(110.0, 140.0, 150.0, 200.0))
        );
        assert_eq!(corner_distance(bx(110.0, 140.0, 150.0, 200.0), frame), 0.0);
        assert_eq!(corner_distance(bx(53.0, 46.0, 93.0, 106.0), frame), 5.0);
    }

    #[test]
    fn a_box_flush_with_the_bottom_and_right_margin_fits() {
        // Only the bottom row is free; a box 61 mm high ends exactly at the margin (289 mm).
        let hard = [bx(0.0, 0.0, 210.0, 227.5)];
        let q = query(&hard, &[], &zero);
        assert_eq!(find_spot(&q, 40.0, 61.0), Some(bx(8.0, 228.0, 48.0, 289.0)));
        // Float noise below the tolerance still fits; a micrometre more does not.
        assert!(find_spot(&q, 40.0, 61.0 + 1e-10).is_some());
        assert_eq!(find_spot(&q, 40.0, 61.0 + 1e-6), None);
        // The same at the right margin (202 mm).
        let hard = [bx(0.0, 0.0, 161.5, 297.0)];
        let q = query(&hard, &[], &zero);
        assert_eq!(find_spot(&q, 40.0, 60.0), Some(bx(162.0, 8.0, 202.0, 68.0)));
        assert!(find_spot(&q, 40.0 + 1e-10, 60.0).is_some());
        assert_eq!(find_spot(&q, 40.0 + 1e-6, 60.0), None);
    }

    #[test]
    fn a_hard_box_that_only_touches_is_no_obstacle() {
        let hard = [bx(0.0, 0.0, 8.0, 297.0), bx(48.0, 0.0, 210.0, 297.0)];
        let q = query(&hard, &[], &zero);
        assert_eq!(find_spot(&q, 40.0, 60.0), Some(bx(8.0, 8.0, 48.0, 68.0)));
    }

    #[test]
    fn a_size_that_is_no_positive_number_finds_nothing() {
        let q = query(&[], &[], &zero);
        for (w, h) in [
            (f64::NAN, 60.0),
            (40.0, f64::NAN),
            (f64::INFINITY, 60.0),
            (40.0, f64::INFINITY),
            (0.0, 60.0),
            (40.0, -1.0),
        ] {
            assert_eq!(find_spot(&q, w, h), None, "{w} x {h}");
        }
    }

    #[test]
    fn a_huge_page_gets_a_coarser_grid() {
        // 3000 mm across: 300 steps of 10 mm instead of 1500 steps of 2 mm. Ink rises to the right, and the
        // strip at the left edge takes the first column.
        let page = bx(0.0, 0.0, 3000.0, 3000.0);
        let hard = [bx(0.0, 0.0, 1.0, 3000.0)];
        let ink = |b: PaperBox| b.min.0;
        let q = SpotQuery {
            page,
            margin_mm: 0.0,
            frame: page,
            ..query(&hard, &[], &ink)
        };
        assert_eq!(find_spot(&q, 40.0, 60.0), Some(bx(10.0, 0.0, 50.0, 60.0)));
        // A2 keeps the 2 mm step.
        let a2 = bx(0.0, 0.0, 420.0, 594.0);
        let q = SpotQuery {
            page: a2,
            margin_mm: 0.0,
            frame: a2,
            ..query(&hard, &[], &ink)
        };
        assert_eq!(find_spot(&q, 40.0, 60.0), Some(bx(2.0, 0.0, 42.0, 60.0)));
    }

    #[test]
    fn order_of_obstacles_does_not_matter() {
        let hard = [
            bx(0.0, 0.0, 60.0, 80.0),
            bx(150.0, 0.0, 210.0, 90.0),
            bx(90.0, 100.0, 120.0, 140.0),
        ];
        let mut rev = hard;
        rev.reverse();
        let round = [((30.0, 200.0), 20.0), ((150.0, 250.0), 25.0)];
        let mut rround = round;
        rround.reverse();
        let ink = |b: PaperBox| (b.min.0 * 0.37 + b.min.1 * 0.11).sin().abs();
        let a = find_spot(&query(&hard, &round, &ink), 40.0, 60.0);
        let b = find_spot(&query(&rev, &rround, &ink), 40.0, 60.0);
        assert!(a.is_some());
        assert_eq!(a, b);
        assert_eq!(a, find_spot(&query(&hard, &round, &ink), 40.0, 60.0));
    }

    #[test]
    fn ink_is_not_asked_for_excluded_candidates() {
        let calls = std::cell::Cell::new(0u32);
        let ink = |_: PaperBox| {
            calls.set(calls.get() + 1);
            0.0
        };
        let hard = [bx(0.0, 0.0, 210.0, 297.0)];
        assert_eq!(find_spot(&query(&hard, &[], &ink), 40.0, 60.0), None);
        assert_eq!(calls.get(), 0);
    }

    #[test]
    fn ladder_takes_the_first_size_that_fits() {
        // Only a 21 mm wide slot is free: a box is 4 cells wide, 6 cells high.
        let hard = [bx(0.0, 0.0, 70.0, 297.0), bx(91.0, 0.0, 210.0, 297.0)];
        let q = query(&hard, &[], &zero);
        let size = |c: f64| (4.0 * c, 6.0 * c);
        let (cell, b) = find_with_ladder(&q, &[7.0, 6.0, 5.0, 4.0], &size).unwrap();
        assert_eq!(cell, 5.0);
        assert_eq!(b, bx(70.0, 8.0, 90.0, 38.0));
        assert_eq!(find_with_ladder(&q, &[7.0, 6.0], &size), None);
    }
}
