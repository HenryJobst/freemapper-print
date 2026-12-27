// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rows of the project file for the parts of a course: which row applies to a printed course or part, and the
//! checks of the keys `part`, `split` and `no_mask`. A part without a row of its own takes the course's; a row of its
//! own replaces the course's as a whole, except that an assignment without `mask` keeps the course's mask.

use std::collections::HashSet;

use super::{Assignment, DescriptionPlacement, NumberCorrection, Project, ProjectError};

/// The project rows that apply to a printed course.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RowKey<'a> {
    /// The name in the course file; for a printed variation its variation course.
    pub course: &'a str,
    /// The part, from 1; `None` for a whole course.
    pub part: Option<u32>,
}

impl<'a> RowKey<'a> {
    /// The rows of the whole course `course`.
    pub fn whole(course: &'a str) -> Self {
        RowKey { course, part: None }
    }
}

/// `course "X"` or `part 2 of course "X"`, for the English messages.
impl std::fmt::Display for RowKey<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(part) = self.part {
            write!(f, "part {part} of ")?;
        }
        write!(f, "course \"{}\"", self.course)
    }
}

impl Assignment {
    /// The course or part this row is written for.
    pub fn key(&self) -> RowKey<'_> {
        RowKey {
            course: &self.course,
            part: self.part,
        }
    }
}

impl DescriptionPlacement {
    /// The course or part this row is written for.
    pub fn key(&self) -> RowKey<'_> {
        RowKey {
            course: &self.course,
            part: self.part,
        }
    }
}

impl NumberCorrection {
    /// The course or part this row is written for; `None` for a correction of a layout.
    pub fn key(&self) -> Option<RowKey<'_>> {
        self.course.as_deref().map(|course| RowKey {
            course,
            part: self.part,
        })
    }
}

/// The row of `rows` written for `key`, else the one of its whole course.
fn row_for<'r, R>(
    rows: impl Iterator<Item = &'r R> + Clone,
    key: RowKey<'_>,
    key_of: fn(&R) -> Option<RowKey<'_>>,
) -> Option<&'r R> {
    let row = |key| rows.clone().find(|r| key_of(r) == Some(key));
    row(key).or_else(|| row(RowKey::whole(key.course)))
}

impl Project {
    /// The assignment of `key`: the part's row, else the course's.
    pub fn assignment(&self, key: RowKey<'_>) -> Option<&Assignment> {
        row_for(self.assignments.iter(), key, |a| Some(a.key()))
    }

    /// The assignment written for exactly `key`, without falling back to the course's.
    pub fn own_assignment(&self, key: RowKey<'_>) -> Option<&Assignment> {
        self.assignments.iter().find(|a| a.key() == key)
    }

    /// The id of the mask that the assignments give `key`. A part takes the `mask` of its own row, none with
    /// `no_mask`, else the mask of the course's row.
    pub fn mask_id(&self, key: RowKey<'_>) -> Option<&str> {
        let own = self.own_assignment(key);
        if own.is_some_and(|a| a.no_mask) {
            return None;
        }
        own.and_then(|a| a.mask.as_deref()).or_else(|| {
            self.own_assignment(RowKey::whole(key.course))?
                .mask
                .as_deref()
        })
    }

    /// The placement row of `key`: the part's, else the course's (also for a course the course file no longer has).
    pub fn description_placement(&self, key: RowKey<'_>) -> Option<&DescriptionPlacement> {
        row_for(self.description_placements.iter(), key, |d| Some(d.key()))
    }

    /// The correction of `control` on the sheet of `key`: the part's, else the course's. A correction for the layout
    /// is not looked at.
    pub fn number_correction(&self, key: RowKey<'_>, control: &str) -> Option<&NumberCorrection> {
        let rows = self.numbers.iter().filter(|n| n.control == control);
        row_for(rows, key, NumberCorrection::key)
    }
}

/// A control whose number has two corrections for one part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectedTwice {
    pub control: String,
    pub course: String,
    pub part: u32,
}

/// What is wrong with a key about parts ([`ProjectError::PartRow`]). Its text says so in English; the CLI words it in
/// the user's language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartRowProblem {
    /// `part = 0`.
    Zero,
    /// The table has an earlier row for this part.
    Twice { course: String, part: u32 },
    /// `numbers` has an earlier correction of this control for this part.
    CorrectionTwice(Box<CorrectedTwice>),
    /// `split = false` on the row of a part.
    SplitOnPart,
    /// `variations` on the row of a part.
    VariationsOnPart,
    /// `no_mask = true` on the row of a course.
    NoMaskOnCourse,
    /// `no_mask = true` next to `mask`.
    NoMaskWithMask,
    /// `part` on a number correction for a layout.
    PartWithLayout,
}

impl std::fmt::Display for PartRowProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Zero => f.write_str("the parts of a course count from 1"),
            Self::Twice { course, part } => {
                write!(f, "part {part} of course \"{course}\" has a row already")
            }
            Self::CorrectionTwice(twice) => {
                let CorrectedTwice {
                    control,
                    course,
                    part,
                } = &**twice;
                write!(
                    f,
                    "part {part} of course \"{course}\" has a correction for control {control} already"
                )
            }
            Self::SplitOnPart => {
                f.write_str("`split` is for the whole course; write it in the course's row without `part`")
            }
            Self::VariationsOnPart => f.write_str(
                "`variations` is for the whole course; write it in the course's row without `part`",
            ),
            Self::NoMaskOnCourse => f.write_str(
                "`no_mask` needs `part`; to print the whole course without this mask, leave out `mask`",
            ),
            Self::NoMaskWithMask => {
                f.write_str("`no_mask = true` contradicts `mask`; remove one of the two")
            }
            Self::PartWithLayout => f.write_str(
                "`part` needs `course`; a correction with `layout` is for every sheet on that layout",
            ),
        }
    }
}

fn refused(file: &str, field: String, problem: PartRowProblem) -> ProjectError {
    ProjectError::PartRow {
        file: file.to_string(),
        field,
        problem,
    }
}

/// Refuses `part = 0` in the row `at` (`assignments[0]`).
fn check_part(file: &str, at: &str, part: Option<u32>) -> Result<(), ProjectError> {
    match part {
        Some(0) => Err(refused(file, format!("{at}.part"), PartRowProblem::Zero)),
        _ => Ok(()),
    }
}

/// Checks the `part` of the row `at` and that no row in `seen` has the same `key`, and adds it to `seen`.
pub(super) fn check_row_key<'a>(
    file: &str,
    at: &str,
    key: RowKey<'a>,
    seen: &mut HashSet<RowKey<'a>>,
) -> Result<(), ProjectError> {
    check_part(file, at, key.part)?;
    if seen.insert(key) {
        return Ok(());
    }
    let course = key.course.to_string();
    Err(match key.part {
        Some(part) => refused(
            file,
            format!("{at}.part"),
            PartRowProblem::Twice { course, part },
        ),
        None => ProjectError::DuplicateId {
            file: file.to_string(),
            field: format!("{at}.course"),
            id: course,
        },
    })
}

/// Checks the keys of the assignment `at` that only a course's or only a part's row can have.
pub(super) fn check_assignment(file: &str, at: &str, a: &Assignment) -> Result<(), ProjectError> {
    let is_part = a.part.is_some();
    let rules = [
        (is_part && !a.split, "split", PartRowProblem::SplitOnPart),
        (
            is_part && !a.variations.is_empty(),
            "variations",
            PartRowProblem::VariationsOnPart,
        ),
        (
            !is_part && a.no_mask,
            "no_mask",
            PartRowProblem::NoMaskOnCourse,
        ),
        (
            a.no_mask && a.mask.is_some(),
            "no_mask",
            PartRowProblem::NoMaskWithMask,
        ),
    ];
    match rules.into_iter().find(|(broken, ..)| *broken) {
        Some((_, key, problem)) => Err(refused(file, format!("{at}.{key}"), problem)),
        None => Ok(()),
    }
}

/// Checks the `part` of the number correction `at`, which only a correction for a course can have.
pub(super) fn check_correction(
    file: &str,
    at: &str,
    n: &NumberCorrection,
) -> Result<(), ProjectError> {
    if n.part.is_some() && n.course.is_none() {
        let field = format!("{at}.part");
        return Err(refused(file, field, PartRowProblem::PartWithLayout));
    }
    check_part(file, at, n.part)
}

/// The refusal of the number correction `at`, which has an earlier one for the same control and scope.
pub(super) fn correction_twice(file: &str, at: &str, n: &NumberCorrection) -> ProjectError {
    let field = format!("{at}.control");
    match (&n.course, n.part) {
        (Some(course), Some(part)) => refused(
            file,
            field,
            PartRowProblem::CorrectionTwice(Box::new(CorrectedTwice {
                control: n.control.clone(),
                course: course.clone(),
                part,
            })),
        ),
        _ => ProjectError::DuplicateId {
            file: file.to_string(),
            field,
            id: n.control.clone(),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::project::{
        Change, FILE_NAME, Mask, MaskPolygon, append_mask, load, save_new, set_assignment,
        set_description_placement,
    };

    const HEAD: &str = "format = 1\n[event]\ntitle = \"T\"\n[sources]\nmap = \"m.omap\"\n[map]\nkind = \"sprint\"\n\
                        [[layouts]]\nid = \"a4\"\n[[layouts]]\nid = \"a3\"\n[[masks]]\nid = \"m1\"\n\
                        polygons = [[[[0, 0], [9, 0], [9, 9], [0, 9]]]]\n[[masks]]\nid = \"m2\"\n\
                        polygons = [[[[0, 0], [9, 0], [9, 9], [0, 9]]]]\n";

    /// A course row with a mask, a row for each of the parts 2 to 4, and rows in the other two tables.
    const ROWS: &str = "[[assignments]]\ncourse = \"X\"\nlayout = \"a4\"\nmask = \"m1\"\n\
                        [[assignments]]\ncourse = \"X\"\npart = 2\nlayout = \"a3\"\n\
                        [[assignments]]\ncourse = \"X\"\npart = 3\nlayout = \"a3\"\nmask = \"m2\"\n\
                        [[assignments]]\ncourse = \"X\"\npart = 4\nlayout = \"a3\"\nno_mask = true\n\
                        [[assignments]]\ncourse = \"Y\"\nlayout = \"a3\"\nsplit = false\n\
                        [[numbers]]\ncontrol = \"31\"\nlayout = \"a4\"\ndirection = 1.0\n\
                        [[numbers]]\ncontrol = \"31\"\ncourse = \"X\"\ndirection = 2.0\n\
                        [[numbers]]\ncontrol = \"31\"\ncourse = \"X\"\npart = 2\ndirection = 3.0\n\
                        [[numbers]]\ncontrol = \"32\"\ncourse = \"X\"\npart = 2\ndirection = 4.0\n\
                        [[description_placements]]\ncourse = \"X\"\nat = \"auto\"\ncell_mm = 6.0\n\
                        [[description_placements]]\ncourse = \"X\"\npart = 2\nat = \"auto\"\ncolumns = 2\n";

    fn temp(rows: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("m.omap"), "x").unwrap();
        let path = dir.path().join(FILE_NAME);
        std::fs::write(&path, format!("{HEAD}{rows}")).unwrap();
        (dir, path)
    }

    fn project(rows: &str) -> Project {
        let (_d, path) = temp(rows);
        load(&path).unwrap().project
    }

    fn part(course: &str, part: u32) -> RowKey<'_> {
        RowKey {
            course,
            part: Some(part),
        }
    }

    /// The field and the problem `rows` are refused with.
    fn refusal(rows: &str) -> (String, PartRowProblem) {
        let (_d, path) = temp(rows);
        match load(&path) {
            Err(ProjectError::PartRow {
                file,
                field,
                problem,
            }) => {
                assert!(
                    !file.ends_with(FILE_NAME),
                    "no line and column in {file}: {rows}"
                );
                (field, problem)
            }
            other => panic!("{rows}: {other:?}"),
        }
    }

    #[test]
    fn rows_for_parts_load_and_round_trip() {
        let p = project(ROWS);
        let parts: Vec<_> = p.assignments.iter().map(|a| a.part).collect();
        assert_eq!(parts, [None, Some(2), Some(3), Some(4), None]);
        let split: Vec<_> = p.assignments.iter().map(|a| a.split).collect();
        assert_eq!(split, [true, true, true, true, false]);
        assert!(p.assignments[3].no_mask && !p.assignments[2].no_mask);
        assert_eq!(p.numbers[2].part, Some(2));
        assert_eq!(p.description_placements[1].part, Some(2));

        let (_d, path) = temp("");
        std::fs::remove_file(&path).unwrap();
        save_new(&path, &p).unwrap();
        assert_eq!(load(&path).unwrap().project, p);
        let text = std::fs::read_to_string(&path).unwrap();
        // The defaults are not written.
        assert_eq!(text.matches("split = ").count(), 1, "{text}");
        assert_eq!(text.matches("no_mask = ").count(), 1, "{text}");
        assert_eq!(text.matches("part = ").count(), 6, "{text}");
    }

    #[test]
    fn rows_without_the_keys_of_parts_are_written_as_before() {
        let p = project(
            "[[assignments]]\ncourse = \"X\"\nlayout = \"a4\"\nmask = \"m1\"\nvariations = [\"A\"]\n\
             [[numbers]]\ncontrol = \"31\"\ncourse = \"X\"\ndirection = 2.0\ngap_mm = 1.0\n\
             [[description_placements]]\ncourse = \"X\"\nat = \"auto\"\ncell_mm = 6.0\n",
        );
        assert_eq!(
            toml::to_string(&p.assignments[0]).unwrap(),
            "course = \"X\"\nlayout = \"a4\"\nmask = \"m1\"\nvariations = [\"A\"]\n"
        );
        assert_eq!(
            toml::to_string(&p.numbers[0]).unwrap(),
            "control = \"31\"\ncourse = \"X\"\ndirection = 2.0\ngap_mm = 1.0\n"
        );
        assert_eq!(
            toml::to_string(&p.description_placements[0]).unwrap(),
            "course = \"X\"\nat = \"auto\"\ncell_mm = 6.0\n"
        );
    }

    #[test]
    fn a_part_counts_from_one_in_every_table() {
        for (rows, field) in [
            (
                "[[assignments]]\ncourse = \"X\"\npart = 0\nlayout = \"a4\"\n",
                "assignments[0].part",
            ),
            (
                "[[numbers]]\ncontrol = \"31\"\ncourse = \"X\"\npart = 0\ndirection = 1.0\n",
                "numbers[0].part",
            ),
            (
                "[[description_placements]]\ncourse = \"X\"\npart = 0\n",
                "description_placements[0].part",
            ),
        ] {
            assert_eq!(refusal(rows), (field.into(), PartRowProblem::Zero));
        }
    }

    #[test]
    fn a_part_has_one_row_per_table() {
        let twice = || PartRowProblem::Twice {
            course: "X".into(),
            part: 2,
        };
        let row = "[[assignments]]\ncourse = \"X\"\npart = 2\nlayout = \"a4\"\n";
        assert_eq!(
            refusal(&format!("{row}{row}")),
            ("assignments[1].part".into(), twice())
        );
        let row = "[[description_placements]]\ncourse = \"X\"\npart = 2\n";
        assert_eq!(
            refusal(&format!("{row}{row}")),
            ("description_placements[1].part".into(), twice())
        );
        // A correction is one of a control, so its error names the control, too.
        let row = "[[numbers]]\ncontrol = \"31\"\ncourse = \"X\"\npart = 2\ndirection = 1.0\n";
        let twice = PartRowProblem::CorrectionTwice(Box::new(CorrectedTwice {
            control: "31".into(),
            course: "X".into(),
            part: 2,
        }));
        assert_eq!(
            refusal(&format!("{row}{row}")),
            ("numbers[1].control".into(), twice)
        );
    }

    #[test]
    fn keys_on_the_wrong_row_are_refused() {
        let assignment = |keys: &str| {
            refusal(&format!(
                "[[assignments]]\ncourse = \"X\"\nlayout = \"a4\"\n{keys}\n"
            ))
        };
        for (keys, key, problem) in [
            (
                "part = 2\nsplit = false",
                "split",
                PartRowProblem::SplitOnPart,
            ),
            (
                "part = 2\nvariations = [\"A\"]",
                "variations",
                PartRowProblem::VariationsOnPart,
            ),
            ("no_mask = true", "no_mask", PartRowProblem::NoMaskOnCourse),
            (
                "part = 2\nno_mask = true\nmask = \"m1\"",
                "no_mask",
                PartRowProblem::NoMaskWithMask,
            ),
        ] {
            assert_eq!(assignment(keys), (format!("assignments[0].{key}"), problem));
        }
        assert_eq!(
            refusal("[[numbers]]\ncontrol = \"31\"\nlayout = \"a4\"\npart = 2\ndirection = 1.0\n"),
            ("numbers[0].part".into(), PartRowProblem::PartWithLayout)
        );
    }

    #[test]
    fn a_refused_row_says_what_is_wrong() {
        let twice = PartRowProblem::CorrectionTwice(Box::new(CorrectedTwice {
            control: "31".into(),
            course: "X".into(),
            part: 2,
        }));
        let row = PartRowProblem::Twice {
            course: "X".into(),
            part: 3,
        };
        for (problem, words) in [
            (PartRowProblem::Zero, &["count from 1"][..]),
            (row, &["part 3 of course \"X\"", "a row already"]),
            (twice, &["part 2 of course \"X\"", "control 31"]),
            (PartRowProblem::SplitOnPart, &["`split`"]),
            (PartRowProblem::VariationsOnPart, &["`variations`"]),
            (PartRowProblem::NoMaskOnCourse, &["`no_mask` needs `part`"]),
            (PartRowProblem::NoMaskWithMask, &["contradicts `mask`"]),
            (PartRowProblem::PartWithLayout, &["`part` needs `course`"]),
        ] {
            let text = problem.to_string();
            assert!(words.iter().all(|w| text.contains(w)), "{text}");
        }
    }

    #[test]
    fn a_part_takes_its_own_row_else_the_one_of_the_course() {
        let p = project(ROWS);
        let layout = |key| p.assignment(key).map(|a| a.layout.as_str());
        assert_eq!(layout(RowKey::whole("X")), Some("a4"));
        assert_eq!(layout(part("X", 1)), Some("a4"));
        assert_eq!(layout(part("X", 2)), Some("a3"));
        // A course that is called like a part has rows of its own.
        assert_eq!(layout(RowKey::whole("X-2")), None);
        assert!(p.own_assignment(part("X", 1)).is_none());

        let direction = |key, control| p.number_correction(key, control).map(|n| n.direction);
        assert_eq!(direction(RowKey::whole("X"), "31"), Some(2.0));
        assert_eq!(direction(part("X", 1), "31"), Some(2.0));
        assert_eq!(direction(part("X", 2), "31"), Some(3.0));
        assert_eq!(direction(part("X", 2), "32"), Some(4.0));
        // Neither the course nor another part takes the row of part 2; the layout's is no row of a course.
        assert_eq!(direction(RowKey::whole("X"), "32"), None);
        assert_eq!(direction(part("X", 1), "32"), None);
        assert_eq!(direction(RowKey::whole("Y"), "31"), None);

        // The row of the part replaces the course's as a whole: no cell size from there.
        let sizes = |key| p.description_placement(key).map(|d| (d.cell_mm, d.columns));
        assert_eq!(sizes(part("X", 1)), Some((Some(6.0), None)));
        assert_eq!(sizes(part("X", 2)), Some((None, Some(2))));
        assert_eq!(sizes(RowKey::whole("Y")), None);
    }

    #[test]
    fn a_part_inherits_the_mask_until_its_row_says_otherwise() {
        let p = project(ROWS);
        assert_eq!(p.mask_id(RowKey::whole("X")), Some("m1"));
        assert_eq!(p.mask_id(part("X", 1)), Some("m1"));
        // A row without `mask` changes the layout and nothing else.
        assert_eq!(p.mask_id(part("X", 2)), Some("m1"));
        assert_eq!(p.mask_id(part("X", 3)), Some("m2"));
        assert_eq!(p.mask_id(part("X", 4)), None);
        assert_eq!(p.mask_id(part("Y", 1)), None);
        assert_eq!(p.mask_id(RowKey::whole("Z")), None);
    }

    fn window(id: &str) -> Mask {
        Mask {
            id: id.into(),
            polygons: vec![MaskPolygon {
                outline: vec![[0.0, 0.0], [9.0, 0.0], [9.0, 9.0]],
                holes: Vec::new(),
            }],
        }
    }

    #[test]
    fn append_mask_writes_the_row_of_a_part() {
        let (_d, path) = temp(ROWS);
        // Part 2 has a row without a mask, which gets the line; the masked row of the course is left alone.
        let lp = append_mask(&path, &window("w2"), Some((part("X", 2), "a4")), "").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains(
                "[[assignments]]\nmask = \"w2\"\ncourse = \"X\"\npart = 2\nlayout = \"a3\"\n"
            ),
            "{text}"
        );
        assert_eq!(lp.project.mask_id(RowKey::whole("X")), Some("m1"));
        // Part 1 has no row and gets one.
        let lp = append_mask(&path, &window("w1"), Some((part("X", 1), "a4")), "").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.ends_with(
                "\n[[assignments]]\ncourse = \"X\"\npart = 1\nlayout = \"a4\"\nmask = \"w1\"\n"
            ),
            "{text}"
        );
        assert_eq!(lp.project.mask_id(part("X", 1)), Some("w1"));
        assert_eq!(lp.project.assignments.len(), 6);
    }

    #[test]
    fn append_mask_refuses_a_part_with_a_mask_or_without_any() {
        let (_d, path) = temp(ROWS);
        let before = std::fs::read_to_string(&path).unwrap();
        let err = append_mask(&path, &window("w"), Some((part("X", 3), "a4")), "").unwrap_err();
        assert!(
            matches!(&err, ProjectError::CourseHasMask { course, part: Some(3), mask, .. }
                if course == "X" && mask == "m2"),
            "{err}"
        );
        assert!(err.to_string().contains("part 3 of course \"X\""), "{err}");
        // `no_mask = true` is the person's choice as well. The message names its line in the file as it is.
        let err = append_mask(&path, &window("w"), Some((part("X", 4), "a4")), "").unwrap_err();
        let line = 1 + before.lines().position(|l| l == "no_mask = true").unwrap();
        assert!(
            matches!(&err, ProjectError::PartRow { file, field, problem: PartRowProblem::NoMaskWithMask }
                if field == "assignments[3].no_mask" && file.contains(&format!("{FILE_NAME}:{line}:"))),
            "{err}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    }

    #[test]
    fn setting_a_row_of_a_part_leaves_the_row_of_the_course() {
        let (_d, path) = temp(ROWS);
        let old = load(&path).unwrap().project;
        let row = Assignment {
            mask: Some("m2".into()),
            no_mask: false,
            ..old.assignments[3].clone()
        };
        let (lp, change) = set_assignment(&path, &row).unwrap();
        assert_eq!(change, Change::Changed);
        assert_eq!(lp.project.assignments[3], row);
        assert_eq!(lp.project.assignments[0], old.assignments[0]);
        let whole = Assignment {
            split: false,
            ..old.assignments[0].clone()
        };
        let (lp, _) = set_assignment(&path, &whole).unwrap();
        assert!(!lp.project.assignments[0].split);

        let placement = DescriptionPlacement {
            part: Some(3),
            ..old.description_placements[0].clone()
        };
        let (lp, change) = set_description_placement(&path, &placement).unwrap();
        assert_eq!(change, Change::Added);
        assert_eq!(lp.project.description_placements[2], placement);
        assert_eq!(
            lp.project.description_placements[..2],
            old.description_placements[..]
        );
    }
}
