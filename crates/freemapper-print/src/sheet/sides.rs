// SPDX-License-Identifier: AGPL-3.0-or-later

//! Front and back of one sheet of paper: the two parts that a map flip joins turn the same way.

use std::borrow::Cow;

use super::course_sheet::sheet_centre;
use super::{SheetError, ShownMap, print_options};
use crate::course::Course;
use crate::courses::{LoadedCourses, layout_for};
use crate::export::TrackedPage;
use crate::omap::{MapCoord, MapDocument};
use crate::print::{Orientation, PrintOptions, render_page};
use crate::project::{LayoutSpec, LoadedProject};

/// The layout `course`, one of `courses`, is drawn on: its row's ([`layout_for`]), with the orientation its flip pair
/// shares. Check, export, preview and the commands that draw a sheet all take it from here, so that they show the same
/// page.
///
/// Only a side of a pair whose layout says `auto` is turned: like the other side when that has a fixed orientation,
/// else the way in which less of the map overflows on both sides together. For that the map page of each side is built
/// once and dropped, or twice when its centre depends on the orientation.
pub fn sheet_layout<'a>(
    project: &'a LoadedProject,
    map: &MapDocument,
    courses: &LoadedCourses,
    course: &Course<MapCoord>,
) -> Result<Cow<'a, LayoutSpec>, SheetError> {
    SheetLayouts::new(project, map, courses).of(course)
}

/// [`sheet_layout`] for `course` on `layout` in the place of its own; the other side of its pair keeps its own.
pub fn sheet_layout_on<'a>(
    project: &'a LoadedProject,
    map: &MapDocument,
    courses: &LoadedCourses,
    course: &Course<MapCoord>,
    layout: &'a LayoutSpec,
) -> Result<Cow<'a, LayoutSpec>, SheetError> {
    SheetLayouts::new(project, map, courses).on(course, layout)
}

/// [`sheet_layout`] for the sheets of one run. The two sides of a pair follow each other there, so it keeps the
/// orientation of the last pair and measures each pair once.
pub(crate) struct SheetLayouts<'a, 'r> {
    project: &'a LoadedProject,
    map: &'r MapDocument,
    courses: &'r LoadedCourses,
    /// The sides measured last, front first, and their orientation.
    last: Option<([Side<'a, 'r>; 2], Orientation)>,
}

/// A part and the layout it goes on.
type Side<'a, 'r> = (&'r Course<MapCoord>, &'a LayoutSpec);

impl<'a, 'r> SheetLayouts<'a, 'r> {
    pub(crate) fn new(
        project: &'a LoadedProject,
        map: &'r MapDocument,
        courses: &'r LoadedCourses,
    ) -> Self {
        SheetLayouts {
            project,
            map,
            courses,
            last: None,
        }
    }

    pub(crate) fn of(
        &mut self,
        course: &Course<MapCoord>,
    ) -> Result<Cow<'a, LayoutSpec>, SheetError> {
        self.on(course, self.own_layout(course))
    }

    fn own_layout(&self, course: &Course<MapCoord>) -> &'a LayoutSpec {
        layout_for(&self.project.project, self.courses.row_key(course)).0
    }

    fn on(
        &mut self,
        course: &Course<MapCoord>,
        layout: &'a LayoutSpec,
    ) -> Result<Cow<'a, LayoutSpec>, SheetError> {
        if layout.orientation != Orientation::Auto {
            return Ok(Cow::Borrowed(layout));
        }
        let Some((front, back)) = self.courses.flip_pair(course) else {
            return Ok(Cow::Borrowed(layout));
        };
        let sides = [front, back].map(|side| {
            let given = std::ptr::eq(side, course);
            (side, if given { layout } else { self.own_layout(side) })
        });
        let fixed = sides.iter().map(|(_, l)| l.orientation);
        let orientation = match fixed.into_iter().find(|o| *o != Orientation::Auto) {
            Some(fixed) => fixed,
            None => self.shared(sides)?,
        };
        Ok(Cow::Owned(LayoutSpec {
            orientation,
            ..layout.clone()
        }))
    }

    /// The orientation in which less of the map overflows on both sides together ([`less_overflow`]).
    fn shared(&mut self, sides: [Side<'a, 'r>; 2]) -> Result<Orientation, SheetError> {
        let same =
            |a: &Side<'_, '_>, b: &Side<'_, '_>| std::ptr::eq(a.0, b.0) && std::ptr::eq(a.1, b.1);
        if let Some((last, orientation)) = &self.last
            && last.iter().zip(&sides).all(|(a, b)| same(a, b))
        {
            return Ok(*orientation);
        }
        let mut sum = [(0.0, 0.0); 2];
        for (course, layout) in sides {
            let overflow = self.overflow(course, layout)?.unwrap_or_default();
            for (sum, (area, length)) in sum.iter_mut().zip(overflow) {
                sum.0 += area;
                sum.1 += length;
            }
        }
        let [portrait, landscape] = sum;
        let orientation = less_overflow(portrait, landscape);
        self.last = Some((sides, orientation));
        Ok(orientation)
    }

    /// What the map of `course` on `layout` overflows in portrait and in landscape
    /// ([`crate::print::PrintReport::orientation_overflow`]). A special object can fit in the frame of one orientation
    /// only, so each is measured around the centre its sheet would have ([`sheet_centre`]).
    fn overflow(
        &self,
        course: &Course<MapCoord>,
        layout: &LayoutSpec,
    ) -> Result<Option<[(f64, f64); 2]>, SheetError> {
        // The sheet itself gives these notes.
        let shown = ShownMap::new(self.map, layout, &mut Vec::new());
        let [portrait, landscape] = [Orientation::Portrait, Orientation::Landscape].map(|turn| {
            let turned = LayoutSpec {
                orientation: turn,
                ..layout.clone()
            };
            let centre = sheet_centre(self.map, &self.courses.event, course, &turned);
            print_options(self.project, &turned, centre)
        });
        let measure = |options: &PrintOptions| -> Result<_, SheetError> {
            let (page, report) = render_page(&shown.map, options)?;
            drop(TrackedPage::new(page));
            Ok(report.orientation_overflow)
        };
        let upright = measure(&portrait)?;
        if landscape.centre == portrait.centre {
            return Ok(upright);
        }
        let turned = measure(&landscape)?;
        Ok(upright.zip(turned).map(|([p, _], [_, l])| [p, l]))
    }
}

/// The orientation with the smaller overflow (area, length): the smaller area, then the smaller length, then portrait,
/// as `auto` decides for one page.
fn less_overflow(portrait: (f64, f64), landscape: (f64, f64)) -> Orientation {
    let turn = landscape.0 < portrait.0 || (landscape.0 == portrait.0 && landscape.1 < portrait.1);
    if turn {
        Orientation::Landscape
    } else {
        Orientation::Portrait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_area_decides_then_the_length_then_portrait() {
        use Orientation::{Landscape, Portrait};
        for (portrait, landscape, expected) in [
            ((2.0, 1.0), (1.0, 9.0), Landscape),
            ((1.0, 9.0), (2.0, 1.0), Portrait),
            ((5.0, 3.0), (5.0, 2.0), Landscape),
            ((5.0, 2.0), (5.0, 3.0), Portrait),
            ((5.0, 2.0), (5.0, 2.0), Portrait),
            ((0.0, 0.0), (0.0, 0.0), Portrait),
        ] {
            let got = less_overflow(portrait, landscape);
            assert_eq!(got, expected, "{portrait:?} {landscape:?}");
        }
    }
}
