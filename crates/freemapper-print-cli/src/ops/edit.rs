// SPDX-License-Identifier: AGPL-3.0-or-later

//! The edits behind the MCP tools `set_layout`, `set_element`, `assign_mask` and `set_variations`: each changes
//! one table of the project file through [`project::set_layout`], [`project::set_element`] or
//! [`project::set_assignment`], which keep the rest of the file as it was. The CLI has no commands for them.

use std::path::PathBuf;

use freemapper_print::courses::layout_for;
use freemapper_print::parts::Named;
use freemapper_print::print::{Orientation, Paper};
use freemapper_print::project::{
    self, Assignment, ElementSpec, LayoutSpec, MapFrameSpec, NorthLines, ProjectError, RowKey,
    ScorePoints,
};
use serde::Serialize;

pub use freemapper_print::project::Change;

use super::{CourseRef, OpError, load_project, read_courses_for, read_map};

/// What `set_layout` takes: the layout id and the keys to set. A key left out (`None`) keeps the value the layout
/// has, or the default for a new layout.
#[derive(Debug, Clone, Default)]
pub struct LayoutArgs {
    /// The project file or its folder.
    pub project: PathBuf,
    pub id: String,
    pub paper: Option<Paper>,
    /// A page of this size in mm (width and height in portrait) instead of the paper; `Some(None)` goes back to
    /// the paper.
    pub page_mm: Option<Option<[f64; 2]>>,
    pub orientation: Option<Orientation>,
    /// `Some(None)`: print at the map scale.
    pub print_scale: Option<Option<u32>>,
    /// `Some(None)`: centre the printed area.
    pub centre_map_mm: Option<Option<[f64; 2]>>,
    pub margin_mm: Option<f64>,
    pub border_mm: Option<f64>,
    pub crop: Option<bool>,
    pub north_lines: Option<NorthLines>,
    /// Points behind the code of a score course's numbers on the map.
    pub score_points: Option<ScorePoints>,
    pub hide_parts: Option<Vec<String>>,
    /// The training view, as `--view` words (`no-paths`, `no:505.1`, …); an empty list prints the whole map.
    pub view: Option<Vec<String>>,
    pub hide_shared: Option<Vec<String>>,
}

/// The layout `set_layout` wrote.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutResult {
    /// The project file.
    pub path: PathBuf,
    pub change: Change,
    /// The layout as the file reads back, with its elements.
    pub layout: LayoutSpec,
}

/// What `set_element` takes.
#[derive(Debug, Clone)]
pub struct ElementArgs {
    /// The project file or its folder.
    pub project: PathBuf,
    /// The layout id; `None` for the shared elements.
    pub layout: Option<String>,
    /// The element; it replaces the element of the same id.
    pub element: ElementSpec,
}

/// The element `set_element` wrote.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ElementResult {
    /// The project file.
    pub path: PathBuf,
    pub change: Change,
    /// The layout id; `None` for a shared element.
    pub layout: Option<String>,
    pub element: ElementSpec,
}

/// What `assign_mask` takes.
#[derive(Debug, Clone, Default)]
pub struct AssignArgs {
    /// The project file or its folder.
    pub project: PathBuf,
    pub course: CourseRef,
    /// The mask id (a `[[masks]]` entry or a white-out `whiteout-<n>` of the course file); `None` prints the
    /// course without a mask.
    pub mask: Option<String>,
    /// The layout; `None` keeps the course's layout.
    pub layout: Option<String>,
}

/// The assignment `assign_mask` wrote.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AssignResult {
    /// The project file.
    pub path: PathBuf,
    pub change: Change,
    pub assignment: Assignment,
}

/// Adds a layout or changes the keys of the layout of the same id; its elements stay.
pub fn set_layout(args: &LayoutArgs) -> Result<LayoutResult, OpError> {
    let loaded = load_project(&args.project)?;
    let mut layout = loaded
        .project
        .layouts
        .iter()
        .find(|l| l.id == args.id)
        .cloned()
        .unwrap_or_else(|| LayoutSpec {
            id: args.id.clone(),
            paper: Paper::A4,
            page_mm: None,
            orientation: Orientation::Auto,
            print_scale: None,
            map_frame: MapFrameSpec::default(),
            north_lines: NorthLines::Auto,
            score_points: freemapper_print::project::ScorePoints::default(),
            hide_parts: Vec::new(),
            view: Vec::new(),
            elements: Vec::new(),
            hide_shared: Vec::new(),
        });
    let LayoutArgs {
        project: _,
        id: _,
        paper,
        page_mm,
        orientation,
        print_scale,
        centre_map_mm,
        margin_mm,
        border_mm,
        crop,
        north_lines,
        score_points,
        hide_parts,
        view,
        hide_shared,
    } = args.clone();
    let frame = &mut layout.map_frame;
    set(&mut layout.paper, paper);
    set(&mut layout.page_mm, page_mm);
    set(&mut layout.orientation, orientation);
    set(&mut layout.print_scale, print_scale);
    set(&mut frame.centre_map_mm, centre_map_mm);
    set(&mut frame.margin_mm, margin_mm);
    set(&mut frame.border_mm, border_mm);
    set(&mut frame.crop, crop);
    set(&mut layout.north_lines, north_lines);
    set(&mut layout.score_points, score_points);
    set(&mut layout.hide_parts, hide_parts);
    set(&mut layout.view, view);
    set(&mut layout.hide_shared, hide_shared);
    let (lp, change) = project::set_layout(&loaded.path, &layout)
        .map_err(|source| edit_error(&loaded.path, source))?;
    let layout = lp
        .project
        .layouts
        .into_iter()
        .find(|l| l.id == args.id)
        .unwrap_or(layout);
    Ok(LayoutResult {
        path: loaded.path,
        change,
        layout,
    })
}

fn set<T>(field: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *field = value;
    }
}

/// Adds a sheet element to a layout or to the shared elements, or replaces the element of the same id there.
pub fn set_element(args: &ElementArgs) -> Result<ElementResult, OpError> {
    let loaded = load_project(&args.project)?;
    if let Some(id) = &args.layout
        && !loaded.project.layouts.iter().any(|l| &l.id == id)
    {
        return Err(OpError::UnknownLayout {
            id: id.clone(),
            known: loaded
                .project
                .layouts
                .iter()
                .map(|l| l.id.clone())
                .collect(),
        });
    }
    let (_, change) = project::set_element(&loaded.path, args.layout.as_deref(), &args.element)
        .map_err(|source| edit_error(&loaded.path, source))?;
    Ok(ElementResult {
        path: loaded.path,
        change,
        layout: args.layout.clone(),
        element: args.element.clone(),
    })
}

/// Sets the mask (and, when given, the layout) a course or a part prints with; a part without `mask` gets
/// `no_mask`, as the mask of its course applied to it otherwise. The mask must be one of the project file's
/// `[[masks]]` or a white-out of the course file.
pub fn assign_mask(args: &AssignArgs) -> Result<AssignResult, OpError> {
    let loaded = load_project(&args.project)?;
    let map = read_map(&loaded.map_path())?;
    let Some(courses) = args.course.read(&loaded, &map)? else {
        return Err(OpError::AssignNeedsCourseFile);
    };
    // A variation has no assignment of its own: the one of its course with forks or loops applies to it.
    let key = args.course.rows(&courses)?;
    if let Some(mask) = &args.mask {
        let mut known: Vec<String> = loaded.project.masks.iter().map(|m| m.id.clone()).collect();
        known.extend(courses.white_outs.iter().map(|w| w.mask.id.clone()));
        if !known.contains(mask) {
            return Err(OpError::UnknownMask {
                id: mask.clone(),
                known,
            });
        }
    }
    let layout = match &args.layout {
        Some(id) => {
            if !loaded.project.layouts.iter().any(|l| &l.id == id) {
                return Err(OpError::UnknownLayout {
                    id: id.clone(),
                    known: loaded
                        .project
                        .layouts
                        .iter()
                        .map(|l| l.id.clone())
                        .collect(),
                });
            }
            id.clone()
        }
        // The layout the course prints on now: its assignment's, else the first.
        None => layout_for(&loaded.project, key.key()).0.id.clone(),
    };
    // The row's other keys stay: `assign` changes layout and mask only.
    let assignment = Assignment {
        layout,
        mask: args.mask.clone(),
        no_mask: key.part.is_some() && args.mask.is_none(),
        ..own_row(&loaded, key.key())
    };
    let (_, change) = project::set_assignment(&loaded.path, &assignment)
        .map_err(|source| edit_error(&loaded.path, source))?;
    Ok(AssignResult {
        path: loaded.path,
        change,
        assignment,
    })
}

/// The assignment row of `key` as the project file has it, else an empty one whose `layout` the caller sets.
fn own_row(loaded: &project::LoadedProject, key: RowKey<'_>) -> Assignment {
    match loaded.project.own_assignment(key) {
        Some(row) => row.clone(),
        None => Assignment {
            course: key.course.to_string(),
            part: key.part,
            layout: String::new(),
            mask: None,
            no_mask: false,
            split: true,
            variations: Vec::new(),
        },
    }
}

/// What `set_variations` takes.
#[derive(Debug, Clone, Default)]
pub struct VariationsArgs {
    /// The project file or its folder.
    pub project: PathBuf,
    /// A course with forks or loops of the course file.
    pub course: String,
    /// The codes that print, in order; they replace the row's. Empty: the row chooses none.
    pub codes: Vec<String>,
    /// The layout; `None` keeps the course's layout.
    pub layout: Option<String>,
}

/// Writes `variations` on the assignment row of a course with forks or loops: the codes that print, checked
/// against the course file (each once, in the order given, at most
/// [`freemapper_print::variations::MAX_CHOSEN_VARIATIONS`]). The row keeps its mask and, unless `layout` is given,
/// its layout; a new row takes the layout the course prints on now. The team table still adds its codes.
pub fn set_variations(args: &VariationsArgs) -> Result<AssignResult, OpError> {
    use freemapper_print::variations::{SelectionError, resolve_selection};
    let loaded = load_project(&args.project)?;
    let Some(file) = freemapper_print::courses::read_course_file(&loaded)
        .map_err(|err| OpError::Courses(anyhow::Error::new(err)))?
    else {
        return Err(OpError::AssignNeedsCourseFile);
    };
    let course = args.course.clone();
    if !file.variations.courses.iter().any(|c| c.name == course) {
        let refused = file.variations.refused.iter().any(|r| r.name == course);
        if refused || file.raw.courses.iter().any(|c| c.name == course) {
            return Err(OpError::SetVariations(Box::new(if refused {
                SelectionError::VariantOnRefusedCourse { course }
            } else {
                SelectionError::VariantOnPlainCourse { course }
            })));
        }
        if let Some(whole) = course_of_part(&loaded, &course) {
            return Err(OpError::VariationsOfPart {
                name: course,
                course: whole,
            });
        }
        return Err(OpError::UnknownCourse {
            name: course,
            known: file
                .variations
                .courses
                .iter()
                .map(|c| c.name.clone())
                .collect(),
        });
    }
    // The checks of `--variant`: no empty code, at most the cap, every code in the course, each once.
    let codes = if args.codes.is_empty() {
        Vec::new()
    } else {
        resolve_selection(&file, std::slice::from_ref(&course), &args.codes)
            .map_err(|e| OpError::SetVariations(Box::new(e)))?
            .request
            .replace
            .into_iter()
            .next()
            .map(|(_, codes)| codes)
            .unwrap_or_default()
    };
    let layout = match &args.layout {
        Some(id) => {
            if !loaded.project.layouts.iter().any(|l| &l.id == id) {
                return Err(OpError::UnknownLayout {
                    id: id.clone(),
                    known: loaded
                        .project
                        .layouts
                        .iter()
                        .map(|l| l.id.clone())
                        .collect(),
                });
            }
            id.clone()
        }
        None => layout_for(&loaded.project, RowKey::whole(&course))
            .0
            .id
            .clone(),
    };
    let assignment = Assignment {
        layout,
        variations: codes,
        ..own_row(&loaded, RowKey::whole(&course))
    };
    let (_, change) = project::set_assignment(&loaded.path, &assignment)
        .map_err(|source| edit_error(&loaded.path, source))?;
    Ok(AssignResult {
        path: loaded.path,
        change,
        assignment,
    })
}

/// The course whose rows apply to the part `name`; `None` when `name` is no part, or the courses do not load.
fn course_of_part(loaded: &project::LoadedProject, name: &str) -> Option<String> {
    let map = read_map(&loaded.map_path()).ok()?;
    let courses = read_courses_for(loaded, &map, name).ok()??;
    match courses.named(name)? {
        Named::Part(part) => Some(courses.row_key(part).course.to_string()),
        _ => None,
    }
}

/// A refusal of the project file as an [`OpError`]: a failed write, or a change that was not made.
pub(super) fn edit_error(path: &std::path::Path, source: ProjectError) -> OpError {
    match source {
        err @ ProjectError::Write { .. } => OpError::WriteFile {
            path: path.to_path_buf(),
            source: anyhow::Error::new(err),
        },
        ProjectError::NotEditable { target, .. } => OpError::NotEditable {
            path: path.to_path_buf(),
            target,
        },
        source => OpError::EditProject {
            path: path.to_path_buf(),
            source: Box::new(source),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::viktoriapark_copy;
    use freemapper_print::project::{Anchor, AnchorTarget, Corner, ElementKind};

    #[test]
    fn assign_mask_on_a_variation_writes_the_base_row() {
        use crate::ops::testing::{variations_copy, variations_row};
        let dir = variations_copy(
            "luebeck-variations.ppen",
            false,
            &variations_row("Gabel", &["A", "B"]),
        );
        // The editor's assign goes through this op with the course of the sheet on screen.
        let result = assign_mask(&AssignArgs {
            project: dir.path().to_path_buf(),
            course: "Gabel B".into(),
            mask: None,
            layout: Some("a4".into()),
        })
        .unwrap();
        assert_eq!(result.assignment.course, "Gabel");
        assert_eq!(result.assignment.variations, ["A", "B"]);
        let loaded = crate::ops::load_project(dir.path()).unwrap();
        let rows: Vec<_> = loaded
            .project
            .assignments
            .iter()
            .map(|a| a.course.as_str())
            .collect();
        assert_eq!(rows, ["Gabel"]);
        // `split = false` stays on the row as the variations do, and a row of a part is not the course's.
        let file = dir.path().join(project::FILE_NAME);
        let text = std::fs::read_to_string(&file).unwrap();
        let part = "[[assignments]]\ncourse = \"Gabel\"\npart = 2\nlayout = \"a4\"\n[[assignments]]\nsplit = false\n";
        std::fs::write(&file, text.replacen("[[assignments]]\n", part, 1)).unwrap();
        // The name of the course with forks or loops works too.
        let result = assign_mask(&AssignArgs {
            project: dir.path().to_path_buf(),
            course: "Gabel".into(),
            mask: None,
            layout: None,
        })
        .unwrap();
        assert_eq!(result.assignment.course, "Gabel");
        assert_eq!(result.assignment.part, None);
        assert_eq!(result.assignment.variations, ["A", "B"]);
        assert!(!result.assignment.split);
    }

    #[test]
    fn assign_mask_on_a_course_in_parts_writes_the_row_of_the_course() {
        let dir = crate::ops::testing::variations_copy("luebeck-parts.ppen", false, "");
        let assigned = |course: &str| {
            let result = assign_mask(&AssignArgs {
                project: dir.path().to_path_buf(),
                course: course.into(),
                mask: None,
                layout: Some("a4".into()),
            });
            result.unwrap().assignment
        };
        assert_eq!(assigned("Wechsel").course, "Wechsel");
        assert_eq!(assigned("Gabel A").course, "Gabel");
        // The course of that name, not part 2 of Wechsel.
        assert_eq!(assigned("Wechsel-2").course, "Wechsel-2");
    }

    #[test]
    fn set_variations_writes_the_codes_and_keeps_layout_and_mask() {
        use crate::ops::testing::variations_copy;
        use freemapper_print::variations::SelectionError as S;
        let dir = variations_copy(
            "luebeck-variations.ppen",
            false,
            "[[masks]]\nid = \"w\"\npolygons = [[[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]]]\n\
             [[assignments]]\ncourse = \"Gabel\"\nlayout = \"a4\"\nmask = \"w\"\n",
        );
        let set = |course: &str, codes: &[&str]| {
            set_variations(&VariationsArgs {
                project: dir.path().to_path_buf(),
                course: course.into(),
                codes: codes.iter().map(|c| c.to_string()).collect(),
                layout: None,
            })
        };
        let result = set("Gabel", &["B", "A", "B"]).unwrap();
        assert_eq!(result.change, Change::Changed);
        assert_eq!(result.assignment.variations, ["B", "A"]);
        assert_eq!(result.assignment.mask.as_deref(), Some("w"));
        assert_eq!(result.assignment.layout, "a4");
        // A course without a row gets one on the layout it prints on now.
        let result = set("Schleife", &["CAB"]).unwrap();
        assert_eq!(result.change, Change::Added);
        assert_eq!(result.assignment.layout, "a4");
        let loaded = crate::ops::load_project(dir.path()).unwrap();
        assert_eq!(loaded.project.assignments[0].variations, ["B", "A"]);
        assert_eq!(loaded.project.assignments[1].variations, ["CAB"]);
        // An empty list takes the choice back.
        assert!(set("Gabel", &[]).unwrap().assignment.variations.is_empty());
        let loaded = crate::ops::load_project(dir.path()).unwrap();
        assert!(loaded.project.assignments[0].variations.is_empty());
        assert_eq!(loaded.project.assignments[0].mask.as_deref(), Some("w"));
        let refused = |course: &str, codes: &[&str]| match set(course, codes) {
            Err(OpError::SetVariations(e)) => *e,
            other => panic!("{other:?}"),
        };
        assert!(matches!(
            refused("Kurz", &["A"]),
            S::VariantOnPlainCourse { .. }
        ));
        assert!(matches!(refused("Gabel", &["C"]), S::UnknownVariant { .. }));
        assert!(matches!(refused("Gabel", &[""]), S::EmptyCode));
        assert!(matches!(refused("Gabel", &[" "]), S::EmptyCode));
        let many: Vec<String> = (0..=freemapper_print::variations::MAX_CHOSEN_VARIATIONS)
            .map(|i| format!("A{i}"))
            .collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        assert!(matches!(refused("Gabel", &many), S::TooManyVariants { .. }));
        assert!(matches!(
            set("Gabel A", &["A"]),
            Err(OpError::UnknownCourse { .. })
        ));
        // Nothing of the refusals reached the file.
        let after = crate::ops::load_project(dir.path()).unwrap();
        assert_eq!(after.project.assignments.len(), 2);
    }

    #[test]
    fn a_free_page_is_written_changed_and_taken_back() {
        let dir = viktoriapark_copy();
        let project = dir.path().to_path_buf();
        let set = |page_mm| {
            set_layout(&LayoutArgs {
                project: project.clone(),
                id: "a4-4000".into(),
                page_mm,
                ..LayoutArgs::default()
            })
        };
        let result = set(Some(Some([500.0, 700.0]))).unwrap();
        assert_eq!(result.layout.page_mm, Some([500.0, 700.0]));
        let text = std::fs::read_to_string(&result.path).unwrap();
        assert!(text.contains("page_mm = [500.0, 700.0]\n"), "{text}");
        // Out of range: refused, and the file stays as it was.
        let error = set(Some(Some([5.0, 700.0]))).unwrap_err();
        assert!(matches!(error, OpError::EditProject { .. }), "{error:?}");
        assert_eq!(std::fs::read_to_string(&result.path).unwrap(), text);
        // null goes back to the paper.
        let back = set(Some(None)).unwrap();
        assert_eq!(back.layout.page_mm, None);
        assert!(
            !std::fs::read_to_string(&back.path)
                .unwrap()
                .contains("page_mm")
        );
    }

    #[test]
    fn viktoriapark_gets_a_layout_an_element_and_an_assignment() {
        let dir = viktoriapark_copy();
        let project = dir.path().to_path_buf();
        // The one layout at 1:5000: the other keys and the element stay.
        let result = set_layout(&LayoutArgs {
            project: project.clone(),
            id: "a4-4000".into(),
            print_scale: Some(Some(5000)),
            ..LayoutArgs::default()
        })
        .unwrap();
        assert_eq!(result.change, Change::Changed);
        assert_eq!(result.layout.print_scale, Some(5000));
        assert_eq!(result.layout.map_frame.margin_mm, 12.0);
        assert!(result.layout.map_frame.crop);
        assert_eq!(result.layout.elements[0].id, "descriptions");
        let text = std::fs::read_to_string(&result.path).unwrap();
        assert!(text.contains("print_scale = 5000\n"), "{text}");
        assert!(text.contains("# Vorschlag für Sprintkarten."), "{text}");
        // A new A3 layout with a text.
        let result = set_layout(&LayoutArgs {
            project: project.clone(),
            id: "a3".into(),
            paper: Some(Paper::A3),
            ..LayoutArgs::default()
        })
        .unwrap();
        assert_eq!(result.change, Change::Added);
        let note = ElementSpec {
            id: "note".into(),
            kind: ElementKind::Text,
            anchor: Anchor {
                to: AnchorTarget::Page,
                corner: Corner::BottomLeft,
                offset_mm: [5.0, 5.0],
            },
            lines: vec!["Start 10:00".into()],
            size_pt: Some(10.0),
            box_white: None,
            file: None,
            width_mm: None,
            cell_mm: None,
            content: None,
            columns: None,
        };
        let element = set_element(&ElementArgs {
            project: project.clone(),
            layout: Some("a3".into()),
            element: note.clone(),
        })
        .unwrap();
        assert_eq!(element.change, Change::Added);
        let unknown = set_element(&ElementArgs {
            project: project.clone(),
            layout: Some("a5".into()),
            element: note,
        })
        .unwrap_err();
        assert!(
            matches!(&unknown, OpError::UnknownLayout { id, .. } if id == "a5"),
            "{unknown:?}"
        );
        // The course moves to the new layout, without a mask.
        let assigned = assign_mask(&AssignArgs {
            project: project.clone(),
            course: "Training".into(),
            mask: None,
            layout: Some("a3".into()),
        })
        .unwrap();
        assert_eq!(assigned.change, Change::Changed);
        assert_eq!(assigned.assignment.layout, "a3");
        let loaded = project::load(&assigned.path).unwrap();
        assert_eq!(loaded.project.layouts.len(), 2);
        assert_eq!(loaded.project.layouts[1].elements.len(), 1);
        assert_eq!(loaded.project.assignments[0].layout, "a3");
        // A mask the project does not have, and a course the course file does not have.
        let before = std::fs::read_to_string(&assigned.path).unwrap();
        let err = assign_mask(&AssignArgs {
            project: project.clone(),
            course: "Training".into(),
            mask: Some("window-x".into()),
            layout: None,
        })
        .unwrap_err();
        assert!(
            matches!(&err, OpError::UnknownMask { id, known } if id == "window-x" && known.is_empty()),
            "{err:?}"
        );
        let err = assign_mask(&AssignArgs {
            project,
            course: "Lang".into(),
            ..AssignArgs::default()
        })
        .unwrap_err();
        assert!(matches!(err, OpError::UnknownCourse { .. }), "{err:?}");
        assert_eq!(std::fs::read_to_string(&assigned.path).unwrap(), before);
    }

    #[test]
    fn assign_mask_keeps_the_variations_of_the_row() {
        let dir = viktoriapark_copy();
        let file = dir.path().join(project::FILE_NAME);
        let text = std::fs::read_to_string(&file).unwrap();
        let row = "course = \"Training\"\nlayout = \"a4-4000\"\n";
        assert!(text.contains(row));
        let text = text.replace(row, &format!("{row}variations = [\"B\", \"A\"]\n"));
        let text = format!(
            "{text}\n[[masks]]\nid = \"w\"\npolygons = [[[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]]]\n"
        );
        std::fs::write(&file, text).unwrap();
        let assigned = assign_mask(&AssignArgs {
            project: dir.path().to_path_buf(),
            course: "Training".into(),
            mask: Some("w".into()),
            layout: None,
        })
        .unwrap();
        assert_eq!(assigned.assignment.variations, ["B", "A"]);
        let loaded = project::load(&assigned.path).unwrap();
        assert_eq!(loaded.project.assignments[0].mask.as_deref(), Some("w"));
        assert_eq!(loaded.project.assignments[0].variations, ["B", "A"]);
    }

    #[test]
    fn a_layout_value_the_project_file_refuses_is_not_written() {
        let dir = viktoriapark_copy();
        let file = dir.path().join(project::FILE_NAME);
        let before = std::fs::read_to_string(&file).unwrap();
        let err = set_layout(&LayoutArgs {
            project: dir.path().to_path_buf(),
            id: "a4-4000".into(),
            margin_mm: Some(-1.0),
            ..LayoutArgs::default()
        })
        .unwrap_err();
        let OpError::EditProject { source, .. } = &err else {
            panic!("{err:?}");
        };
        assert!(source.to_string().contains("margin_mm"), "{source}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    }
}
