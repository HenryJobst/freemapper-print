// SPDX-License-Identifier: AGPL-3.0-or-later

//! `init`: writes a starter project file for a map, optionally with the courses of a course file.

use std::path::{Path, PathBuf};

use freemapper_print::course::SourceFormat;
use freemapper_print::courses::{fit_course_file, read_course_file};
use freemapper_print::omap::MapDocument;
use freemapper_print::output;
use freemapper_print::print::Paper;
use freemapper_print::project::{self, KeyComment, LayoutSpec, LoadedProject, RowKey, SheetLang};
use freemapper_print::scale::{MapKind, infer_kind, read_sidecar};
use freemapper_print::sheet::LogoCache;
use freemapper_print::variations::VariantRequest;
use serde::Serialize;

use super::check::{SheetCheck, check_layout};
use super::{OpError, is_format, load_project, read_map};

/// What `init` takes.
#[derive(Debug, Clone)]
pub struct InitArgs {
    /// The project folder; created if missing.
    pub folder: PathBuf,
    /// The map file.
    pub map: PathBuf,
    /// The event title; `None` for the title of the map's `freemapper.toml`, else the map's file name.
    pub title: Option<String>,
    /// The map kind; `None` for `map_kind` of the map's `freemapper.toml`, else inferred.
    pub kind: Option<MapKind>,
    /// A course file (`.ppen` or IOF XML): one layout per print scale, an assignment per course.
    pub courses: Option<PathBuf>,
    /// The language of the texts the starter puts on the sheet.
    pub sheet_lang: SheetLang,
}

/// Where the map kind came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KindSource {
    /// The caller named it.
    Given,
    /// `map_kind` in the map's `freemapper.toml`.
    Sidecar,
    /// Inferred from the symbol set and scale (ADR 0021).
    Inferred,
}

/// What `init` reports while it works, before the file is written.
#[derive(Debug)]
pub enum InitProgress<'a> {
    /// The map's `freemapper.toml` could not be read or parsed, so it counts as missing. `error` is the chain of
    /// causes as the library and the operating system word it (ADR 0024).
    SidecarUnusable { error: &'a str },
    /// The map kind and where it came from.
    Kind { kind: MapKind, source: KindSource },
    /// The course file was read: `path` as the project file names it (relative to the project folder).
    CoursesRead { path: &'a Path, count: usize },
    /// A layout at this print scale is being fitted to the map; it takes a moment on a large map.
    Fitting { scale: u32 },
}

/// Comments `init` writes into the new project file, in the user's language.
#[derive(Debug, Clone)]
pub struct FileComments {
    /// Above `contour_interval_m` (when the starter proposes one, else where it would be).
    pub contour: String,
    /// Above the shared elements: where the footer goes.
    pub footer: String,
}

/// A layout of the new project file.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InitLayout {
    pub id: String,
    pub paper: Paper,
    pub margin_mm: f64,
    pub print_scale: u32,
    /// The map frame takes the map (or, with a course file, the courses) at this scale.
    pub fits: bool,
    /// The courses assigned to the layout, in file order.
    pub courses: Vec<String>,
}

/// What `init` read from the course file.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InitCourses {
    /// The course file as the project file names it: relative to the project folder.
    pub path: PathBuf,
    /// The number of courses.
    pub count: usize,
    /// The file is IOF XML: no print scales, no control descriptions.
    pub iof: bool,
}

/// The project file `init` wrote.
#[derive(Debug, Serialize)]
pub struct InitResult {
    /// The project file, as named by the folder given.
    pub path: PathBuf,
    pub kind: MapKind,
    pub kind_source: KindSource,
    /// The scale of the map file.
    pub map_scale: u32,
    pub layouts: Vec<InitLayout>,
    /// The number of assignments written.
    pub assignments: usize,
    /// `None` without a course file.
    pub course_file: Option<InitCourses>,
    /// The contour interval the starter proposes for the map kind; `None` when it proposes none.
    pub contour_interval_m: Option<f64>,
    /// Whether `contour_interval_m` comes from the map's `freemapper.toml` and not from the proposal for the kind.
    pub contour_from_sidecar: bool,
    /// The layouts `init` added for the paper frames of the map, at the map scale.
    pub frame_layouts: Vec<String>,
    /// Without a course file, when the layout does not fit: what `check` says about its sheet.
    pub check: Option<SheetCheck>,
}

impl InitResult {
    /// Every layout fits its map frame.
    pub fn fits(&self) -> bool {
        self.layouts.iter().all(|l| l.fits)
    }
}

/// What `init --courses` learned from the course file before it wrote anything.
struct CoursePlan {
    /// The course file, absolute.
    file: PathBuf,
    /// Each course and the print scale of its layout, in file order. A variation course is one course here,
    /// by its own name, as its row in the project file names it.
    courses: Vec<(String, u32)>,
    /// The courses with forks or loops that the reader cannot walk. They get no row, but a row that names one
    /// is not stale.
    refused: Vec<String>,
    /// The file is IOF XML: no print scales, no descriptions.
    iof: bool,
    /// The event date the file names, if it parses as `YYYY-MM-DD`.
    date: Option<project::Date>,
    /// The organiser the file names.
    organiser: Option<String>,
}

impl CoursePlan {
    /// The distinct print scales, in the order the courses first use them.
    fn scales(&self) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        for (_, scale) in &self.courses {
            if !out.contains(scale) {
                out.push(*scale);
            }
        }
        out
    }
}

/// The map kind: `given`, else `map_kind` in `freemapper.toml` next to the map, else inferred from the symbol
/// set and scale (ADR 0021), and where it came from. A `freemapper.toml` that cannot be read or parsed goes to
/// `sidecar_unusable` with the chain of its causes.
pub fn detect_kind(
    map: &MapDocument,
    path: &Path,
    given: Option<MapKind>,
    sidecar_unusable: &mut dyn FnMut(&str),
) -> Result<(MapKind, KindSource), OpError> {
    if let Some(kind) = given {
        return Ok((kind, KindSource::Given));
    }
    match read_sidecar(path) {
        Ok(Some(kind)) => return Ok((kind, KindSource::Sidecar)),
        Ok(None) => {}
        // The whole chain: the operating system's error is the source.
        Err(err) => sidecar_unusable(&format!("{:#}", anyhow::Error::new(err))),
    }
    let kind = infer_kind(map, path).ok_or(OpError::KindUnknown)?;
    Ok((kind, KindSource::Inferred))
}

/// Writes a starter project file into `args.folder`. `comments` makes the comments of the file for the map kind
/// and the contour interval the starter proposes. Nothing is written when an error comes before the file.
pub fn init(
    args: &InitArgs,
    comments: &dyn Fn(MapKind, Option<f64>, bool) -> FileComments,
    progress: &mut dyn FnMut(InitProgress<'_>),
) -> Result<InitResult, OpError> {
    if let Some(title) = &args.title
        && title.chars().any(|c| c.is_control() || is_format(c))
    {
        return Err(OpError::TitleControl);
    }
    // `export` writes into `out` later; a link there that leads out of the project stops `init` already
    // (ADR 0041). A folder that does not exist yet holds no link.
    if args.folder.is_dir() {
        output::check_out_folder(&args.folder, &args.folder.join("out"))
            .map_err(OpError::Output)?;
    }
    let map = read_map(&args.map)?;
    let (kind, source) = detect_kind(&map, &args.map, args.kind, &mut |error| {
        progress(InitProgress::SidecarUnusable { error })
    })?;
    let shown = args.folder.join(project::FILE_NAME);
    if shown.exists() {
        return Err(OpError::ProjectExists { path: shown });
    }
    // The course file is read and fitted before anything is created, so that an error writes nothing.
    let plan = match &args.courses {
        Some(file) => Some(plan_courses(&args.map, &args.folder, &map, kind, file)?),
        None => None,
    };
    let folder_error = |err: std::io::Error| OpError::CreateFolder {
        path: args.folder.clone(),
        source: anyhow::Error::new(err),
    };
    std::fs::create_dir_all(&args.folder).map_err(folder_error)?;
    // Both canonical, so that links and `..` do not spoil the relative path.
    let dir = args.folder.canonicalize().map_err(folder_error)?;
    let map_path = args.map.canonicalize().map_err(|err| OpError::ReadMap {
        path: args.map.clone(),
        source: anyhow::Error::new(err),
    })?;
    // The title of the map's `freemapper.toml` comes before the file name (an unusable sidecar counts as
    // missing).
    let title = args
        .title
        .clone()
        .or_else(|| {
            freemapper_print::scale::read_sidecar_title(&map_path)
                .ok()
                .flatten()
        })
        .unwrap_or_else(|| {
            args.map
                .file_stem()
                .map_or_else(|| "map".into(), |s| s.to_string_lossy().into_owned())
        });
    let map_scale = map.georef.scale_denominator;
    let map_rel = project::relative_path(&dir, &map_path);
    progress(InitProgress::Kind { kind, source });
    let course_file = plan.as_ref().map(|plan| InitCourses {
        path: project::relative_path(&dir, &plan.file),
        count: plan.courses.len(),
        iof: plan.iof,
    });
    if let Some(courses) = &course_file {
        progress(InitProgress::CoursesRead {
            path: &courses.path,
            count: courses.count,
        });
    }
    // One layout per print scale; without a course file, one at the map scale.
    let scales = match &plan {
        Some(plan) if !plan.courses.is_empty() => plan.scales(),
        _ => vec![map_scale],
    };
    // Fitting up to twenty sheets per layout takes a moment on a large map.
    let fit = Fit {
        kind,
        lang: args.sheet_lang,
        dir: &dir,
        map: &map,
        map_rel: &map_rel,
        title: &title,
    };
    let mut fitted: Vec<(LayoutSpec, bool, u32)> = Vec::new();
    let mut first: Option<project::Project> = None;
    for &scale in &scales {
        progress(InitProgress::Fitting { scale });
        let (new, fits) = fit.scale(scale, plan.is_some());
        let mut layout = new.layouts[0].clone();
        // With a course file the id names the print scale too, whether the courses need one layout or several.
        if plan.is_some() {
            layout.id = format!("{}-{scale}", layout.id);
        }
        fitted.push((layout, fits, scale));
        first.get_or_insert(new);
    }
    let mut new = first.expect("at least one scale");
    new.layouts = fitted.iter().map(|(l, _, _)| l.clone()).collect();
    if let Some(plan) = &plan {
        new.sources.courses = Some(project::relative_path(&dir, &plan.file));
        // The date and organiser a course-setting program wrote into the file fill {date} and {organiser}.
        new.event.date = plan.date;
        new.event.organiser = plan.organiser.clone();
        // A sheet without a description box (IOF XML) names its course only in the title block.
        new.shared[0].lines[0] = "{event} \u{b7} {course}".into();
        for (name, scale) in &plan.courses {
            let layout = &fitted
                .iter()
                .find(|(_, _, s)| s == scale)
                .expect("a layout for every scale")
                .0;
            new.assignments.push(project::Assignment {
                course: name.clone(),
                part: None,
                layout: layout.id.clone(),
                mask: None,
                no_mask: false,
                split: true,
                variations: Vec::new(),
            });
        }
        if !plan.iof {
            for layout in &mut new.layouts {
                layout.elements.push(description_box());
            }
        }
    }
    // The paper frames freemapper keeps for the map each get a layout at the map scale (ADR 0079).
    let frames = freemapper_print::frames::read_paper_frames(&map_path).map_err(|err| {
        OpError::ReadFrames {
            path: map_path.clone(),
            source: anyhow::Error::new(err),
        }
    })?;
    let frame_plan = freemapper_print::frames::plan_layouts(
        &frames.frames,
        &new.layouts,
        map_scale,
        new.layouts[0].map_frame.margin_mm,
    );
    let frame_layouts: Vec<String> = frame_plan.add.iter().map(|l| l.id.clone()).collect();
    new.layouts.extend(frame_plan.add);
    // A contour interval in the map's `freemapper.toml` (the contract's `[contours] interval_m`) was computed
    // for this map and beats the proposal for the kind; an unusable file counts as missing.
    let sidecar_contour = freemapper_print::scale::read_sidecar_contour_interval(&map_path)
        .ok()
        .flatten();
    if sidecar_contour.is_some() {
        new.map.contour_interval_m = sidecar_contour;
    }
    let contour_from_sidecar = sidecar_contour.is_some();
    let contour = new.map.contour_interval_m;
    let FileComments {
        contour: contour_comment,
        footer: footer_comment,
    } = comments(kind, contour, contour_from_sidecar);
    let key_comments = [
        KeyComment {
            table: "map",
            key: Some("contour_interval_m"),
            text: &contour_comment,
        },
        KeyComment {
            table: "shared",
            key: None,
            text: &footer_comment,
        },
    ];
    let file = dir.join(project::FILE_NAME);
    match project::save_new_with_comments(&file, &new, &key_comments) {
        Ok(()) => {}
        Err(project::ProjectError::Exists { .. }) => {
            return Err(OpError::ProjectExists { path: shown });
        }
        Err(err) => {
            return Err(OpError::WriteFile {
                path: shown,
                source: anyhow::Error::new(err),
            });
        }
    }
    let layouts: Vec<InitLayout> = new
        .layouts
        .iter()
        .zip(&fitted)
        .map(|(layout, (_, fits, scale))| InitLayout {
            id: layout.id.clone(),
            paper: layout.paper,
            margin_mm: layout.map_frame.margin_mm,
            print_scale: *scale,
            fits: *fits,
            courses: plan
                .iter()
                .flat_map(|p| &p.courses)
                .filter(|(_, s)| s == scale)
                .map(|(n, _)| n.clone())
                .collect(),
        })
        .collect();
    // Without a course file, a layout that does not fit gets what `check` will say about it.
    let check = match (&plan, layouts.iter().all(|l| l.fits)) {
        (None, false) => {
            let loaded = LoadedProject {
                path: file.clone(),
                dir: dir.clone(),
                project: new.clone(),
                // `init` writes the default profile.
                rules: freemapper_print::rules::base().clone(),
            };
            Some(check_layout(
                &loaded,
                &map,
                &new.layouts[0],
                &LogoCache::new(),
            ))
        }
        _ => None,
    };
    Ok(InitResult {
        path: shown,
        kind,
        kind_source: source,
        map_scale,
        layouts,
        assignments: new.assignments.len(),
        course_file,
        contour_interval_m: contour,
        contour_from_sidecar,
        frame_layouts,
        check,
    })
}

/// What fitting a starter layout needs besides the scale: the map and where the project lives.
struct Fit<'a> {
    kind: MapKind,
    lang: SheetLang,
    /// The project folder.
    dir: &'a Path,
    map: &'a MapDocument,
    /// The map file as the project file names it (relative to the project folder).
    map_rel: &'a Path,
    title: &'a str,
}

impl Fit<'_> {
    /// The starter at one print scale, fitted to the map (A4, A3, passe-partout; see [`project::fit_starter`]).
    /// With `crop` the map frame cuts the map on purpose, as course sheets do. The layout is `layouts[0]` of the
    /// project returned; the flag says whether the sheet fits without notes.
    fn scale(&self, scale: u32, crop: bool) -> (project::Project, bool) {
        let mut starter = project::starter(
            self.title,
            self.map_rel.to_path_buf(),
            self.kind,
            scale,
            self.lang,
        );
        starter.layouts[0].map_frame.crop = crop;
        project::fit_starter(starter, self.dir, self.map)
    }
}

/// Reads and fits the course file of `init --courses` with the real loader, so that a course file that does
/// not fit the map stops `init` before it writes anything. A `.ppen` gives each course its print scale (the
/// map scale where the file has none); IOF XML has none, so every course takes the map scale. A variation course
/// counts as one course at the place it has in the file, with its own name and print scale.
fn plan_courses(
    map_file: &Path,
    folder: &Path,
    map: &MapDocument,
    kind: MapKind,
    file: &Path,
) -> Result<CoursePlan, OpError> {
    let file = file.canonicalize().map_err(|err| OpError::ReadCourses {
        path: file.to_path_buf(),
        source: anyhow::Error::new(err),
    })?;
    let map_scale = map.georef.scale_denominator;
    let map_path = map_file
        .canonicalize()
        .unwrap_or_else(|_| map_file.to_path_buf());
    let mut probe = project::starter("probe", map_path, kind, map_scale, SheetLang::En);
    probe.sources.courses = Some(file.clone());
    let loaded = LoadedProject {
        path: folder.join(project::FILE_NAME),
        dir: folder.to_path_buf(),
        project: probe,
        rules: freemapper_print::rules::base().clone(),
    };
    let courses_error = |err| OpError::Courses(anyhow::Error::new(err));
    let read = read_course_file(&loaded)
        .map_err(courses_error)?
        .expect("the probe project names a course file");
    // Where each variation course stands among the plain courses; the probe chooses none, so none expands.
    let places: Vec<(String, usize, Option<u32>)> = read
        .variations
        .courses
        .iter()
        .map(|v| (v.name.clone(), v.index, v.print_scale_hint))
        .collect();
    let refused = read
        .variations
        .refused
        .iter()
        .map(|r| r.name.clone())
        .collect();
    let courses =
        fit_course_file(&loaded, map, read, &VariantRequest::default()).map_err(courses_error)?;
    let iof = courses.event.source.format == SourceFormat::IofXml;
    let scale_of = |hint: Option<u32>| match hint {
        Some(scale) if !iof && scale > 0 => scale,
        _ => map_scale,
    };
    let mut planned: Vec<(String, u32)> = courses
        .event
        .courses
        .iter()
        // The rows are for whole courses, so the first part stands for its course.
        .filter_map(|c| match &c.part {
            None => Some((c.name.clone(), scale_of(c.print_scale_hint))),
            Some(p) if p.number == 1 => Some((p.course.clone(), scale_of(c.print_scale_hint))),
            Some(_) => None,
        })
        .collect();
    for (inserted, (name, index, hint)) in places.into_iter().enumerate() {
        let at = (index + inserted).min(planned.len());
        planned.insert(at, (name, scale_of(hint)));
    }
    Ok(CoursePlan {
        file,
        courses: planned,
        refused,
        iof,
        date: courses
            .event
            .source
            .event_date
            .as_deref()
            .and_then(project::parse_event_date),
        organiser: courses.event.source.organiser.clone(),
    })
}

/// What `init --update` takes.
#[derive(Debug, Clone)]
pub struct UpdateArgs {
    /// The project file or its folder.
    pub project: PathBuf,
    /// The course file; `None` for the project's `[sources] courses`. A project without one takes it into
    /// `[sources]`; a different one than the project's is refused.
    pub courses: Option<PathBuf>,
    /// Only report what would be added.
    pub dry_run: bool,
    /// The language of the texts the new layouts' starter puts on the sheet.
    pub sheet_lang: SheetLang,
}

/// Something in the project the course file no longer agrees with. Information only; `update` changes nothing
/// of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StaleEntry {
    /// An assignment for a course the course file does not have.
    NoCourse { course: String },
    /// An assigned course whose print scale in the course file differs from its layout's.
    ScaleDiffers {
        course: String,
        layout: String,
        layout_scale: u32,
        file_scale: u32,
    },
}

/// What `init --update` found and did.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UpdateResult {
    /// The project file.
    pub path: PathBuf,
    /// The layouts added (or, with `dry_run`, that would be), with the new courses each takes.
    pub layouts_added: Vec<InitLayout>,
    /// Course and layout of each assignment added.
    pub assignments_added: Vec<AssignmentAdded>,
    /// The courses of the file that had an assignment already.
    pub present: usize,
    pub stale: Vec<StaleEntry>,
    /// The course file entered under `[sources] courses`, as the project file names it, when the project had none
    /// (with `dry_run`: would be).
    pub sources_added: Option<PathBuf>,
    /// Whether the project file was written.
    pub written: bool,
}

/// An assignment `update` added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AssignmentAdded {
    pub course: String,
    pub layout: String,
}

/// `id`, or `id-2`, `id-3` and so on, the first that is not in `taken`.
fn free_id(id: String, taken: &[String]) -> String {
    if !taken.contains(&id) {
        return id;
    }
    (2..)
        .map(|n| format!("{id}-{n}"))
        .find(|candidate| !taken.contains(candidate))
        .expect("an unused number")
}

/// Takes new print scales and new courses of the course file into an existing project: a layout for each print
/// scale no layout has, an assignment for each course without one. It only adds (comments and hand edits stay),
/// reports stale entries and changes none. Everything is fitted before the first write.
pub fn update(
    args: &UpdateArgs,
    progress: &mut dyn FnMut(InitProgress<'_>),
) -> Result<UpdateResult, OpError> {
    let loaded = load_project(&args.project)?;
    let map_path = loaded.map_path();
    let map = read_map(&map_path)?;
    let map_scale = map.georef.scale_denominator;
    let project_courses = loaded
        .project
        .sources
        .courses
        .as_ref()
        .map(|c| loaded.resolve(c));
    // The file to read, and whether `[sources]` must learn it.
    let (file, new_source) = match (&project_courses, &args.courses) {
        (Some(project), None) => (project.clone(), false),
        (None, None) => return Err(OpError::UpdateNeedsCourseFile),
        (project, Some(given)) => {
            let canon = |p: &Path| {
                p.canonicalize().map_err(|err| OpError::ReadCourses {
                    path: p.to_path_buf(),
                    source: anyhow::Error::new(err),
                })
            };
            let given_canon = canon(given)?;
            match project {
                // The project's file is gone: the given one is another file, and the project must name it.
                Some(project) if project.canonicalize().is_err() => {
                    return Err(OpError::UpdateCourseFileMissing {
                        given: given.clone(),
                        project: project.clone(),
                    });
                }
                Some(project) if canon(project)? != given_canon => {
                    return Err(OpError::UpdateCoursesDiffer {
                        given: given.clone(),
                        project: project.clone(),
                    });
                }
                Some(_) => (given_canon, false),
                None => (given_canon, true),
            }
        }
    };
    let kind = loaded.project.map.kind;
    // Canonical, as `init` has it, so that `plan.file` (canonical) gets a right relative path whatever way the
    // project was named: `.`, a relative folder, a link, `/var` for `/private/var`.
    let dir = loaded
        .dir
        .canonicalize()
        .map_err(|err| OpError::LoadProject {
            path: loaded.path.clone(),
            source: anyhow::Error::new(err),
        })?;
    let plan = plan_courses(&map_path, &dir, &map, kind, &file)?;
    let courses_rel = project::relative_path(&dir, &plan.file);
    progress(InitProgress::CoursesRead {
        path: &courses_rel,
        count: plan.courses.len(),
    });

    let layout_scale = |l: &LayoutSpec| l.print_scale.unwrap_or(map_scale);
    let mut assignments_added: Vec<AssignmentAdded> = Vec::new();
    let mut stale = Vec::new();
    let mut present = 0;
    // Courses that need a layout of their own scale: (course, scale).
    let mut needing: Vec<(String, u32)> = Vec::new();
    for (name, scale) in &plan.courses {
        match loaded.project.own_assignment(RowKey::whole(name)) {
            Some(assignment) => {
                present += 1;
                if let Some(layout) = loaded
                    .project
                    .layouts
                    .iter()
                    .find(|l| l.id == assignment.layout)
                    && layout_scale(layout) != *scale
                {
                    stale.push(StaleEntry::ScaleDiffers {
                        course: name.clone(),
                        layout: layout.id.clone(),
                        layout_scale: layout_scale(layout),
                        file_scale: *scale,
                    });
                }
            }
            // A course layout of the scale takes the course: one with `crop`, as `init --courses` writes them. The
            // layout of a plain `init` at the map scale and the layouts of the paper frames do not count, because
            // they are not made for courses (no crop, no description box). The first in file order wins.
            None => match loaded
                .project
                .layouts
                .iter()
                .find(|l| l.map_frame.crop && layout_scale(l) == *scale)
            {
                Some(layout) => assignments_added.push(AssignmentAdded {
                    course: name.clone(),
                    layout: layout.id.clone(),
                }),
                None => needing.push((name.clone(), *scale)),
            },
        }
    }
    for assignment in &loaded.project.assignments {
        if !plan.courses.iter().any(|(n, _)| *n == assignment.course)
            && !plan.refused.contains(&assignment.course)
        {
            let entry = StaleEntry::NoCourse {
                course: assignment.course.clone(),
            };
            // A course can have a row of its own and one per part.
            if !stale.contains(&entry) {
                stale.push(entry);
            }
        }
    }

    // One new layout per scale no layout has, fitted before anything is written.
    let fit = Fit {
        kind,
        lang: args.sheet_lang,
        dir: &dir,
        map: &map,
        map_rel: &loaded.project.sources.map,
        title: &loaded.project.event.title,
    };
    let mut taken: Vec<String> = loaded
        .project
        .layouts
        .iter()
        .map(|l| l.id.clone())
        .collect();
    let mut new_layouts: Vec<(LayoutSpec, bool, u32)> = Vec::new();
    for (_, scale) in &needing {
        if new_layouts.iter().any(|(_, _, s)| s == scale) {
            continue;
        }
        progress(InitProgress::Fitting { scale: *scale });
        let (fitted, fits) = fit.scale(*scale, true);
        let mut layout = fitted.layouts[0].clone();
        layout.id = free_id(format!("{}-{scale}", layout.id), &taken);
        taken.push(layout.id.clone());
        if !plan.iof {
            layout.elements.push(description_box());
        }
        new_layouts.push((layout, fits, *scale));
    }
    for (name, scale) in &needing {
        let layout = &new_layouts
            .iter()
            .find(|(_, _, s)| s == scale)
            .expect("a new layout for every scale")
            .0;
        assignments_added.push(AssignmentAdded {
            course: name.clone(),
            layout: layout.id.clone(),
        });
    }
    // In file order of the courses.
    assignments_added.sort_by_key(|added| {
        plan.courses
            .iter()
            .position(|(n, _)| *n == added.course)
            .unwrap_or(usize::MAX)
    });
    let layouts_added: Vec<InitLayout> = new_layouts
        .iter()
        .map(|(layout, fits, scale)| InitLayout {
            id: layout.id.clone(),
            paper: layout.paper,
            margin_mm: layout.map_frame.margin_mm,
            print_scale: *scale,
            fits: *fits,
            courses: assignments_added
                .iter()
                .filter(|added| added.layout == layout.id)
                .map(|added| added.course.clone())
                .collect(),
        })
        .collect();

    let new_assignments: Vec<project::Assignment> = assignments_added
        .iter()
        .map(|added| project::Assignment {
            course: added.course.clone(),
            part: None,
            layout: added.layout.clone(),
            mask: None,
            no_mask: false,
            split: true,
            variations: Vec::new(),
        })
        .collect();
    let new_layout_specs: Vec<LayoutSpec> = new_layouts.iter().map(|(l, _, _)| l.clone()).collect();
    let edit_error = |source| super::edit::edit_error(&loaded.path, source);
    // Every edit is tried in memory first: a project that cannot take one of them (an inline `layouts`,
    // `assignments` or `sources`) is found before the first write, also with `--dry-run`.
    let courses_path = new_source.then_some(courses_rel.as_path());
    project::check_additions(
        &loaded.path,
        &project::Additions {
            sources_courses: courses_path,
            layouts: &new_layout_specs,
            assignments: &new_assignments,
        },
    )
    .map_err(edit_error)?;

    let written = if args.dry_run {
        false
    } else {
        write_additions(
            &loaded.path,
            courses_path,
            &new_layout_specs,
            &new_assignments,
        )?
    };
    Ok(UpdateResult {
        path: loaded.path,
        layouts_added,
        assignments_added,
        present,
        stale,
        sources_added: new_source.then(|| courses_rel.clone()),
        written,
    })
}

/// What `update` has written to the project file so far.
#[derive(Default)]
struct Wrote {
    sources: bool,
    layouts: usize,
    assignments: usize,
}

impl Wrote {
    fn any(&self) -> bool {
        self.sources || self.layouts > 0 || self.assignments > 0
    }
}

/// Writes `[sources] courses`, the layouts and the assignments, in this order, each through the edit function of
/// its kind. Returns whether anything was written. `update` adds only: a table that exists now (the file changed
/// since it was read) is an error and nothing is overwritten. A failure after the first write says what was written.
fn write_additions(
    path: &Path,
    courses: Option<&Path>,
    layouts: &[LayoutSpec],
    assignments: &[project::Assignment],
) -> Result<bool, OpError> {
    use super::edit::Change;
    let edit_error = |source| super::edit::edit_error(path, source);
    let mut wrote = Wrote::default();
    let result = (|| -> Result<(), OpError> {
        let changed = || OpError::UpdateChangedMeanwhile {
            path: path.to_path_buf(),
        };
        // The edit functions would replace a table that exists; `update` adds only. So the file is read again
        // before each write, and a table of the same id that differs from the new one is an error.
        let current = || super::load_project(path);
        if let Some(courses) = courses {
            let loaded = current()?;
            if loaded
                .project
                .sources
                .courses
                .as_deref()
                .is_some_and(|had| had != courses)
            {
                return Err(changed());
            }
            let (_, change) = project::set_sources_courses(path, courses).map_err(edit_error)?;
            wrote.sources = change == Change::Added;
        }
        for layout in layouts {
            if current()?
                .project
                .layouts
                .iter()
                .any(|l| l.id == layout.id && l != layout)
            {
                return Err(changed());
            }
            let (_, change) = project::set_layout(path, layout).map_err(edit_error)?;
            wrote.layouts += usize::from(change == Change::Added);
        }
        for assignment in assignments {
            if current()?
                .project
                .assignments
                .iter()
                .any(|a| a.key() == assignment.key() && a != assignment)
            {
                return Err(changed());
            }
            let (_, change) = project::set_assignment(path, assignment).map_err(edit_error)?;
            wrote.assignments += usize::from(change == Change::Added);
        }
        Ok(())
    })();
    match result {
        Ok(()) => Ok(wrote.any()),
        Err(cause) if wrote.any() => Err(OpError::UpdateStopped {
            path: path.to_path_buf(),
            sources: wrote.sources,
            layouts: wrote.layouts,
            assignments: wrote.assignments,
            cause: Box::new(cause),
        }),
        Err(cause) => Err(cause),
    }
}

/// The control description box of a course layout: top-right corner of the map frame, which the starter's
/// title block (top left) and scale check bar (bottom right) leave free. The cell size is the rule profile's.
fn description_box() -> project::ElementSpec {
    project::ElementSpec {
        id: "descriptions".into(),
        kind: project::ElementKind::ControlDescriptions,
        anchor: project::Anchor {
            to: project::AnchorTarget::MapFrame,
            corner: project::Corner::TopRight,
            offset_mm: [2.0, 2.0],
        },
        lines: vec![],
        size_pt: None,
        box_white: None,
        file: None,
        width_mm: None,
        cell_mm: None,
        content: None,
        columns: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::check::SheetCheck;
    use crate::ops::testing::viktoriapark;

    fn args(folder: &Path, courses: Option<PathBuf>) -> InitArgs {
        InitArgs {
            folder: folder.to_path_buf(),
            map: viktoriapark().join("berlin-viktoriapark.omap"),
            title: None,
            kind: None,
            courses,
            sheet_lang: SheetLang::En,
        }
    }

    fn comments(kind: MapKind, contour: Option<f64>, from_sidecar: bool) -> FileComments {
        FileComments {
            contour: format!("{kind:?} {contour:?} {from_sidecar}"),
            footer: "footer".into(),
        }
    }

    #[test]
    fn a_contour_interval_in_the_sidecar_beats_the_proposal() {
        let dir = tempfile::tempdir().unwrap();
        let src = viktoriapark();
        std::fs::copy(
            src.join("berlin-viktoriapark.omap"),
            dir.path().join("map.omap"),
        )
        .unwrap();
        let mut sidecar = std::fs::read_to_string(src.join("freemapper.toml")).unwrap();
        sidecar.push_str("\n[contours]\ninterval_m = 2.5\n");
        std::fs::write(dir.path().join("freemapper.toml"), sidecar).unwrap();
        let folder = dir.path().join("new");
        let mut input = args(&folder, None);
        input.map = dir.path().join("map.omap");
        let result = init(&input, &comments, &mut |_| {}).unwrap();
        assert_eq!(result.contour_interval_m, Some(2.5));
        assert!(result.contour_from_sidecar);
        let text = std::fs::read_to_string(&result.path).unwrap();
        assert!(text.contains("# Sprint Some(2.5) true\n"), "{text}");
        assert!(text.contains("contour_interval_m = 2.5"), "{text}");
    }

    #[test]
    fn viktoriapark_with_its_course_file_gets_one_layout_and_one_assignment() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("new");
        let mut seen = Vec::new();
        let result = init(
            &args(&folder, Some(viktoriapark().join("training.ppen"))),
            &comments,
            &mut |p| {
                seen.push(match p {
                    InitProgress::SidecarUnusable { .. } => "sidecar".to_string(),
                    InitProgress::Kind { source, .. } => format!("kind {source:?}"),
                    InitProgress::CoursesRead { count, .. } => format!("courses {count}"),
                    InitProgress::Fitting { scale } => format!("fitting {scale}"),
                })
            },
        )
        .unwrap();
        assert_eq!(seen, ["kind Sidecar", "courses 1", "fitting 4000"]);
        assert_eq!(result.path, folder.join(project::FILE_NAME));
        assert_eq!(result.kind, MapKind::Sprint);
        assert_eq!(result.kind_source, KindSource::Sidecar);
        assert_eq!(result.map_scale, 4000);
        assert_eq!(result.layouts.len(), 1);
        assert_eq!(result.layouts[0].id, "a4-4000");
        assert_eq!(result.layouts[0].print_scale, 4000);
        assert_eq!(result.layouts[0].courses, ["Training"]);
        assert_eq!(result.assignments, 1);
        let courses = result.course_file.as_ref().unwrap();
        assert_eq!((courses.count, courses.iof), (1, false));
        assert_eq!(result.contour_interval_m, Some(2.0));
        assert!(result.check.is_none());
        let text = std::fs::read_to_string(&result.path).unwrap();
        assert!(text.contains("# Sprint Some(2.0) false\n"), "{text}");
        assert!(!result.contour_from_sidecar);
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["kind_source"], "sidecar");
        assert_eq!(json["layouts"][0]["courses"][0], "Training");
        // A second init into the same folder overwrites nothing.
        let again = init(&args(&folder, None), &comments, &mut |_| {}).unwrap_err();
        assert!(matches!(again, OpError::ProjectExists { .. }), "{again:?}");
    }

    #[test]
    fn viktoriapark_without_course_file_says_what_check_will_say() {
        let dir = tempfile::tempdir().unwrap();
        let result = init(&args(dir.path(), None), &comments, &mut |_| {}).unwrap();
        assert_eq!(result.layouts[0].id, "a4");
        assert!(!result.fits());
        assert!(result.course_file.is_none());
        let Some(SheetCheck::Drawn(sheet)) = &result.check else {
            panic!("{:?}", result.check);
        };
        let kinds: Vec<_> = sheet.notes.iter().map(crate::ops::Notice::kind).collect();
        assert_eq!(
            kinds,
            ["overflow", "copyright_truncated", "footer_overlaps_map"]
        );
    }

    // ---- update ----

    fn luebeck_dir() -> PathBuf {
        PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/examples/luebeck-competition-courses"
        ))
    }

    /// A copy of the Lübeck courses example; with `without_c` the layout and the assignment of course C are cut
    /// out, as if the course file had gained C later.
    fn luebeck_project(without_c: bool) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "freemapper-print.toml",
            "luebeck.omap",
            "freemapper.toml",
            "courses.ppen",
            "courses.xml",
        ] {
            std::fs::copy(luebeck_dir().join(name), dir.path().join(name)).unwrap();
        }
        let file = dir.path().join(project::FILE_NAME);
        if without_c {
            let text = std::fs::read_to_string(&file).unwrap();
            let a = text.find("# Bahn C").unwrap();
            let b = text.find("[[assignments]]\ncourse = \"A\"").unwrap();
            let text = format!("{}{}", &text[..a], &text[b..]);
            let text = text.replace(
                "[[assignments]]\ncourse = \"C\"\nlayout = \"a3-3000\"\n\n",
                "",
            );
            std::fs::write(&file, text).unwrap();
        }
        (dir, file)
    }

    fn up(file: &Path) -> UpdateArgs {
        UpdateArgs {
            project: file.to_path_buf(),
            courses: None,
            dry_run: false,
            sheet_lang: SheetLang::En,
        }
    }

    #[test]
    fn adds_layout_for_new_scale_and_assignments() {
        let (_dir, file) = luebeck_project(true);
        let mut seen = Vec::new();
        let result = update(&up(&file), &mut |p| {
            if let InitProgress::Fitting { scale } = p {
                seen.push(scale);
            }
        })
        .unwrap();
        assert_eq!(seen, [3000]);
        assert!(result.written);
        assert_eq!(result.layouts_added.len(), 1);
        let added = &result.layouts_added[0];
        assert_eq!(added.print_scale, 3000);
        assert_eq!(added.courses, ["C"]);
        assert!(added.id.ends_with("-3000"), "{}", added.id);
        assert_eq!(
            result.assignments_added,
            [AssignmentAdded {
                course: "C".into(),
                layout: added.id.clone()
            }]
        );
        assert_eq!(result.present, 2);
        assert!(result.stale.is_empty());
        let loaded = load_project(&file).unwrap();
        let layout = loaded
            .project
            .layouts
            .iter()
            .find(|l| l.id == added.id)
            .unwrap();
        assert!(layout.map_frame.crop);
        assert!(layout.elements.iter().any(|e| e.id == "descriptions"));
        assert!(
            loaded
                .project
                .assignments
                .iter()
                .any(|a| a.course == "C" && a.layout == added.id)
        );
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["assignments_added"][0]["course"], "C");
        assert_eq!(json["assignments_added"][0]["layout"], added.id.as_str());
        assert!(json["sources_added"].is_null());
    }

    #[test]
    fn new_course_on_existing_scale_takes_existing_layout() {
        let (_dir, file) = luebeck_project(false);
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(
            &file,
            text.replace(
                "[[assignments]]\ncourse = \"B\"\nlayout = \"a4-4000\"\n\n",
                "",
            ),
        )
        .unwrap();
        let result = update(&up(&file), &mut |_| {}).unwrap();
        assert!(result.layouts_added.is_empty());
        assert_eq!(
            result.assignments_added,
            [AssignmentAdded {
                course: "B".into(),
                layout: "a4-4000".into()
            }]
        );
        assert_eq!(result.present, 2);
        assert!(result.written);
    }

    #[test]
    fn nothing_new_leaves_file_byte_identical() {
        let (_dir, file) = luebeck_project(false);
        let before = std::fs::read(&file).unwrap();
        let result = update(&up(&file), &mut |_| {}).unwrap();
        assert!(result.layouts_added.is_empty() && result.assignments_added.is_empty());
        assert_eq!(result.present, 3);
        assert!(!result.written);
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }

    #[test]
    fn hand_edits_and_comments_survive() {
        let (_dir, file) = luebeck_project(true);
        let mut text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("orientation = \"landscape\""));
        text = text.replace(
            "orientation = \"landscape\"",
            "orientation   =   \"landscape\" # mine",
        );
        text.push_str("\n# a closing comment\n");
        std::fs::write(&file, &text).unwrap();
        let result = update(&up(&file), &mut |_| {}).unwrap();
        let after = std::fs::read_to_string(&file).unwrap();
        // Removing what is new yields the old text: every old line is there in order, and the lines in between
        // belong to at most two added blocks (the layout, the assignment).
        let new_lines: Vec<&str> = after.lines().collect();
        let mut old_lines = text.lines().peekable();
        let mut added: Vec<Vec<&str>> = Vec::new();
        let mut in_run = false;
        for line in &new_lines {
            if old_lines.peek() == Some(line) {
                old_lines.next();
                in_run = false;
            } else {
                if !in_run {
                    added.push(Vec::new());
                    in_run = true;
                }
                added.last_mut().unwrap().push(line);
            }
        }
        assert!(
            old_lines.next().is_none(),
            "an old line is gone or changed\n{after}"
        );
        assert!(added.len() <= 2, "{added:#?}");
        let joined = added.concat().join("\n");
        assert!(joined.contains("[[layouts]]"), "{joined}");
        assert!(joined.contains(&format!("id = \"{}\"", result.layouts_added[0].id)));
        assert!(joined.contains("course = \"C\""), "{joined}");
        assert!(after.contains("# a closing comment"));
    }

    #[test]
    fn second_run_is_nothing_new() {
        let (_dir, file) = luebeck_project(true);
        assert!(update(&up(&file), &mut |_| {}).unwrap().written);
        let before = std::fs::read(&file).unwrap();
        let again = update(&up(&file), &mut |_| {}).unwrap();
        assert!(!again.written);
        assert!(again.layouts_added.is_empty() && again.assignments_added.is_empty());
        assert_eq!(again.present, 3);
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }

    #[test]
    fn different_courses_file_is_refused() {
        let (dir, file) = luebeck_project(true);
        let before = std::fs::read(&file).unwrap();
        let mut input = up(&file);
        input.courses = Some(dir.path().join("courses.xml"));
        let err = update(&input, &mut |_| {}).unwrap_err();
        assert!(
            matches!(err, OpError::UpdateCoursesDiffer { .. }),
            "{err:?}"
        );
        assert_eq!(std::fs::read(&file).unwrap(), before);
        // The same file under another spelling is accepted.
        input.courses = Some(dir.path().join(".").join("courses.ppen"));
        assert!(update(&input, &mut |_| {}).is_ok());
    }

    #[test]
    fn missing_project_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let err = update(&up(dir.path()), &mut |_| {}).unwrap_err();
        assert!(matches!(err, OpError::LoadProject { .. }), "{err:?}");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn dry_run_reports_and_writes_nothing() {
        let (_dir, file) = luebeck_project(true);
        let before = std::fs::read(&file).unwrap();
        let mut input = up(&file);
        input.dry_run = true;
        let result = update(&input, &mut |_| {}).unwrap();
        assert!(!result.written);
        assert_eq!(result.layouts_added.len(), 1);
        assert_eq!(result.assignments_added.len(), 1);
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }

    #[test]
    fn stale_entries_reported_not_changed() {
        let (_dir, file) = luebeck_project(false);
        let mut text = std::fs::read_to_string(&file).unwrap();
        text = text.replacen("print_scale = 4000", "print_scale = 5000", 1);
        text.push_str("\n[[assignments]]\ncourse = \"Gone\"\nlayout = \"a4-4000\"\n");
        for part in [1, 2] {
            let row = "\n[[assignments]]\ncourse = \"Gone\"\nlayout = \"a4-4000\"\npart = ";
            text.push_str(&format!("{row}{part}\n"));
        }
        std::fs::write(&file, &text).unwrap();
        let result = update(&up(&file), &mut |_| {}).unwrap();
        assert!(!result.written);
        let gone = StaleEntry::NoCourse {
            course: "Gone".into(),
        };
        let named = result.stale.iter().filter(|entry| **entry == gone);
        assert_eq!(named.count(), 1, "{:?}", result.stale);
        assert!(result.stale.contains(&StaleEntry::ScaleDiffers {
            course: "A".into(),
            layout: "a4-4000".into(),
            layout_scale: 5000,
            file_scale: 4000,
        }));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    }

    #[test]
    fn layout_id_collision_gets_suffix() {
        let (_dir, file) = luebeck_project(true);
        let mut dry = up(&file);
        dry.dry_run = true;
        let id = update(&dry, &mut |_| {}).unwrap().layouts_added[0]
            .id
            .clone();
        let mut text = std::fs::read_to_string(&file).unwrap();
        text.push_str(&format!(
            "\n[[layouts]]\nid = \"{id}\"\nprint_scale = 5000\n"
        ));
        std::fs::write(&file, &text).unwrap();
        let result = update(&up(&file), &mut |_| {}).unwrap();
        assert_eq!(result.layouts_added[0].id, format!("{id}-2"));
        let after = std::fs::read_to_string(&file).unwrap();
        assert!(
            after.contains(&format!("id = \"{id}\"\nprint_scale = 5000")),
            "{after}"
        );
    }

    /// `text` without the part from `from` up to (not including) `to`.
    fn cut(text: &str, from: &str, to: &str) -> String {
        let a = text.find(from).unwrap_or_else(|| panic!("no {from:?}"));
        let b = a + text[a..].find(to).unwrap_or_else(|| panic!("no {to:?}"));
        format!("{}{}", &text[..a], &text[b..])
    }

    /// The Lübeck project with no course file and no assignment; its layouts print at 5000 and 3000.
    fn luebeck_without_courses() -> (tempfile::TempDir, PathBuf) {
        let (dir, file) = luebeck_project(false);
        let text = std::fs::read_to_string(&file).unwrap();
        let text = cut(&text, "[[assignments]]", "[[numbers]]");
        let text = text.replace("courses = \"courses.ppen\"\n", "");
        let text = text.replace("print_scale = 4000", "print_scale = 5000");
        std::fs::write(&file, text).unwrap();
        (dir, file)
    }

    #[test]
    fn iof_xml_adds_no_description_box_and_writes_the_course_file_relative() {
        let (dir, file) = luebeck_without_courses();
        let before = std::fs::read_to_string(&file).unwrap();
        let mut input = up(&file);
        // The project folder is named through `..` and a link, the course file by its absolute path.
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        #[cfg(unix)]
        {
            let link = dir.path().join("link");
            std::os::unix::fs::symlink(dir.path(), &link).unwrap();
            input.project = link.join("sub").join("..").join(project::FILE_NAME);
        }
        #[cfg(not(unix))]
        {
            input.project = sub.join("..").join(project::FILE_NAME);
        }
        input.courses = Some(dir.path().join("courses.xml"));
        let result = update(&input, &mut |_| {}).unwrap();
        assert_eq!(result.layouts_added.len(), 1);
        assert_eq!(result.layouts_added[0].print_scale, 4000);
        assert_eq!(
            result.sources_added.as_deref(),
            Some(Path::new("courses.xml"))
        );
        let after = std::fs::read_to_string(&file).unwrap();
        // The exact line, no `..`, no absolute path.
        assert_eq!(
            after.matches("courses = \"courses.xml\"\n").count(),
            1,
            "{after}"
        );
        assert!(after.len() > before.len());
        assert_eq!(
            load_project(&file)
                .unwrap()
                .project
                .sources
                .courses
                .as_deref(),
            Some(Path::new("courses.xml"))
        );
        let loaded = load_project(&file).unwrap();
        let layout = loaded
            .project
            .layouts
            .iter()
            .find(|l| l.id == result.layouts_added[0].id)
            .unwrap();
        assert!(layout.elements.is_empty());
        assert!(layout.map_frame.crop);
        assert_eq!(loaded.project.assignments.len(), 3);
    }

    /// The Lübeck project with course B unassigned (it prints at 4000, like A, on layout `a4-4000`).
    fn luebeck_without_b() -> (tempfile::TempDir, PathBuf) {
        let (dir, file) = luebeck_project(false);
        let text = std::fs::read_to_string(&file).unwrap();
        let text = text.replace(
            "[[assignments]]\ncourse = \"B\"\nlayout = \"a4-4000\"\n\n",
            "",
        );
        std::fs::write(&file, text).unwrap();
        (dir, file)
    }

    #[test]
    fn a_layout_without_crop_does_not_take_a_course() {
        let (_dir, file) = luebeck_without_b();
        let text = std::fs::read_to_string(&file).unwrap();
        let plain = text.replacen(
            "map_frame = { margin_mm = 10.0, crop = true }",
            "map_frame = { margin_mm = 10.0 }",
            1,
        );
        assert_ne!(plain, text);
        std::fs::write(&file, &plain).unwrap();
        let result = update(&up(&file), &mut |_| {}).unwrap();
        // A plain layout (as `init` writes one at the map scale, or for a paper frame) is no course layout: the
        // course gets a layout of its own, with crop and a description box.
        assert_eq!(result.layouts_added.len(), 1);
        let id = result.layouts_added[0].id.clone();
        assert_ne!(id, "a4-4000");
        assert_eq!(result.assignments_added[0].course, "B");
        assert_eq!(result.assignments_added[0].layout, id);
        let loaded = load_project(&file).unwrap();
        let layout = loaded.project.layouts.iter().find(|l| l.id == id).unwrap();
        assert!(layout.map_frame.crop);
        assert!(layout.elements.iter().any(|e| e.id == "descriptions"));
    }

    #[test]
    fn two_course_layouts_of_one_scale_the_first_in_file_order_takes_the_course() {
        let (_dir, file) = luebeck_without_b();
        let text = std::fs::read_to_string(&file).unwrap();
        let first = "[[layouts]]\nid = \"second-4000\"\nprint_scale = 4000\nmap_frame = { margin_mm = 10.0, crop = true }\n\n";
        let text = text.replacen(
            "[[layouts]]\nid = \"a4-4000\"",
            &format!("{first}[[layouts]]\nid = \"a4-4000\""),
            1,
        );
        std::fs::write(&file, &text).unwrap();
        let result = update(&up(&file), &mut |_| {}).unwrap();
        assert!(result.layouts_added.is_empty());
        assert_eq!(
            result.assignments_added,
            [AssignmentAdded {
                course: "B".into(),
                layout: "second-4000".into()
            }]
        );
    }

    #[test]
    fn an_inline_assignments_array_fails_before_anything_is_written() {
        let (_dir, file) = luebeck_project(true);
        let text = std::fs::read_to_string(&file).unwrap();
        let text = cut(&text, "[[assignments]]", "[[numbers]]");
        let text = text.replacen(
            "format = 1\n",
            "format = 1\nassignments = [{ course = \"A\", layout = \"a4-4000\" }, { course = \"B\", layout = \"a4-4000\" }]\n",
            1,
        );
        std::fs::write(&file, text).unwrap();
        // The new layout could be written; the assignment after it could not. Neither is written, also with
        // `--dry-run`.
        let err = assert_error_writes_nothing(&file, &up(&file));
        assert!(matches!(err, OpError::NotEditable { .. }), "{err:?}");
        let mut dry = up(&file);
        dry.dry_run = true;
        let err = assert_error_writes_nothing(&file, &dry);
        assert!(matches!(err, OpError::NotEditable { .. }), "{err:?}");
    }

    #[test]
    fn a_missing_course_file_of_the_project_and_another_given_is_named() {
        let (dir, file) = luebeck_project(true);
        std::fs::remove_file(dir.path().join("courses.ppen")).unwrap();
        let mut input = up(&file);
        input.courses = Some(dir.path().join("courses.xml"));
        let err = assert_error_writes_nothing(&file, &input);
        assert!(
            matches!(err, OpError::UpdateCourseFileMissing { .. }),
            "{err:?}"
        );
    }

    fn assignment(course: &str, layout: &str) -> project::Assignment {
        project::Assignment {
            course: course.into(),
            part: None,
            layout: layout.into(),
            mask: None,
            no_mask: false,
            split: true,
            variations: Vec::new(),
        }
    }

    #[test]
    fn a_table_that_exists_now_is_never_overwritten() {
        let (_dir, file) = luebeck_project(false);
        let before = std::fs::read(&file).unwrap();
        // The file has an assignment of A to a4-4000; adding another layout for A would change it.
        let err = write_additions(&file, None, &[], &[assignment("A", "a3-3000")]).unwrap_err();
        assert!(
            matches!(err, OpError::UpdateChangedMeanwhile { .. }),
            "{err:?}"
        );
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }

    #[test]
    fn a_failure_after_the_first_write_says_what_was_written() {
        let (_dir, file) = luebeck_project(false);
        let loaded = load_project(&file).unwrap();
        let mut layout = loaded.project.layouts[0].clone();
        layout.id = "extra-4000".into();
        let err =
            write_additions(&file, None, &[layout], &[assignment("A", "a3-3000")]).unwrap_err();
        let OpError::UpdateStopped {
            sources,
            layouts,
            assignments,
            cause,
            ..
        } = err
        else {
            panic!("{err:?}");
        };
        assert!(!sources);
        assert_eq!((layouts, assignments), (1, 0));
        assert!(matches!(*cause, OpError::UpdateChangedMeanwhile { .. }));
        // The layout is in the file, which loads.
        assert!(
            load_project(&file)
                .unwrap()
                .project
                .layouts
                .iter()
                .any(|l| l.id == "extra-4000")
        );
    }

    /// The bytes of the project file and, after `update` failed, the same bytes.
    fn assert_error_writes_nothing(file: &Path, input: &UpdateArgs) -> OpError {
        let before = std::fs::read(file).unwrap();
        let err = update(input, &mut |_| {}).unwrap_err();
        assert_eq!(std::fs::read(file).unwrap(), before, "{err:?}");
        err
    }

    #[test]
    fn no_course_file_anywhere_is_refused() {
        let (_dir, file) = luebeck_without_courses();
        let err = assert_error_writes_nothing(&file, &up(&file));
        assert!(matches!(err, OpError::UpdateNeedsCourseFile), "{err:?}");
    }

    #[test]
    fn a_missing_course_file_writes_nothing() {
        let (dir, file) = luebeck_project(true);
        std::fs::remove_file(dir.path().join("courses.ppen")).unwrap();
        let err = assert_error_writes_nothing(&file, &up(&file));
        assert!(matches!(err, OpError::ReadCourses { .. }), "{err:?}");
    }

    #[test]
    fn a_course_file_that_does_not_fit_the_map_writes_nothing() {
        let (dir, file) = luebeck_project(true);
        std::fs::write(dir.path().join("courses.ppen"), "<course-scribe-event>").unwrap();
        let err = assert_error_writes_nothing(&file, &up(&file));
        assert!(matches!(err, OpError::Courses(_)), "{err:?}");
    }

    #[test]
    fn an_inline_sources_table_fails_before_anything_is_written() {
        let (dir, file) = luebeck_without_courses();
        let text = std::fs::read_to_string(&file).unwrap();
        let text = cut(&text, "[sources]", "[map]");
        let text = text.replacen(
            "format = 1\n",
            "format = 1\nsources = { map = \"luebeck.omap\" }\n",
            1,
        );
        std::fs::write(&file, text).unwrap();
        let mut input = up(&file);
        input.courses = Some(dir.path().join("courses.xml"));
        let err = assert_error_writes_nothing(&file, &input);
        assert!(matches!(err, OpError::NotEditable { .. }), "{err:?}");
    }

    // ---- variation courses ----

    /// `init` of a new project in a temporary folder on the Lübeck map with `luebeck-variations.ppen`.
    fn init_variations() -> (tempfile::TempDir, InitResult) {
        init_on_luebeck("luebeck-variations.ppen")
    }

    /// `init` of a new project in a temporary folder on the Lübeck map with the course file `ppen` of the library's
    /// fixtures.
    fn init_on_luebeck(ppen: &str) -> (tempfile::TempDir, InitResult) {
        let dir = tempfile::tempdir().unwrap();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
        let input = InitArgs {
            folder: dir.path().join("new"),
            map: root.join("../tests/fixtures/maps/luebeck.omap"),
            title: None,
            kind: Some(MapKind::Sprint),
            courses: Some(
                root.join("freemapper-print/tests/fixtures/courses")
                    .join(ppen),
            ),
            sheet_lang: SheetLang::En,
        };
        let result = init(&input, &comments, &mut |_| {}).unwrap();
        (dir, result)
    }

    #[test]
    fn init_adds_rows_for_variation_courses() {
        let (_dir, result) = init_variations();
        let loaded = project::load(&result.path).unwrap();
        let rows: Vec<(&str, &str)> = loaded
            .project
            .assignments
            .iter()
            .map(|a| (a.course.as_str(), a.layout.as_str()))
            .collect();
        // One print scale, so one layout takes all three.
        assert_eq!(result.layouts.len(), 1);
        let layout = result.layouts[0].id.as_str();
        assert_eq!(layout, "a3-4000");
        assert_eq!(
            rows,
            [("Kurz", layout), ("Gabel", layout), ("Schleife", layout)]
        );
        assert_eq!(result.layouts[0].courses, ["Kurz", "Gabel", "Schleife"]);
        assert!(
            loaded
                .project
                .assignments
                .iter()
                .all(|a| a.variations.is_empty())
        );
        assert_eq!(result.course_file.as_ref().unwrap().count, 3);
        assert_eq!(result.assignments, 3);
    }

    #[test]
    fn a_course_that_prints_in_parts_gets_one_row() {
        let (_dir, result) = init_on_luebeck("luebeck-parts.ppen");
        let loaded = project::load(&result.path).unwrap();
        let rows = loaded.project.assignments.iter();
        let rows: Vec<_> = rows.map(|a| (a.course.as_str(), a.part)).collect();
        assert_eq!(
            rows,
            [
                "Wechsel",
                "Wende",
                "Dreifach",
                "Doppelwende",
                "Gabel",
                "Wechsel-2"
            ]
            .map(|c| (c, None))
        );
        let updated = update(&up(&result.path), &mut |_| {}).unwrap();
        assert!(updated.stale.is_empty(), "{:?}", updated.stale);
        assert!(updated.assignments_added.is_empty());
        assert_eq!(updated.present, 6);
    }

    #[test]
    fn init_update_does_not_call_variation_courses_stale() {
        let (_dir, result) = init_variations();
        let before = std::fs::read(&result.path).unwrap();
        let updated = update(&up(&result.path), &mut |_| {}).unwrap();
        assert!(updated.stale.is_empty(), "{:?}", updated.stale);
        assert!(updated.assignments_added.is_empty());
        assert_eq!(updated.present, 3);
        assert!(!updated.written);
        assert_eq!(std::fs::read(&result.path).unwrap(), before);
    }
}
