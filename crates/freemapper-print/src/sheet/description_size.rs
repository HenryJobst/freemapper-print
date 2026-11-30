// SPDX-License-Identifier: AGPL-3.0-or-later

//! The size ladder of the control description box: the cell sizes a placement may try, and the notes for a size
//! below the standard or below the project's minimum.

use super::SheetNote;

/// The smallest cell size (mm on paper) the description standard names; below it the sheet warns.
pub const STANDARD_MIN_CELL_MM: f64 = 5.0;

/// The cell sizes (mm on paper) a placement steps down through, largest first.
pub const LADDER_MM: [f64; 6] = [7.0, 6.5, 6.0, 5.5, 5.0, 4.0];

/// The sizes to try, largest first: `start_mm` itself, then every size of [`LADDER_MM`] under it down to `min_mm`.
/// A start under `min_mm` gives `[start_mm]` alone.
pub fn size_ladder(start_mm: f64, min_mm: f64) -> Vec<f64> {
    let mut sizes = vec![start_mm];
    if start_mm < min_mm {
        return sizes;
    }
    sizes.extend(
        LADDER_MM
            .iter()
            .copied()
            .filter(|&s| s < start_mm && s >= min_mm),
    );
    sizes
}

/// The notes for a box printed with cells of `cell_mm`: one below the standard size, one below the project's
/// minimum.
pub fn size_notes(course: &str, cell_mm: f64, min_mm: f64) -> Vec<SheetNote> {
    let mut notes = Vec::new();
    if cell_mm < STANDARD_MIN_CELL_MM {
        notes.push(SheetNote::DescriptionBelowStandard {
            course: course.to_string(),
            cell_mm,
        });
    }
    if cell_mm < min_mm {
        notes.push(SheetNote::DescriptionBelowMinimum {
            course: course.to_string(),
            cell_mm,
            min_mm,
        });
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ladder_runs_down_to_the_minimum() {
        assert_eq!(size_ladder(6.0, 4.0), [6.0, 5.5, 5.0, 4.0]);
        assert_eq!(size_ladder(6.0, 5.0), [6.0, 5.5, 5.0]);
        assert_eq!(size_ladder(7.0, 5.0), [7.0, 6.5, 6.0, 5.5, 5.0]);
    }

    #[test]
    fn a_start_off_the_ladder_comes_first() {
        assert_eq!(size_ladder(6.2, 5.0), [6.2, 6.0, 5.5, 5.0]);
    }

    #[test]
    fn a_start_under_the_minimum_stands_alone() {
        assert_eq!(size_ladder(4.0, 5.0), [4.0]);
    }

    #[test]
    fn four_mm_with_minimum_four_warns_only_below_standard() {
        let notes = size_notes("A", 4.0, 4.0);
        assert_eq!(notes.len(), 1);
        assert!(matches!(
            notes[0],
            SheetNote::DescriptionBelowStandard { .. }
        ));
    }

    #[test]
    fn under_both_limits_gives_both_notes() {
        let notes = size_notes("A", 4.5, 5.0);
        assert_eq!(notes.len(), 2);
        assert!(matches!(
            notes[0],
            SheetNote::DescriptionBelowStandard { .. }
        ));
        assert!(matches!(
            notes[1],
            SheetNote::DescriptionBelowMinimum { .. }
        ));
    }

    #[test]
    fn a_standard_size_gives_no_note() {
        assert!(size_notes("A", 6.0, 5.0).is_empty());
    }

    #[test]
    fn a_size_equal_to_the_limits_gives_no_note() {
        assert!(size_notes("A", 5.0, 5.0).is_empty());
        let notes = size_notes("A", 4.0, 4.0);
        assert!(
            !notes
                .iter()
                .any(|n| matches!(n, SheetNote::DescriptionBelowMinimum { .. }))
        );
    }

    #[test]
    fn a_large_start_comes_first_then_the_ladder() {
        assert_eq!(size_ladder(8.0, 5.0), [8.0, 7.0, 6.5, 6.0, 5.5, 5.0]);
    }

    #[test]
    fn a_minimum_between_steps_cuts_the_ladder() {
        assert_eq!(size_ladder(6.0, 5.2), [6.0, 5.5]);
    }
}
