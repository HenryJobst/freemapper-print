// SPDX-License-Identifier: AGPL-3.0-or-later

//! The map ink under a box of the page, for the automatic spot of the description box. Each map primitive spreads
//! its ink (area in mm² times the weight of its colour class, [`PlacementWeights`]) evenly over its bounding box,
//! or over the box of each piece of a stroke; the boxes are cut to the map frame, where the map is drawn. A
//! summed-area table over a raster of the page then gives the ink under any box in constant time, exact for ink
//! that is even within a raster cell.

use crate::numbers::colour_weights;
use crate::render::bounds::shape_bounds;
use crate::render::page::{PaperBox, Pt, RenderedPage, Shape, SymbolClass};
use crate::rules::PlacementWeights;

/// The side of a raster cell (mm), unless the area is so large that the raster would pass [`MAX_CELLS_PER_SIDE`].
const CELL_MM: f64 = 1.0;
const MAX_CELLS_PER_SIDE: f64 = 2000.0;
/// The ink a box reports is a multiple of this (weighted mm²).
const INK_RESOLUTION: f64 = 1e-6;

/// The ink of the map over an area of the page.
#[derive(Debug, Clone)]
pub struct InkMap {
    area: PaperBox,
    cell: f64,
    nx: usize,
    ny: usize,
    /// While adding: a difference table of the cell values. After [`InkMap::finish`]: the summed-area table,
    /// `sat[j * (nx + 1) + i]` the ink of the cells left of column `i` and above row `j`.
    table: Vec<f64>,
}

impl InkMap {
    /// An empty map over `area`.
    pub fn new(area: PaperBox) -> Self {
        let (w, h) = (
            (area.max.0 - area.min.0).max(0.0),
            (area.max.1 - area.min.1).max(0.0),
        );
        let cell = CELL_MM.max(w.max(h) / MAX_CELLS_PER_SIDE);
        let nx = ((w / cell).ceil() as usize).max(1);
        let ny = ((h / cell).ceil() as usize).max(1);
        InkMap {
            area,
            cell,
            nx,
            ny,
            table: vec![0.0; (nx + 1) * (ny + 1)],
        }
    }

    /// The pieces of the cells `[a, b)` (cell units) covers along one axis: first cell, last cell and the
    /// covered fraction of each cell of the run.
    fn pieces(a: f64, b: f64, n: usize) -> Vec<(usize, usize, f64)> {
        let (a, b) = (a.clamp(0.0, n as f64), b.clamp(0.0, n as f64));
        if b <= a {
            return Vec::new();
        }
        let first = (a.floor() as usize).min(n - 1);
        let last = ((b.ceil() as usize).max(1) - 1).min(n - 1);
        if first == last {
            return vec![(first, first, b - a)];
        }
        let mut out = vec![(first, first, (first + 1) as f64 - a)];
        if last > first + 1 {
            out.push((first + 1, last - 1, 1.0));
        }
        out.push((last, last, b - last as f64));
        out
    }

    /// Spreads `amount` evenly over `rect`; the part outside `clip` and outside the map's area is lost.
    pub fn add(&mut self, rect: PaperBox, clip: PaperBox, amount: f64) {
        let full = (rect.max.0 - rect.min.0) * (rect.max.1 - rect.min.1);
        if full.is_nan() || full <= 0.0 || !amount.is_finite() || amount == 0.0 {
            return;
        }
        let density = amount / full * self.cell * self.cell;
        let to_x = |x: f64| (x - self.area.min.0) / self.cell;
        let to_y = |y: f64| (y - self.area.min.1) / self.cell;
        let xs = Self::pieces(
            to_x(rect.min.0.max(clip.min.0)),
            to_x(rect.max.0.min(clip.max.0)),
            self.nx,
        );
        let ys = Self::pieces(
            to_y(rect.min.1.max(clip.min.1)),
            to_y(rect.max.1.min(clip.max.1)),
            self.ny,
        );
        let row = self.nx + 1;
        for &(i0, i1, fx) in &xs {
            for &(j0, j1, fy) in &ys {
                let v = density * fx * fy;
                self.table[j0 * row + i0] += v;
                self.table[j0 * row + i1 + 1] -= v;
                self.table[(j1 + 1) * row + i0] -= v;
                self.table[(j1 + 1) * row + i1 + 1] += v;
            }
        }
    }

    /// Turns the difference table into the summed-area table; call once after the last [`InkMap::add`].
    pub fn finish(mut self) -> Self {
        let (nx, ny, row) = (self.nx, self.ny, self.nx + 1);
        let t = &mut self.table;
        // The cell values: running sums of the differences along x, then along y.
        for j in 0..=ny {
            for i in 1..=nx {
                t[j * row + i] += t[j * row + i - 1];
            }
        }
        for j in 1..=ny {
            for i in 0..=nx {
                t[j * row + i] += t[(j - 1) * row + i];
            }
        }
        let mut sat = vec![0.0; row * (ny + 1)];
        for j in 0..ny {
            let mut acc = 0.0;
            for i in 0..nx {
                acc += t[j * row + i];
                sat[(j + 1) * row + i + 1] = sat[j * row + i + 1] + acc;
            }
        }
        self.table = sat;
        self
    }

    /// The ink of the area left of `x` and above `y`: the summed-area table, bilinear within a cell.
    fn before(&self, (x, y): Pt) -> f64 {
        let u = ((x - self.area.min.0) / self.cell).clamp(0.0, self.nx as f64);
        let v = ((y - self.area.min.1) / self.cell).clamp(0.0, self.ny as f64);
        let i = (u.floor() as usize).min(self.nx - 1);
        let j = (v.floor() as usize).min(self.ny - 1);
        let (fu, fv) = (u - i as f64, v - j as f64);
        let row = self.nx + 1;
        let at = |i: usize, j: usize| self.table[j * row + i];
        let top = at(i, j) + fu * (at(i + 1, j) - at(i, j));
        let bottom = at(i, j + 1) + fu * (at(i + 1, j + 1) - at(i, j + 1));
        top + fv * (bottom - top)
    }

    /// The ink under `b`, rounded to [`INK_RESOLUTION`]: the differences of the table leave rounding noise, which
    /// would otherwise decide between two empty spots instead of the tie-break.
    pub fn ink(&self, b: PaperBox) -> f64 {
        let v =
            self.before(b.max) - self.before((b.min.0, b.max.1)) - self.before((b.max.0, b.min.1))
                + self.before(b.min);
        (v.max(0.0) / INK_RESOLUTION).round() * INK_RESOLUTION
    }
}

/// The area of the rings of a fill: their signed areas summed, so a hole drawn the other way round counts off.
fn fill_area(rings: &[Vec<Pt>]) -> f64 {
    let signed: f64 = rings
        .iter()
        .map(|r| {
            let n = r.len();
            (0..n)
                .map(|k| {
                    let (a, b) = (r[k], r[(k + 1) % n]);
                    a.0 * b.1 - b.0 * a.1
                })
                .sum::<f64>()
                / 2.0
        })
        .sum();
    signed.abs()
}

fn add_shape(map: &mut InkMap, shape: &Shape, clip: PaperBox, weight: f64) {
    match shape {
        Shape::Fill { rings, .. } => {
            if let Some((min, max)) = shape_bounds(shape) {
                let rect = PaperBox { min, max };
                let bbox = (max.0 - min.0) * (max.1 - min.1);
                map.add(rect, clip, weight * fill_area(rings).min(bbox));
            }
        }
        Shape::Stroke {
            path,
            closed,
            width,
            ..
        } => {
            let close = (*closed && path.len() > 2).then(|| [path[path.len() - 1], path[0]]);
            let half = width / 2.0;
            for [a, b] in path.windows(2).map(|w| [w[0], w[1]]).chain(close) {
                let rect = PaperBox {
                    min: (a.0.min(b.0) - half, a.1.min(b.1) - half),
                    max: (a.0.max(b.0) + half, a.1.max(b.1) + half),
                };
                let length = (b.0 - a.0).hypot(b.1 - a.1);
                map.add(rect, clip, weight * length * width);
            }
        }
        Shape::Text { .. } => {
            if let Some((min, max)) = shape_bounds(shape) {
                let rect = PaperBox { min, max };
                map.add(rect, clip, weight * (max.0 - min.0) * (max.1 - min.1));
            }
        }
        Shape::Clipped { rings, inner } => {
            let mut inside = clip;
            let (mut min, mut max) = (
                (f64::INFINITY, f64::INFINITY),
                (f64::NEG_INFINITY, f64::NEG_INFINITY),
            );
            for p in rings.iter().flatten() {
                min = (min.0.min(p.0), min.1.min(p.1));
                max = (max.0.max(p.0), max.1.max(p.1));
            }
            inside.min = (min.0.max(clip.min.0), min.1.max(clip.min.1));
            inside.max = (max.0.min(clip.max.0), max.1.min(clip.max.1));
            add_shape(map, inner, inside, weight);
        }
    }
}

/// The ink of the map drawn on `page` within `frame`, weighted by colour class as the control numbers weigh it
/// ([`colour_weights`]). Map text counts with the highest weight of all classes, so the box avoids names and labels
/// where it can. North lines and the base area of a sprint map do not count.
pub fn map_ink(page: &RenderedPage, frame: PaperBox, weights: &PlacementWeights) -> InkMap {
    let by_colour = colour_weights(page, weights);
    let text = weights
        .black
        .max(weights.brown)
        .max(weights.blue)
        .max(weights.other);
    let mut map = InkMap::new(frame);
    for p in &page.primitives {
        if p.north_line || p.base {
            continue;
        }
        let weight = if p.class == SymbolClass::Text {
            text
        } else {
            by_colour.get(&p.priority).copied().unwrap_or(weights.other)
        };
        add_shape(&mut map, &p.shape, frame, weight);
    }
    map.finish()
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

    const AREA: PaperBox = PaperBox {
        min: (8.0, 8.0),
        max: (202.0, 289.0),
    };

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn ink_is_spread_over_its_box() {
        let mut map = InkMap::new(AREA);
        // 10 units over 10.5 × 4.25 mm, at fractions of cells.
        map.add(bx(20.25, 30.5, 30.75, 34.75), AREA, 10.0);
        let map = map.finish();
        assert!(close(map.ink(AREA), 10.0), "{}", map.ink(AREA));
        // Any box over the cells it touches holds all of it; within a cell the ink counts as even.
        assert!(close(map.ink(bx(20.0, 30.0, 31.0, 35.0)), 10.0));
        let within = map.ink(bx(20.25, 30.5, 30.75, 34.75));
        assert!(within < 10.0 && within > 8.0, "{within}");
        // Half of it in x, all in y.
        assert!(close(map.ink(bx(0.0, 0.0, 25.5, 100.0)), 5.0));
        // A quarter.
        let q = map.ink(bx(25.5, 32.625, 40.0, 40.0));
        assert!(close(q, 2.5), "{q}");
        // Nothing beside it.
        assert!(close(map.ink(bx(31.0, 30.0, 60.0, 60.0)), 0.0));
    }

    #[test]
    fn ink_outside_the_area_or_the_clip_is_lost() {
        let mut map = InkMap::new(AREA);
        map.add(bx(0.0, 10.0, 16.0, 20.0), AREA, 16.0);
        map.add(bx(50.0, 50.0, 60.0, 60.0), bx(0.0, 0.0, 55.0, 300.0), 10.0);
        let map = map.finish();
        assert!(close(map.ink(AREA), 8.0 + 5.0), "{}", map.ink(AREA));
    }

    #[test]
    fn sums_add_up() {
        let mut map = InkMap::new(AREA);
        for (k, b) in [
            bx(10.0, 10.0, 12.0, 11.0),
            bx(100.3, 200.7, 180.1, 210.2),
            bx(9.0, 9.0, 201.0, 288.0),
        ]
        .iter()
        .enumerate()
        {
            map.add(*b, AREA, (k + 1) as f64);
        }
        let map = map.finish();
        assert!(close(map.ink(AREA), 6.0), "{}", map.ink(AREA));
        // Two halves give the whole.
        let left = map.ink(bx(8.0, 8.0, 105.3, 289.0));
        let right = map.ink(bx(105.3, 8.0, 202.0, 289.0));
        assert!(close(left + right, 6.0), "{left} {right}");
    }

    #[test]
    fn strokes_count_their_length_and_texts_the_highest_weight() {
        use crate::render::page::FillRule;
        use crate::render::symbols::{Cap, Join};
        let stroke = Shape::Stroke {
            path: vec![(20.0, 20.0), (60.0, 20.0)],
            closed: false,
            width: 0.5,
            cap: Cap::Flat,
            join: Join::Miter,
        };
        let mut map = InkMap::new(AREA);
        add_shape(&mut map, &stroke, AREA, 2.0);
        let square = Shape::Fill {
            rings: vec![vec![
                (100.0, 100.0),
                (110.0, 100.0),
                (110.0, 110.0),
                (100.0, 110.0),
            ]],
            rule: FillRule::NonZero,
        };
        add_shape(&mut map, &square, AREA, 3.0);
        let map = map.finish();
        assert!(close(map.ink(bx(0.0, 0.0, 80.0, 80.0)), 40.0 * 0.5 * 2.0));
        assert!(close(map.ink(bx(90.0, 90.0, 120.0, 120.0)), 300.0));
    }

    #[test]
    fn a_huge_area_keeps_the_raster_bounded() {
        let map = InkMap::new(bx(0.0, 0.0, 5080.0, 5080.0));
        assert!(map.nx <= MAX_CELLS_PER_SIDE as usize && map.ny <= MAX_CELLS_PER_SIDE as usize);
        assert!(close(map.finish().ink(bx(0.0, 0.0, 10.0, 10.0)), 0.0));
    }
}
