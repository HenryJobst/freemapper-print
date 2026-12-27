// SPDX-License-Identifier: AGPL-3.0-or-later

//! `freemapper-print mcp`: the MCP server on stdio, so an AI agent can read, check, change and export a
//! project. The tools are thin wrappers over [`crate::ops`]; results are compact JSON, notes and errors carry
//! the same texts the CLI prints (ADR 0004). Nothing but JSON-RPC goes to stdout. The tools that write hold one
//! lock of the server, so that each sees what the one before it wrote.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use fluent_bundle::FluentArgs;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::handler::server::{router::tool::ToolRouter, wrapper::Parameters};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router,
};
use serde::{Deserialize, Serialize};

use crate::errors::op_error;
use crate::ops;
use crate::ops::note::Note;
use crate::report::{NoteBudget, SheetOut, check_out, export_out, is_zero, sheet_out};
use crate::text::{Lang, Texts, detect_lang};
use crate::words::printable;
use freemapper_print::print::{Orientation, Paper};
use freemapper_print::project::{self, AnchorTarget, Corner, ElementKind, NorthLines, ScorePoints};
use freemapper_print::scale::MapKind;

use crate::update::background::{CheckContext, check_for_server};
use crate::update::command::{check_for_mcp, install_for_mcp};
use crate::update::release_build;

/// The most notes `check_project` and `export_project` return; `more` counts the rest.
pub(crate) const MAX_NOTES: usize = 200;

/// The most entries a list in a result holds: the files of `export_project`, the sheets of `check_project`, the
/// courses, mask variants and assignments of `project_info` and the courses of `list_courses` and `init_project`. A
/// `more_*` field counts the rest.
pub(crate) const MAX_ENTRIES: usize = 200;

/// The public home of the program, named in the server info and the instructions.
const WEBSITE: &str = "https://github.com/HenryJobst/freemapper-print";

const INSTRUCTIONS: &str = "freemapper-print prints orienteering maps from OpenOrienteering Mapper \
files (.omap) and OCAD files (.ocd, OCAD 12 or later) as PDFs at an exact scale, one sheet per course, per part of a course with map exchanges, or per layout. A project is a folder with a \
freemapper-print.toml that names the map, the optional course file (Purple Pen or IOF XML) and the \
layouts. Start with project_info to see what a project holds, then check_project to see the notes \
of every sheet, and list_descriptions where each course's control description went. init_project \
starts a project and update_project takes new courses of the course file into it; masks_window, masks_corridor, numbers_accept, \
set_layout, set_element, set_description_placement and assign_mask change the project file and keep its comments. Run \
check_project after a change to see its effect. export_project writes the PDFs. Paths must be \
absolute because the server does not know your working folder. check_update says whether a newer \
version exists and install_update installs it, but call install_update with confirm true only after \
the person agreed. When a result has a second block that begins with Note for the person, pass it on to them. \
The messages in the results are German or English; pass lang to choose. \
Manual and source: https://github.com/HenryJobst/freemapper-print";

/// The arguments of every read tool.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct ProjectArgs {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// The arguments of `init_project`, as the CLI's `init`.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct InitIn {
    /// Absolute path of the project folder. It is created when missing and must not hold a
    /// freemapper-print.toml yet.
    folder: String,
    /// Absolute path of the map file (.omap, .xmap, or an OCAD file .ocd of OCAD 12 or later).
    map: String,
    /// The event title. Default: the title in the map's freemapper.toml, else the map's file name.
    title: Option<String>,
    /// The map kind. Default: map_kind in the map's freemapper.toml, else inferred from the symbol set and
    /// scale.
    kind: Option<KindIn>,
    /// Absolute path of a course file (Purple Pen .ppen or IOF XML): one layout per print scale and an
    /// assignment per course.
    courses: Option<String>,
    /// Language of the messages, and of the texts the new file puts on the sheet: "de" or "en".
    lang: Option<String>,
}

/// The arguments of `masks_window`, as the CLI's `masks window`.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct WindowIn {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// The course whose controls get a window; for a course with forks or loops one of its variations, such as
    /// "Gabel A", for a course in parts one of the parts, such as "Mittel-2".
    course: String,
    /// The controls with a window, by code ("31,32") or by place in the course ("2-5"). Default: all.
    controls: Option<String>,
    /// Radius of each window in mm on paper. Default: 15.
    radius: Option<f64>,
    /// Windows with a radius of their own, each "CODE=MM" such as "35=20".
    #[serde(default)]
    radius_for: Vec<String>,
    /// Smallest gap between the edges of two windows in mm on paper, from 1 to 100. Windows too close for it get a
    /// smaller radius. Default: 3.
    gap: Option<f64>,
    /// No window around the start.
    #[serde(default)]
    no_start: bool,
    /// No window around the finish.
    #[serde(default)]
    no_finish: bool,
    /// The mask id. Default: one made from the course name.
    id: Option<String>,
    /// Print the course, or the part, with the new mask.
    #[serde(default)]
    assign: bool,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// The arguments of `masks_corridor`, as the CLI's `masks corridor`.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct CorridorIn {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// The line of the corridor in map mm, "x,y;x,y;...", at least two points.
    points: String,
    /// Width of the corridor in mm on paper. Default: 10.
    width: Option<f64>,
    /// The mask id. Default: `corridor-<n>`.
    id: Option<String>,
    /// Print the course named in course with the new mask; needs course.
    #[serde(default)]
    assign: bool,
    /// The course or part whose layout gives the print scale for the width. Without it, all layouts must print at
    /// one scale.
    course: Option<String>,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// Where a number correction applies.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
enum ScopeIn {
    /// The course or part, with its other variations and other courses of the same name.
    Sheet,
    /// Every course on the course's layout.
    LayoutWide,
}

/// The arguments of `numbers_accept`, as the CLI's `numbers accept`.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct AcceptIn {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// The course; for a course with forks or loops one of its variations, such as "Gabel A", for a course in
    /// parts one of the parts, such as "Mittel-2".
    course: String,
    /// The control code.
    control: String,
    /// sheet: this course or part, with its other variations and other courses of the same name; layout_wide: every
    /// course on its layout.
    scope: ScopeIn,
    /// Direction of the number in degrees (0 is east, counter-clockwise). Goes with gap.
    direction: Option<f64>,
    /// Gap between number and circle in mm on paper. Goes with direction.
    gap: Option<f64>,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// The map kind.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
enum KindIn {
    Sprint,
    Schoolyard,
    Forest,
}

impl From<KindIn> for MapKind {
    fn from(k: KindIn) -> Self {
        match k {
            KindIn::Sprint => MapKind::Sprint,
            KindIn::Schoolyard => MapKind::Schoolyard,
            KindIn::Forest => MapKind::Forest,
        }
    }
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
enum PaperIn {
    A6,
    A5,
    A4,
    A3,
    A2,
}

impl From<PaperIn> for Paper {
    fn from(p: PaperIn) -> Self {
        match p {
            PaperIn::A6 => Paper::A6,
            PaperIn::A5 => Paper::A5,
            PaperIn::A4 => Paper::A4,
            PaperIn::A3 => Paper::A3,
            PaperIn::A2 => Paper::A2,
        }
    }
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
enum OrientationIn {
    Auto,
    Portrait,
    Landscape,
}

impl From<OrientationIn> for Orientation {
    fn from(o: OrientationIn) -> Self {
        match o {
            OrientationIn::Auto => Orientation::Auto,
            OrientationIn::Portrait => Orientation::Portrait,
            OrientationIn::Landscape => Orientation::Landscape,
        }
    }
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
enum NorthLinesIn {
    Auto,
    Never,
}

impl From<NorthLinesIn> for NorthLines {
    fn from(n: NorthLinesIn) -> Self {
        match n {
            NorthLinesIn::Auto => NorthLines::Auto,
            NorthLinesIn::Never => NorthLines::Never,
        }
    }
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
enum ScorePointsIn {
    Off,
    Dash,
    Parentheses,
}

impl From<ScorePointsIn> for ScorePoints {
    fn from(s: ScorePointsIn) -> Self {
        match s {
            ScorePointsIn::Off => ScorePoints::Off,
            ScorePointsIn::Dash => ScorePoints::Dash,
            ScorePointsIn::Parentheses => ScorePoints::Parentheses,
        }
    }
}

/// A field that can be left out (keep the value) or null (clear it).
fn nullable<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// The arguments of `add_frame_layouts`.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct FramesIn {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// Only report which layouts would be added; write nothing. Default: false.
    dry_run: Option<bool>,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// The arguments of `update_project`, as the CLI's `init --update`.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct UpdateIn {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// Absolute path of the course file. Default: the one the project names in `[sources]`. A project without
    /// one takes this file into `[sources]`; a different file than the project's is refused.
    courses: Option<String>,
    /// Only report what would be added; write nothing. Default: false.
    dry_run: Option<bool>,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// The arguments of `set_layout`: the keys of a `[[layouts]]` table. A key left out keeps its value, or takes the
/// default for a new layout.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct LayoutIn {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// The layout id; it names the PDF of the layout.
    id: String,
    /// Default for a new layout: A4.
    paper: Option<PaperIn>,
    /// A page of this size in mm, [width, height] in portrait, 10 to 5080 each, instead of the paper (a map larger
    /// than A3, or a pinboard sheet); null goes back to the paper. The orientation applies to it.
    #[serde(default, deserialize_with = "nullable")]
    page_mm: Option<Option<[f64; 2]>>,
    /// auto takes the orientation in which more of the map fits. Default for a new layout: auto.
    orientation: Option<OrientationIn>,
    /// The print scale denominator, such as 4000; null prints at the map scale.
    #[serde(default, deserialize_with = "nullable")]
    print_scale: Option<Option<u32>>,
    /// The map point (mm on the map sheet) in the centre of the map frame; null centres the printed area.
    #[serde(default, deserialize_with = "nullable")]
    centre_map_mm: Option<Option<[f64; 2]>>,
    /// Width of the passe-partout around the map frame in mm. Default for a new layout: 8.
    margin_mm: Option<f64>,
    /// Width of the frame line in mm; 0 draws none. Default for a new layout: 0.25.
    border_mm: Option<f64>,
    /// The frame cuts the map on purpose, so check reports it as information only.
    crop: Option<bool>,
    /// auto adds north lines when the map has none; never leaves them out.
    north_lines: Option<NorthLinesIn>,
    /// How a score course's numbers read on the map: off (the control code), dash (33-5) or parentheses (33(5)), with
    /// the control's points. A control without points keeps its code.
    score_points: Option<ScorePointsIn>,
    /// Map parts the layout does not print, by name.
    hide_parts: Option<Vec<String>>,
    /// Training view: words such as no-paths, brown-only, no-north-lines, no:505.1,506.1 or only:101,102. The layout
    /// prints the map without the symbols the words leave out; an empty list prints it whole.
    view: Option<Vec<String>>,
    /// Ids of shared elements the layout does not show.
    hide_shared: Option<Vec<String>>,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
enum ElementKindIn {
    TitleBlock,
    Text,
    Logo,
    ScaleCheckBar,
    CreditLine,
    CopyrightLine,
    ControlDescriptions,
}

impl From<ElementKindIn> for ElementKind {
    fn from(k: ElementKindIn) -> Self {
        match k {
            ElementKindIn::TitleBlock => ElementKind::TitleBlock,
            ElementKindIn::Text => ElementKind::Text,
            ElementKindIn::Logo => ElementKind::Logo,
            ElementKindIn::ScaleCheckBar => ElementKind::ScaleCheckBar,
            ElementKindIn::CreditLine => ElementKind::CreditLine,
            ElementKindIn::CopyrightLine => ElementKind::CopyrightLine,
            ElementKindIn::ControlDescriptions => ElementKind::ControlDescriptions,
        }
    }
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
enum AnchorTargetIn {
    Page,
    MapFrame,
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
enum CornerIn {
    TopLeft,
    Top,
    TopRight,
    Left,
    Centre,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl From<CornerIn> for Corner {
    fn from(c: CornerIn) -> Self {
        match c {
            CornerIn::TopLeft => Corner::TopLeft,
            CornerIn::Top => Corner::Top,
            CornerIn::TopRight => Corner::TopRight,
            CornerIn::Left => Corner::Left,
            CornerIn::Centre => Corner::Centre,
            CornerIn::Right => Corner::Right,
            CornerIn::BottomLeft => Corner::BottomLeft,
            CornerIn::Bottom => Corner::Bottom,
            CornerIn::BottomRight => Corner::BottomRight,
        }
    }
}

/// Where an element hangs.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct AnchorIn {
    /// The page, or the map frame inside the passe-partout.
    to: AnchorTargetIn,
    /// The corner or edge of it the element hangs from.
    corner: CornerIn,
    /// Offset in mm inward from that corner, x to the right and y down. Default: [0, 0].
    #[serde(default)]
    offset_mm: [f64; 2],
}

/// The arguments of `set_element`: a sheet element as the project file writes it.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct ElementIn {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// The layout id. Left out: the element is shared by every layout.
    layout: Option<String>,
    /// The element id; an element with this id there is replaced.
    id: String,
    kind: ElementKindIn,
    anchor: AnchorIn,
    /// title_block and text: the lines, with placeholders such as {event} or {course}.
    #[serde(default)]
    lines: Vec<String>,
    /// title_block, text, credit_line and copyright_line: the text size in pt.
    size_pt: Option<f64>,
    /// title_block and text: a white box behind the text. Default: true.
    box_white: Option<bool>,
    /// logo: absolute path of the image (PNG, JPEG or SVG). The file stores it relative to the project file.
    file: Option<String>,
    /// logo: printed width in mm.
    width_mm: Option<f64>,
    /// control_descriptions: printed side of one cell in mm, 4 to 10. Default: the rule profile's size.
    cell_mm: Option<f64>,
    /// control_descriptions: symbols, text, symbols_and_text, or course_file for what the course file sets per course. Default: course_file.
    content: Option<ContentIn>,
    /// control_descriptions: columns the rows are spread over, 1 to 4. Default: 1.
    columns: Option<u8>,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// What a control description shows.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
enum ContentIn {
    /// What the course file sets for the course.
    CourseFile,
    /// The IOF symbols in columns C to H.
    Symbols,
    /// A sentence in place of columns C to H.
    Text,
    /// The symbols, and the sentence in a column beside them.
    SymbolsAndText,
}

/// What `auto` does when no spot is free.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
enum FallbackIn {
    /// Print the box anyway where it covers the least map detail, even over the course or another element, and warn.
    Warn,
    /// Leave the description out of the sheet.
    Omit,
    /// Print the description on a back page.
    Back,
}

/// Where a description goes: "auto", the text the CLI's --at takes, or an anchor.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(untagged)]
enum AtIn {
    /// "auto" (the program looks for a free spot), or `CORNER[:X,Y][:page|:frame]` as for descriptions set --at.
    Word(String),
    /// A fixed position.
    Anchor(AnchorIn),
}

/// The arguments of `set_description_placement`.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct DescriptionIn {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// The course of the course file, or a part of it, such as "Mittel-2". accept needs one sheet, so for a course in
    /// parts it takes a part only.
    course: String,
    /// "auto", the text `CORNER[:X,Y][:page|:frame]` (as descriptions set --at), or {to, corner, offset_mm}: page or map_frame, a corner or edge of it, and the offset in mm inward from it. A new row starts with "auto".
    at: Option<AtIn>,
    /// What auto does when no spot is free: warn (default), omit or back. A fixed position never falls back.
    fallback: Option<FallbackIn>,
    /// The cell size to start from, in mm on paper, 4 to 10.
    cell_mm: Option<f64>,
    /// Columns the rows are spread over, 1 to 4; counts more than the columns of the element.
    columns: Option<u8>,
    /// true: turn the spot that auto found into a fixed position (the nearest page corner and the offsets, with the cell size it used). Goes alone, without at, fallback, cell_mm and columns.
    #[serde(default)]
    accept: bool,
    /// true: report the row without writing it.
    #[serde(default)]
    dry_run: bool,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// The arguments of `list_descriptions`, as `descriptions list` takes them.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct DescriptionsListIn {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// Only this course of the course file, a variation such as "Gabel A" or a part such as "Mittel-2". The name of a
    /// course with forks or loops gives its printed variations, that of a course in parts its parts. Default: every
    /// course.
    course: Option<String>,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// One course of `list_descriptions`.
#[derive(Serialize)]
struct DescriptionCourseOut {
    course: String,
    /// As in `check_project`: both only for a part.
    #[serde(skip_serializing_if = "Option::is_none")]
    base_course: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    part: Option<u32>,
    /// The `[[description_placements]]` row; null when the layout's control_descriptions element places the box.
    row: Option<project::DescriptionPlacement>,
    /// Where the box went, as check_project reports it; null without a row, or when the box is left out or goes on
    /// a back page.
    placed: Option<ops::descriptions::DescriptionPlaced>,
    notes: Vec<Note>,
}

/// The result of `list_descriptions`: one entry per course, and the lines `descriptions list` prints.
#[derive(Serialize)]
struct DescriptionsOut {
    courses: Vec<DescriptionCourseOut>,
    #[serde(skip_serializing_if = "is_zero")]
    more_courses: usize,
    /// How many notes were left out past [`MAX_NOTES`].
    #[serde(skip_serializing_if = "is_zero")]
    more: usize,
    messages: Vec<String>,
}

fn descriptions_out(
    texts: &Texts,
    mut lines: Vec<ops::descriptions::DescriptionLine>,
    max: usize,
) -> DescriptionsOut {
    let more_courses = cap(&mut lines, max);
    let mut budget = NoteBudget::new(MAX_NOTES);
    let messages = lines
        .iter()
        .map(|l| crate::commands::descriptions::description_line(texts, l))
        .collect();
    let courses = lines
        .into_iter()
        .map(|l| DescriptionCourseOut {
            notes: budget.describe(texts, &l.notes),
            course: l.course,
            base_course: l.base_course,
            part: l.part,
            row: l.row,
            placed: l.placed,
        })
        .collect();
    DescriptionsOut {
        courses,
        more_courses,
        more: budget.cut,
        messages,
    }
}

/// The arguments of `assign_mask`.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct AssignIn {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// The course of the course file, or a part of it, such as "Mittel-2".
    course: String,
    /// The mask variant: a `[[masks]]` id or `whiteout-<n>`. Left out or null: the course or part prints without one.
    mask: Option<String>,
    /// The layout the course prints on. Left out: the layout it prints on now.
    layout: Option<String>,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// The arguments of `set_variations`.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct VariationsIn {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// A course with forks or loops of the course file, by its name (not a variation such as "Gabel A"
    /// and not a part such as "Gabel A-2").
    course: String,
    /// The variation codes that print, such as "A" or "CAB", in this order; upper and lower case count. They
    /// replace the codes the course's row has. Left out or empty: the row chooses none.
    #[serde(default)]
    codes: Vec<String>,
    /// The layout the course prints on. Left out: the layout it prints on now.
    layout: Option<String>,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// The arguments of `export_project`, as the CLI's `export`.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct ExportIn {
    /// Absolute path of freemapper-print.toml or of the folder that holds it.
    project: String,
    /// Absolute path of the folder for the PDFs. It must exist.
    out_dir: String,
    /// Only these courses, by name; the name of a course in parts gives all parts, "Mittel-2" one of them. Default:
    /// every course of the course file.
    #[serde(default)]
    courses: Vec<String>,
    /// These layouts by id, printed without courses. Does not go with courses or single_file.
    #[serde(default)]
    layouts: Vec<String>,
    /// All courses as the pages of one PDF.
    #[serde(default)]
    single_file: bool,
    /// Training view for this export only, as for set_layout's view; the words combine. It comes on top of the
    /// view a layout carries.
    #[serde(default)]
    views: Vec<String>,
    /// Codes of the variations of the one course in courses that are exported, such as "A" or "CAB". Only
    /// with exactly one course that has forks or loops; they replace the codes of the project file.
    #[serde(default)]
    variants: Vec<String>,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// A result of a write tool, with what the CLI says after the same command.
#[derive(Serialize)]
struct Written<'a, T: Serialize> {
    #[serde(flatten)]
    result: &'a T,
    messages: Vec<String>,
}

/// The result of `update_project`: the lists of `UpdateResult`, each cut to [`MAX_ENTRIES`] with a `more_*` count
/// of the rest.
#[derive(Serialize)]
struct UpdateOut<'a> {
    path: &'a Path,
    layouts_added: Vec<ops::init::InitLayout>,
    #[serde(skip_serializing_if = "is_zero")]
    more_layouts_added: usize,
    /// The first [`MAX_ENTRIES`] course names over all of `layouts_added` are kept.
    #[serde(skip_serializing_if = "is_zero")]
    more_courses: usize,
    assignments_added: Vec<ops::init::AssignmentAdded>,
    #[serde(skip_serializing_if = "is_zero")]
    more_assignments_added: usize,
    present: usize,
    stale: Vec<ops::init::StaleEntry>,
    #[serde(skip_serializing_if = "is_zero")]
    more_stale: usize,
    sources_added: &'a Option<PathBuf>,
    written: bool,
    messages: Vec<String>,
    #[serde(skip_serializing_if = "is_zero")]
    more_messages: usize,
}

/// The result of `init_project`.
#[derive(Serialize)]
struct InitOut<'a> {
    path: &'a Path,
    kind: MapKind,
    kind_source: ops::init::KindSource,
    map_scale: u32,
    /// The layouts, with the first [`MAX_ENTRIES`] course names over all of them.
    layouts: Vec<ops::init::InitLayout>,
    /// How many course names were left out of `layouts` past [`MAX_ENTRIES`].
    #[serde(skip_serializing_if = "is_zero")]
    more_courses: usize,
    assignments: usize,
    course_file: &'a Option<ops::init::InitCourses>,
    contour_interval_m: Option<f64>,
    /// Without a course file, when the layout does not fit: what check_project says about its sheet.
    #[serde(skip_serializing_if = "Option::is_none")]
    check: Option<SheetOut>,
    messages: Vec<String>,
}

/// The result of `list_courses`.
#[derive(Serialize)]
struct CoursesOut {
    courses_file: Option<PathBuf>,
    /// The first [`MAX_ENTRIES`] courses.
    courses: Vec<ops::project::CourseInfo>,
    /// How many courses were left out past [`MAX_ENTRIES`].
    #[serde(skip_serializing_if = "is_zero")]
    more_courses: usize,
    /// The courses with forks or loops, up to [`MAX_ENTRIES`]: `course`, `count`, `first_codes`, `chosen`.
    variation_courses: Vec<freemapper_print::variations::CourseVariations>,
    /// How many courses with forks or loops were left out past [`MAX_ENTRIES`].
    #[serde(skip_serializing_if = "is_zero")]
    more_variation_courses: usize,
}

/// The result of `project_info`: the project with at most [`MAX_ENTRIES`] courses, mask variants and assignments.
#[derive(Serialize)]
struct InfoOut {
    #[serde(flatten)]
    info: ops::project::ProjectInfo,
    #[serde(skip_serializing_if = "is_zero")]
    more_courses: usize,
    #[serde(skip_serializing_if = "is_zero")]
    more_variation_courses: usize,
    #[serde(skip_serializing_if = "is_zero")]
    more_masks: usize,
    #[serde(skip_serializing_if = "is_zero")]
    more_assignments: usize,
}

/// Cuts `items` to `max` entries; returns how many it cut.
fn cap<T>(items: &mut Vec<T>, max: usize) -> usize {
    let cut = items.len().saturating_sub(max);
    items.truncate(max);
    cut
}

fn info_out(mut info: ops::project::ProjectInfo, max: usize) -> InfoOut {
    InfoOut {
        more_courses: cap(&mut info.courses, max),
        more_variation_courses: cap(&mut info.variation_courses, max),
        more_masks: cap(&mut info.masks, max),
        more_assignments: cap(&mut info.assignments, max),
        info,
    }
}

fn courses_out(info: ops::project::ProjectInfo, max: usize) -> CoursesOut {
    let (mut courses, mut variation_courses) = (info.courses, info.variation_courses);
    CoursesOut {
        courses_file: info.courses_file,
        more_courses: cap(&mut courses, max),
        courses,
        more_variation_courses: cap(&mut variation_courses, max),
        variation_courses,
    }
}

/// The layouts of `init`, with the first `max` course names over all of them, and how many were left out.
fn init_layouts(
    layouts: &[ops::init::InitLayout],
    max: usize,
) -> (Vec<ops::init::InitLayout>, usize) {
    let mut budget = NoteBudget::new(max);
    let layouts = layouts
        .iter()
        .map(|l| ops::init::InitLayout {
            courses: budget.take(l.courses.clone()),
            ..l.clone()
        })
        .collect();
    (layouts, budget.cut)
}

/// A path from the agent: absolute, not empty, without NUL. Relative paths are refused because the server
/// does not know the agent's working folder (ADR 0004).
fn absolute_path(texts: &Texts, path: &str) -> Result<PathBuf, McpError> {
    if path.is_empty() {
        return Err(McpError::invalid_params(
            texts.plain("mcp-error-empty-path"),
            None,
        ));
    }
    if path.contains('\0') {
        return Err(McpError::invalid_params(
            texts.get(
                "mcp-error-nul-path",
                Some(&args!("path" => printable(path))),
            ),
            None,
        ));
    }
    let resolved = PathBuf::from(path);
    if !resolved.is_absolute() {
        return Err(McpError::invalid_params(
            texts.get(
                "mcp-error-relative-path",
                Some(&args!("path" => printable(path))),
            ),
            None,
        ));
    }
    Ok(resolved)
}

/// A tool result with one text block.
fn text(text: impl Into<String>) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
}

/// A tool error the agent can relay to the user.
fn failure(message: impl Into<String>) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::error(vec![ContentBlock::text(message)]))
}

/// An op error in words, with its causes, as the CLI prints it after "Error:".
fn op_message(texts: &Texts, err: ops::OpError) -> String {
    printable(&format!("{:#}", op_error(texts, err)))
}

/// Compact JSON of a result.
fn json(texts: &Texts, value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(value)
        .map_err(|e| texts.get("mcp-error-internal", Some(&args!("error" => e.to_string()))))
}

/// The arguments of `check_update`.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct CheckUpdateArgs {
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// The arguments of `install_update`.
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct InstallUpdateArgs {
    /// true once the person agreed to install the newer version; without it nothing is installed.
    #[serde(default)]
    confirm: bool,
    /// Language of the messages: "de" or "en". Default: the language the server started with.
    lang: Option<String>,
}

/// The result of `check_update`.
#[derive(Serialize)]
struct CheckUpdateOut {
    current: String,
    /// The newer release; `None` when this one is current.
    available: Option<AvailableOut>,
    message: String,
}

#[derive(Serialize)]
struct AvailableOut {
    version: String,
    /// The release date; `None` for a release that needs a manual install.
    released: Option<String>,
    notes: String,
    size_bytes: Option<u64>,
    /// The self-update cannot install this release; the person does it by hand.
    manual: bool,
}

/// The result of `install_update`.
#[derive(Serialize)]
struct InstallUpdateOut {
    from: String,
    /// The version now installed; `None` when this one was current already.
    installed: Option<String>,
    notes: Option<String>,
    message: String,
}

/// The result of an update tool in a build that cannot update itself.
#[derive(Serialize)]
struct MessageOut {
    message: String,
}

/// The note about a newer version for the person (spec 3.7): the daily check sets it, and one tool result of the
/// server process carries it.
#[derive(Default)]
enum UpdateNote {
    /// The check has not found a newer version (yet).
    #[default]
    Unknown,
    Known(String),
    /// An update tool runs; no result carries the note meanwhile, also not during a long install. What the check
    /// finds waits here.
    Held(Option<String>),
    /// A tool result carried it, or an update tool gave the news itself.
    Given,
}

impl UpdateNote {
    fn know(&mut self, note: String) {
        match self {
            UpdateNote::Unknown => *self = UpdateNote::Known(note),
            UpdateNote::Held(held @ None) => *held = Some(note),
            _ => {}
        }
    }

    /// The note, the first time it is asked for after it became known.
    fn take(&mut self) -> Option<String> {
        if !matches!(self, UpdateNote::Known(_)) {
            return None;
        }
        match std::mem::replace(self, UpdateNote::Given) {
            UpdateNote::Known(note) => Some(note),
            _ => None,
        }
    }

    /// An update tool starts.
    fn hold(&mut self) {
        match self {
            UpdateNote::Unknown => *self = UpdateNote::Held(None),
            UpdateNote::Known(note) => {
                let note = std::mem::take(note);
                *self = UpdateNote::Held(Some(note));
            }
            UpdateNote::Held(_) | UpdateNote::Given => {}
        }
    }

    /// An update tool ended. Its answer gave the news, unless it failed: then the state is the one before the
    /// tool, plus what the check found meanwhile.
    fn release(&mut self, failed: bool) {
        if !failed {
            *self = UpdateNote::Given;
        } else if let UpdateNote::Held(held) = self {
            let held = held.take();
            *self = held.map_or(UpdateNote::Unknown, UpdateNote::Known);
        }
    }
}

#[derive(Clone)]
pub struct PrintServer {
    tool_router: ToolRouter<Self>,
    /// The language of the messages when a call names none.
    lang: Lang,
    /// Held by every tool that writes, from before it reads the project until it has written.
    writes: Arc<tokio::sync::Mutex<()>>,
    /// The note about a newer version, set by the daily check and given with one tool result.
    update_note: Arc<Mutex<UpdateNote>>,
}

impl PrintServer {
    fn update_note(&self) -> std::sync::MutexGuard<'_, UpdateNote> {
        self.update_note.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The texts for a call: its `lang`, else the server's.
    fn texts(&self, lang: Option<&str>) -> Result<Texts, String> {
        let Some(given) = lang else {
            return Ok(Texts::for_agent(&self.lang));
        };
        detect_lang(Some(given), &|_| None)
            .map(|lang| Texts::for_agent(&lang))
            .map_err(|unknown| {
                let available: Vec<String> = unknown.available.iter().map(Lang::code).collect();
                Texts::for_agent(&self.lang).get(
                    "error-unknown-lang",
                    Some(&args!(
                        "lang" => printable(&unknown.given),
                        "available" => available.join(", "),
                    )),
                )
            })
    }

    /// The texts of a call and its project path, checked; a tool error when either is unusable.
    fn prepare(
        &self,
        lang: Option<&str>,
        project: &str,
    ) -> Result<(Texts, PathBuf), CallToolResult> {
        let texts = self
            .texts(lang)
            .map_err(|message| CallToolResult::error(vec![ContentBlock::text(message)]))?;
        let path = absolute_path(&texts, project)
            .map_err(|e| CallToolResult::error(vec![ContentBlock::text(e.message)]))?;
        Ok((texts, path))
    }

    /// Checks the arguments, then runs `op` off the async runtime: the ops read files and draw sheets.
    async fn run(
        &self,
        args: ProjectArgs,
        op: impl FnOnce(&Texts, &Path) -> Result<String, String> + Send + 'static,
    ) -> Result<CallToolResult, McpError> {
        let (texts, path) = match self.prepare(args.lang.as_deref(), &args.project) {
            Ok(prepared) => prepared,
            Err(refused) => return Ok(refused),
        };
        blocking(texts, move |texts| {
            #[cfg(test)]
            panic_for_test(&path);
            op(texts, &path)
        })
        .await
    }

    /// [`Self::run`] for a tool that changes the project file: under the write lock, and refused when the project
    /// file is a link.
    async fn write(
        &self,
        context: &RequestContext<RoleServer>,
        lang: Option<&str>,
        project: &str,
        op: impl FnOnce(&Texts, &Path) -> Result<String, String> + Send + 'static,
    ) -> Result<CallToolResult, McpError> {
        let (texts, path) = match self.prepare(lang, project) {
            Ok(prepared) => prepared,
            Err(refused) => return Ok(refused),
        };
        self.with_project_lock(texts, context, move |texts| {
            #[cfg(test)]
            panic_for_test(&path);
            refuse_link(texts, &path)?;
            op(texts, &path)
        })
        .await
    }

    /// Runs `op` off the async runtime while it holds the write lock. The lock goes with the work, so a call the
    /// client gives up on still keeps the next write waiting until its own write is done. A call the client
    /// cancelled while it waited for the lock does nothing: `op` does not run.
    async fn with_project_lock(
        &self,
        texts: Texts,
        context: &RequestContext<RoleServer>,
        op: impl FnOnce(&Texts) -> Result<String, String> + Send + 'static,
    ) -> Result<CallToolResult, McpError> {
        let cancelled = context.ct.clone();
        let guard = self.writes.clone().lock_owned().await;
        blocking(texts, move |texts| {
            let _guard = guard;
            if cancelled.is_cancelled() {
                return Err(texts.plain("mcp-error-cancelled"));
            }
            op(texts)
        })
        .await
    }
}

/// Runs `op` on a thread for blocking work. A panic in `op` comes back as a tool error, and the server keeps
/// serving.
async fn blocking(
    texts: Texts,
    op: impl FnOnce(&Texts) -> Result<String, String> + Send + 'static,
) -> Result<CallToolResult, McpError> {
    let lang = texts.lang().clone();
    match tokio::task::spawn_blocking(move || op(&texts)).await {
        Ok(Ok(json)) => text(json),
        Ok(Err(message)) => failure(message),
        Err(e) => failure(Texts::for_agent(&lang).get(
            "mcp-error-internal",
            Some(&args!("error" => printable(&panic_text(e)))),
        )),
    }
}

/// Refuses a project file that is a link: the CLI replaces such a link with a regular file (ADR 0041), which an
/// agent would not notice, so the server changes nothing. A folder that is a link is followed.
fn refuse_link(texts: &Texts, path: &Path) -> Result<(), String> {
    let file = ops::project_file(path);
    if std::fs::symlink_metadata(&file).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(texts.get(
            "mcp-error-project-link",
            Some(&args!("path" => file.display().to_string())),
        ));
    }
    Ok(())
}

/// `message`, the error of an export, with the PDFs it wrote before: they stay, so the agent learns of them. The
/// first [`MAX_ENTRIES`] are named.
fn written_before(texts: &Texts, message: String, written: &[PathBuf]) -> String {
    if written.is_empty() {
        return message;
    }
    let mut files: Vec<String> = written
        .iter()
        .take(MAX_ENTRIES)
        .map(|p| printable(&p.display().to_string()))
        .collect();
    if written.len() > MAX_ENTRIES {
        files.push("…".into());
    }
    texts.get(
        "mcp-error-export-written",
        Some(&args!(
            "error" => message,
            "count" => written.len(),
            "files" => files.join(", "),
        )),
    )
}

/// An agent's path as one checked by [`absolute_path`], with the error in words.
pub(crate) fn agent_path(texts: &Texts, path: &str) -> Result<PathBuf, String> {
    absolute_path(texts, path).map_err(|e| e.message.to_string())
}

/// Test seam: a read or write tool on a project path named `panic-for-test` panics in its op, so the tests can
/// see what a panic does.
#[cfg(test)]
fn panic_for_test(path: &Path) {
    if path.ends_with("panic-for-test") {
        panic!("a panic for the test");
    }
}

/// What a failed blocking task says: the panic message if there is one.
fn panic_text(err: tokio::task::JoinError) -> String {
    if !err.is_panic() {
        return err.to_string();
    }
    let panic = err.into_panic();
    panic
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_default()
}

#[tool_router]
impl PrintServer {
    pub fn new(lang: Lang) -> Self {
        let server = Self {
            tool_router: Self::tool_router(),
            lang,
            writes: Arc::default(),
            update_note: Arc::default(),
        };
        server.start_update_check();
        server
    }

    /// Starts the daily check (spec 3.7); what it finds waits for the next tool result. It prints nothing, because
    /// stdout is the protocol, and it never installs, whatever the mode (ADR 0060, P5).
    fn start_update_check(&self) {
        let note = Arc::clone(&self.update_note);
        check_for_server(
            &CheckContext::of_process(),
            Texts::for_agent(&self.lang),
            move |text| note.lock().unwrap_or_else(|e| e.into_inner()).know(text),
        );
    }

    #[tool(
        description = "What a project holds: title, map kind and scale, the map and course file it \
                       reads, the layouts with their elements, the courses with the layout and masks \
                       each prints with, the mask variants and the assignments. A course with forks or \
                       loops is not in courses under its own name; each of its printed variations is, \
                       named like \"Gabel A\". variation_courses lists the courses with forks or loops \
                       with course, count, count_saturated, first_codes and chosen (the codes that \
                       print). A course that prints in parts is in courses as its parts, named like \
                       \"Mittel-2\", each with base_course (the course whose rows apply) and part. At most \
                       200 entries of each list come back; more_courses, more_variation_courses, \
                       more_masks and more_assignments count the rest."
    )]
    async fn project_info(
        &self,
        Parameters(args): Parameters<ProjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.run(args, |texts, path| {
            let info = ops::project::info(&ops::project::InfoArgs {
                project: path.to_path_buf(),
            })
            .map_err(|e| op_message(texts, e))?;
            json(texts, &info_out(info, MAX_ENTRIES))
        })
        .await
    }

    #[tool(
        description = "Draw every sheet of a project in memory, as the check command does, and \
                       return the notes of each sheet. With a course file there is one sheet per \
                       course, or per part for a course with map exchanges or map flips, then one per \
                       layout without a course. The sheet of a part has base_course (the course whose \
                       rows apply) and part. Each note has kind, severity \
                       (info, warning or error), course and message. needs_attention is true when a \
                       note is more than info or a sheet could not be drawn, on any sheet. At most \
                       200 sheets and 200 notes come back; more_sheets and more count the rest, and \
                       more_sheets_needing_attention counts the sheets left out that need attention. \
                       variations lists the courses with forks or loops: course, count \
                       (count_saturated is true when there are too many to count), first_codes and \
                       chosen (the codes that print); more_variations counts those left out. A course \
                       with forks or loops prints only the variations chosen for it, and \
                       set_variations chooses them. For an OCAD map (.ocd) map_file lists the notes of \
                       the import (what was left out, by code such as ocd_symbol_unmapped); a \
                       warning there sets needs_attention."
    )]
    async fn check_project(
        &self,
        Parameters(args): Parameters<ProjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.run(args, |texts, path| {
            let result = ops::check::check(&ops::check::CheckArgs {
                project: path.to_path_buf(),
            })
            .map_err(|e| op_message(texts, e))?;
            json(texts, &check_out(texts, &result, MAX_ENTRIES, MAX_NOTES))
        })
        .await
    }

    #[tool(
        description = "The courses of the project's course file that print, in file order, each \
                       with its number of controls, the layout it prints on and the masks its sheet \
                       applies. The list is empty when the project has no course file. A course with \
                       forks or loops is not in it under its own name; each of its printed variations \
                       is, named like \"Gabel A\". A course that prints in parts is in it as its parts, \
                       named like \"Mittel-2\", each with base_course (the course whose rows apply), part \
                       and the number of controls on its own sheet. variation_courses lists the courses with forks or \
                       loops with course, count, first_codes (at most ten) and chosen, the codes that \
                       print; none chosen means the course does not print. At most 200 entries of each \
                       list come back; more_courses and more_variation_courses count the rest."
    )]
    async fn list_courses(
        &self,
        Parameters(args): Parameters<ProjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.run(args, |texts, path| {
            let info = ops::project::info(&ops::project::InfoArgs {
                project: path.to_path_buf(),
            })
            .map_err(|e| op_message(texts, e))?;
            json(texts, &courses_out(info, MAX_ENTRIES))
        })
        .await
    }

    #[tool(
        description = "Write a new project file freemapper-print.toml for a map into a folder, as the \
                       init command does. With a course file there is one layout per print scale and \
                       an assignment per course. The tool refuses a folder that holds a project \
                       file already. Returns the layouts written, where the map kind came from, and the \
                       messages of init. The layouts name at most 200 courses in all; more_courses \
                       counts the rest. map is an .omap or an OCAD file (.ocd, OCAD 12 or later)."
    )]
    async fn init_project(
        &self,
        Parameters(args): Parameters<InitIn>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let (texts, folder) = match self.prepare(args.lang.as_deref(), &args.folder) {
            Ok(prepared) => prepared,
            Err(refused) => return Ok(refused),
        };
        let map = match agent_path(&texts, &args.map) {
            Ok(map) => map,
            Err(message) => return failure(message),
        };
        let courses = match args.courses.as_deref().map(|c| agent_path(&texts, c)) {
            Some(Err(message)) => return failure(message),
            Some(Ok(path)) => Some(path),
            None => None,
        };
        let (title, kind) = (args.title, args.kind.map(MapKind::from));
        self.with_project_lock(texts, &context, move |texts| {
            let mut messages = Vec::new();
            let result = ops::init::init(
                &ops::init::InitArgs {
                    folder,
                    map,
                    title,
                    kind,
                    courses,
                    sheet_lang: crate::words::sheet_lang(texts),
                },
                &|kind, contour, from_sidecar| {
                    crate::commands::init::init_comments(texts, kind, contour, from_sidecar)
                },
                &mut |progress| {
                    // Progress while the layouts are fitted is for a terminal.
                    if !matches!(progress, ops::init::InitProgress::Fitting { .. }) {
                        messages.push(crate::commands::init::init_progress_line(texts, &progress));
                    }
                },
            )
            .map_err(|e| op_message(texts, e))?;
            messages.extend(crate::commands::init::init_written_lines(texts, &result));
            let mut budget = NoteBudget::new(MAX_NOTES);
            let (layouts, more_courses) = init_layouts(&result.layouts, MAX_ENTRIES);
            json(
                texts,
                &InitOut {
                    path: &result.path,
                    kind: result.kind,
                    kind_source: result.kind_source,
                    map_scale: result.map_scale,
                    layouts,
                    more_courses,
                    assignments: result.assignments,
                    course_file: &result.course_file,
                    contour_interval_m: result.contour_interval_m,
                    check: result
                        .check
                        .as_ref()
                        .map(|c| sheet_out(texts, &mut budget, c)),
                    messages,
                },
            )
        })
        .await
    }

    #[tool(
        description = "Add a mask variant with round windows around the controls of a course, as \
                       masks window does: on the sheet the map shows only inside the windows. The \
                       windows keep a gap between them, and windows too close for it get a smaller \
                       radius. With assign the course or part prints with the new mask; a part gets an \
                       assignment row of its own. Returns the mask id, \
                       the stops with a window, the windows made smaller and the messages of the \
                       command."
    )]
    async fn masks_window(
        &self,
        Parameters(args): Parameters<WindowIn>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let WindowIn {
            project,
            course,
            controls,
            radius,
            radius_for,
            gap,
            no_start,
            no_finish,
            id,
            assign,
            lang,
        } = args;
        self.write(&context, lang.as_deref(), &project, move |texts, path| {
            let result = ops::masks::window(
                &ops::masks::WindowArgs {
                    project: path.to_path_buf(),
                    course: course.into(),
                    controls,
                    radius_mm: radius,
                    radius_for,
                    gap_mm: gap,
                    no_start,
                    no_finish,
                    id,
                    assign,
                },
                &|r| crate::commands::masks::window_comment(texts, r),
            )
            .map_err(|e| op_message(texts, e))?;
            let messages = crate::commands::masks::window_written_lines(texts, &result);
            json(
                texts,
                &Written {
                    result: &result,
                    messages,
                },
            )
        })
        .await
    }

    #[tool(
        description = "Add a mask variant with a corridor along a line, as masks corridor does: on the \
                       sheet the map shows only inside the corridor. The width is mm on paper, so it \
                       needs a print scale: course names the course or part whose layout gives it. With \
                       assign that course or part prints with the new mask. Returns the mask id and the \
                       messages of the command."
    )]
    async fn masks_corridor(
        &self,
        Parameters(args): Parameters<CorridorIn>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let CorridorIn {
            project,
            points,
            width,
            id,
            assign,
            course,
            lang,
        } = args;
        self.write(&context, lang.as_deref(), &project, move |texts, path| {
            if assign && course.is_none() {
                return Err(texts.plain("mcp-error-corridor-assign"));
            }
            let result = ops::masks::corridor(
                &ops::masks::CorridorArgs {
                    project: path.to_path_buf(),
                    points,
                    width_mm: width,
                    id,
                    assign,
                    course: course.map(Into::into),
                },
                &|r| crate::commands::masks::corridor_comment(texts, r),
            )
            .map_err(|e| op_message(texts, e))?;
            let messages = crate::commands::masks::corridor_written_lines(texts, &result);
            json(
                texts,
                &Written {
                    result: &result,
                    messages,
                },
            )
        })
        .await
    }

    #[tool(
        description = "Fix where the number of a control is printed, as numbers accept does. Without \
                       direction and gap it takes the free position that check_project proposes for \
                       the number. scope sheet changes the course or part, with its other variations and \
                       other courses of the same name, layout_wide every course on its layout. Returns \
                       the correction written and the message of the command."
    )]
    async fn numbers_accept(
        &self,
        Parameters(args): Parameters<AcceptIn>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let AcceptIn {
            project,
            course,
            control,
            scope,
            direction,
            gap,
            lang,
        } = args;
        self.write(&context, lang.as_deref(), &project, move |texts, path| {
            let position = match (direction, gap) {
                (Some(d), Some(g)) => Some((d, g)),
                (None, None) => None,
                _ => return Err(texts.plain("mcp-error-numbers-position")),
            };
            let result = ops::numbers::accept(&ops::numbers::AcceptArgs {
                project: path.to_path_buf(),
                course: course.into(),
                control,
                scope: match scope {
                    ScopeIn::Sheet => ops::numbers::AcceptScope::Sheet,
                    ScopeIn::LayoutWide => ops::numbers::AcceptScope::Layout,
                },
                position,
            })
            .map_err(|e| op_message(texts, e))?;
            let messages = vec![crate::commands::descriptions::numbers_accepted_line(
                texts, &result,
            )];
            json(
                texts,
                &Written {
                    result: &result,
                    messages,
                },
            )
        })
        .await
    }

    #[tool(
        description = "Add a layout to the project file, or change the layout with this id. A key left \
                       out keeps its value, or takes the default for a new layout. The elements of the \
                       layout stay as they are; view sets a training view that leaves symbols out; set_element changes them. Returns the layout as the \
                       file now reads, and change: added, changed or unchanged."
    )]
    async fn set_layout(
        &self,
        Parameters(args): Parameters<LayoutIn>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let LayoutIn {
            project,
            id,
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
            lang,
        } = args;
        self.write(&context, lang.as_deref(), &project, move |texts, path| {
            let result = ops::edit::set_layout(&ops::edit::LayoutArgs {
                project: path.to_path_buf(),
                id,
                paper: paper.map(Paper::from),
                page_mm,
                orientation: orientation.map(Orientation::from),
                print_scale,
                centre_map_mm,
                margin_mm,
                border_mm,
                crop,
                north_lines: north_lines.map(NorthLines::from),
                score_points: score_points.map(ScorePoints::from),
                hide_parts,
                view,
                hide_shared,
            })
            .map_err(|e| op_message(texts, e))?;
            json(texts, &result)
        })
        .await
    }

    #[tool(
        description = "Add a layout for each paper frame freemapper keeps for the map \
                       (templates/paper-frame.omap next to the map), as the frames command does. A \
                       layout takes the paper, orientation and centre of its frame and prints at the \
                       map scale. A frame that a layout prints already adds nothing; no layout is \
                       changed or replaced. With dry_run nothing is written. Returns found, skipped, \
                       the layouts added (or, with dry_run, that would be), and present."
    )]
    async fn add_frame_layouts(
        &self,
        Parameters(args): Parameters<FramesIn>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let FramesIn {
            project,
            dry_run,
            lang,
        } = args;
        self.write(&context, lang.as_deref(), &project, move |texts, path| {
            let result = ops::frames::frames(&ops::frames::FramesArgs {
                project: path.to_path_buf(),
                dry_run: dry_run.unwrap_or(false),
            })
            .map_err(|e| op_message(texts, e))?;
            json(texts, &result)
        })
        .await
    }

    #[tool(
        description = "Take new print scales and new courses of the course file into an existing \
                       project, as init --update does. A print scale that no course layout (a layout with \
                       crop) has gets one, and each course without an assignment is assigned. A course \
                       that is assigned already stays, also when its scale changed. Layouts, assignments, masks and \
                       corrections that exist are never changed or removed; entries that no longer fit \
                       the course file come back in stale as information. Give courses when the project \
                       has no course file yet. With dry_run nothing is written. Returns layouts_added, \
                       assignments_added (course and layout), present (courses assigned already), \
                       stale, sources_added (the course file entered under [sources], or null), \
                       written and the messages of init --update. At most 200 entries of each list \
                       come back; more_layouts_added, more_courses, more_assignments_added, \
                       more_stale and more_messages count the rest."
    )]
    async fn update_project(
        &self,
        Parameters(args): Parameters<UpdateIn>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let UpdateIn {
            project,
            courses,
            dry_run,
            lang,
        } = args;
        self.write(&context, lang.as_deref(), &project, move |texts, path| {
            let courses = match courses.as_deref().map(|c| agent_path(texts, c)) {
                Some(Err(message)) => return Err(message),
                Some(Ok(path)) => Some(path),
                None => None,
            };
            let dry_run = dry_run.unwrap_or(false);
            let mut messages = Vec::new();
            let result = ops::init::update(
                &ops::init::UpdateArgs {
                    project: path.to_path_buf(),
                    courses,
                    dry_run,
                    sheet_lang: crate::words::sheet_lang(texts),
                },
                &mut |progress| {
                    // As `init_project`: progress while the layouts are fitted is for a terminal.
                    if !matches!(progress, ops::init::InitProgress::Fitting { .. }) {
                        messages.push(crate::commands::init::init_progress_line(texts, &progress));
                    }
                },
            )
            .map_err(|e| op_message(texts, e))?;
            messages.extend(crate::commands::init::update_lines(texts, &result, dry_run));
            let (mut layouts_added, more_courses) =
                init_layouts(&result.layouts_added, MAX_ENTRIES);
            let more_layouts_added = cap(&mut layouts_added, MAX_ENTRIES);
            let mut assignments_added = result.assignments_added.clone();
            let more_assignments_added = cap(&mut assignments_added, MAX_ENTRIES);
            let mut stale = result.stale.clone();
            let more_stale = cap(&mut stale, MAX_ENTRIES);
            let more_messages = cap(&mut messages, MAX_ENTRIES);
            json(
                texts,
                &UpdateOut {
                    path: &result.path,
                    layouts_added,
                    more_layouts_added,
                    more_courses,
                    assignments_added,
                    more_assignments_added,
                    present: result.present,
                    stale,
                    more_stale,
                    sources_added: &result.sources_added,
                    written: result.written,
                    messages,
                    more_messages,
                },
            )
        })
        .await
    }

    #[tool(
        description = "Add a sheet element to a layout, or to the shared elements when layout is left \
                       out, or replace the element with the same id there. Which fields apply depends \
                       on kind: lines for title_block and text, size_pt for those and for credit_line \
                       and copyright_line, file and width_mm for logo, cell_mm, content and \
                       columns for control_descriptions. Returns the element and change: added, changed or \
                       unchanged."
    )]
    async fn set_element(
        &self,
        Parameters(args): Parameters<ElementIn>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let ElementIn {
            project,
            layout,
            id,
            kind,
            anchor,
            lines,
            size_pt,
            box_white,
            file,
            width_mm,
            cell_mm,
            content,
            columns,
            lang,
        } = args;
        self.write(&context, lang.as_deref(), &project, move |texts, path| {
            // The file names the logo relative to itself, as it names the map.
            let file = match file {
                Some(logo) => {
                    let logo = agent_path(texts, &logo)?;
                    let project_file = ops::project_file(path);
                    let dir = project_file.parent().unwrap_or(path);
                    let canonical = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
                    Some(project::relative_path(&canonical(dir), &canonical(&logo)))
                }
                None => None,
            };
            let result = ops::edit::set_element(&ops::edit::ElementArgs {
                project: path.to_path_buf(),
                layout,
                element: project::ElementSpec {
                    id,
                    kind: kind.into(),
                    anchor: project::Anchor {
                        to: match anchor.to {
                            AnchorTargetIn::Page => AnchorTarget::Page,
                            AnchorTargetIn::MapFrame => AnchorTarget::MapFrame,
                        },
                        corner: anchor.corner.into(),
                        offset_mm: anchor.offset_mm,
                    },
                    lines,
                    size_pt,
                    box_white,
                    file,
                    width_mm,
                    cell_mm,
                    content: content.map(|c| match c {
                        ContentIn::CourseFile => project::DescriptionContent::CourseFile,
                        ContentIn::Symbols => project::DescriptionContent::Symbols,
                        ContentIn::Text => project::DescriptionContent::Text,
                        ContentIn::SymbolsAndText => project::DescriptionContent::SymbolsAndText,
                    }),
                    columns,
                },
            })
            .map_err(|e| op_message(texts, e))?;
            json(texts, &result)
        })
        .await
    }

    #[tool(
        description = "Set where the control description of a course is printed, as descriptions set \
                       and descriptions accept do: the row of the course, or of the part, under \
                       [[description_placements]]. at is \"auto\" (the program searches a free spot; \
                       list_descriptions and check_project report it), an anchor {to, corner, \
                       offset_mm}, or the text CORNER[:X,Y][:page|:frame] that --at takes. fallback \
                       says what auto does when nothing is free: warn, omit or back. cell_mm is the \
                       cell size to start from, 4 to 10. columns, 1 to 4, spreads the rows. Keys left out keep their value. accept true \
                       pins the spot auto found as an anchor at the nearest page corner, with the cell \
                       size it used; it takes no other key and fails when there is no row, the row is \
                       fixed already, or auto found no spot. dry_run makes every check of the write \
                       and writes nothing. Returns the row, change (added, changed or unchanged) and \
                       the message of the command line."
    )]
    async fn set_description_placement(
        &self,
        Parameters(args): Parameters<DescriptionIn>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let DescriptionIn {
            project,
            course,
            at,
            fallback,
            cell_mm,
            columns,
            accept,
            dry_run,
            lang,
        } = args;
        self.write(&context, lang.as_deref(), &project, move |texts, path| {
            let result = if accept {
                if at.is_some() || fallback.is_some() || cell_mm.is_some() || columns.is_some() {
                    return Err(texts.plain("mcp-error-descriptions-accept-alone"));
                }
                ops::descriptions::accept(path, &course, dry_run)
            } else {
                let at = match at {
                    None => None,
                    // The same words as the CLI's --at, so both take the same positions.
                    Some(AtIn::Word(w)) => {
                        Some(ops::descriptions::parse_at(&w).ok_or_else(|| {
                            texts.get(
                                "error-descriptions-at",
                                Some(&args!("text" => printable(&w))),
                            )
                        })?)
                    }
                    Some(AtIn::Anchor(a)) => {
                        Some(ops::descriptions::AtSpec::Fixed(project::Anchor {
                            to: match a.to {
                                AnchorTargetIn::Page => AnchorTarget::Page,
                                AnchorTargetIn::MapFrame => AnchorTarget::MapFrame,
                            },
                            corner: a.corner.into(),
                            offset_mm: a.offset_mm,
                        }))
                    }
                };
                ops::descriptions::set(&ops::descriptions::DescriptionArgs {
                    project: path.to_path_buf(),
                    course: course.into(),
                    at,
                    fallback: fallback.map(|f| match f {
                        FallbackIn::Warn => project::DescriptionFallback::Warn,
                        FallbackIn::Omit => project::DescriptionFallback::Omit,
                        FallbackIn::Back => project::DescriptionFallback::Back,
                    }),
                    cell_mm,
                    columns,
                    dry_run,
                })
            }
            .map_err(|e| op_message(texts, e))?;
            let messages = vec![crate::commands::descriptions::description_set_line(
                texts, &result, accept,
            )];
            json(
                texts,
                &Written {
                    result: &result,
                    messages,
                },
            )
        })
        .await
    }

    #[tool(
        description = "Where the control description of each course went, as descriptions list \
                       shows it: per course its [[description_placements]] row (null when the \
                       layout's control_descriptions element places the box), the box it got \
                       (rect_mm from the top left of the page, cell_mm, auto, and fallback true \
                       when no spot was free and warn printed it anyway; null when the box is left \
                       out or goes on a back page) and the notes about it. messages holds the lines \
                       of descriptions list. course limits it to one course; the name of a course \
                       with forks or loops gives its printed variations, that of a course in parts its \
                       parts (with base_course and part), and a variation such as \
                       \"Gabel A\" works also when the project does not choose it. At most 200 \
                       courses come back; more_courses counts the rest."
    )]
    async fn list_descriptions(
        &self,
        Parameters(args): Parameters<DescriptionsListIn>,
    ) -> Result<CallToolResult, McpError> {
        let DescriptionsListIn {
            project,
            course,
            lang,
        } = args;
        self.run(ProjectArgs { project, lang }, move |texts, path| {
            let lines = ops::descriptions::list(path, course).map_err(|e| op_message(texts, e))?;
            json(texts, &descriptions_out(texts, lines, MAX_ENTRIES))
        })
        .await
    }

    #[tool(
        description = "Set the mask variant a course prints with: a [[masks]] entry of the project file \
                       or a white-out area of the course file (whiteout-<n>); project_info lists them. \
                       Without mask the course prints without one. The name of a part, such as \
                       \"Mittel-2\", sets the row of the part, and without mask that row gets \
                       no_mask = true, so the mask of the course does not apply to it. layout moves the \
                       course to another layout as well. Returns the assignment and change: added, \
                       changed or unchanged."
    )]
    async fn assign_mask(
        &self,
        Parameters(args): Parameters<AssignIn>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let AssignIn {
            project,
            course,
            mask,
            layout,
            lang,
        } = args;
        self.write(&context, lang.as_deref(), &project, move |texts, path| {
            let result = ops::edit::assign_mask(&ops::edit::AssignArgs {
                project: path.to_path_buf(),
                course: course.into(),
                mask,
                layout,
            })
            .map_err(|e| op_message(texts, e))?;
            json(texts, &result)
        })
        .await
    }

    #[tool(
        description = "Choose the variations of a course with forks or loops that print: writes variations = \
                       [codes] on the course's [[assignments]] row, which keeps its mask. codes replace the \
                       codes the row has; an empty list takes the choice back. Each code must be a variation \
                       of the course, and all parts of a chosen variation print; list_courses gives the \
                       count and the first codes, and upper and lower case count. A team table under \
                       [sources] assignments still adds its codes. layout moves the course to another layout \
                       as well. Returns the assignment and change: added, changed or unchanged."
    )]
    async fn set_variations(
        &self,
        Parameters(args): Parameters<VariationsIn>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let VariationsIn {
            project,
            course,
            codes,
            layout,
            lang,
        } = args;
        self.write(&context, lang.as_deref(), &project, move |texts, path| {
            let result = ops::edit::set_variations(&ops::edit::VariationsArgs {
                project: path.to_path_buf(),
                course,
                codes,
                layout,
            })
            .map_err(|e| op_message(texts, e))?;
            json(texts, &result)
        })
        .await
    }

    #[tool(
        description = "Write the PDFs of a project into out_dir, as the export command does. Without a \
                       course file it writes one PDF per layout, with one a PDF per course or part, named after \
                       it. single_file puts them on the pages of one PDF instead. layouts prints \
                       the named layouts without courses and does not go with courses, single_file or \
                       variants. The tool replaces a PDF of the same name in out_dir. courses also takes one \
                       variation of a course with forks or loops by its name, such as \"Gabel A\", or one \
                       part of a course, such as \"Mittel-2\". Parts that a map flip joins share one PDF: \
                       files has an entry per part with the same path, base_course, part and page (1 or 2). \
                       variants names variations by code, such as A or CAB: it needs exactly one entry in \
                       courses, and for this export its codes replace those of the project file and the team \
                       table. A course with forks or loops and no chosen variation is left out with a \
                       warning, and naming it in courses fails the call. views adds a training view for this \
                       export, as the layout's view key does (see set_layout). At most 200 files and 200 \
                       notes come back; more_files and more count the rest. When the client cancels the \
                       call, the export stops after the sheet it is drawing. For an OCAD map (.ocd) the \
                       notes of the import come first in notes."
    )]
    async fn export_project(
        &self,
        Parameters(args): Parameters<ExportIn>,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let ExportIn {
            project,
            out_dir,
            courses,
            layouts,
            single_file,
            views,
            variants,
            lang,
        } = args;
        let (texts, path) = match self.prepare(lang.as_deref(), &project) {
            Ok(prepared) => prepared,
            Err(refused) => return Ok(refused),
        };
        // The CLI's argument rule: layouts are exported as such, so they go alone.
        if !layouts.is_empty() && (!courses.is_empty() || single_file) {
            return failure(texts.plain("mcp-error-export-layouts"));
        }
        let out_dir = match agent_path(&texts, &out_dir) {
            Ok(dir) => dir,
            Err(message) => return failure(message),
        };
        if !out_dir.is_dir() {
            return failure(op_message(
                &texts,
                ops::OpError::OutDirMissing { path: out_dir },
            ));
        }
        // Set when the client cancels this call or the connection ends; the export stops after the sheet in hand.
        let cancelled = context.ct.clone();
        // The export reads the project, so it waits for a write in progress and keeps the next one waiting.
        self.with_project_lock(texts, &context, move |texts| {
            let stop = || {
                if cancelled.is_cancelled() {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            };
            // The PDFs per sheet written so far, for the error of a later sheet.
            let mut written: Vec<PathBuf> = Vec::new();
            let mut seen: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
            let result = ops::export::export(
                &ops::export::ExportArgs {
                    project: path,
                    layouts,
                    courses,
                    sheets: Vec::new(),
                    single_file,
                    out_dir: Some(out_dir),
                    views,
                    variants,
                },
                &mut |progress| {
                    if let ops::export::ExportProgress::Page { mode, page } = &progress
                        && *mode != ops::export::ExportMode::SingleFile
                        && seen.insert(page.path.clone())
                    {
                        written.push(page.path.clone());
                    }
                    stop()
                },
            );
            match result {
                Ok(result) => json(texts, &export_out(texts, &result, MAX_ENTRIES, MAX_NOTES)),
                // Its message counts the PDFs written before.
                Err(err @ ops::OpError::ExportStopped { .. }) => Err(op_message(texts, err)),
                Err(err) => Err(written_before(texts, op_message(texts, err), &written)),
            }
        })
        .await
    }

    #[tool(
        description = "Whether a newer freemapper-print release exists: its version, release date, release \
                       notes link and download size, or that this one is up to date. available is null \
                       when there is nothing newer; manual is true for a release this program cannot \
                       install by itself. Installs nothing."
    )]
    async fn check_update(
        &self,
        Parameters(args): Parameters<CheckUpdateArgs>,
    ) -> Result<CallToolResult, McpError> {
        let texts = match self.texts(args.lang.as_deref()) {
            Ok(texts) => texts,
            Err(message) => return failure(message),
        };
        if !release_build() {
            return source_build(&texts);
        }
        blocking(texts, |texts| {
            let report = check_for_mcp(texts)?;
            json(
                texts,
                &CheckUpdateOut {
                    current: report.current.to_string(),
                    available: report.available.map(|a| AvailableOut {
                        version: a.version.to_string(),
                        released: a.released,
                        notes: a.notes,
                        size_bytes: a.size_bytes,
                        manual: a.manual,
                    }),
                    message: report.message,
                },
            )
        })
        .await
    }

    #[tool(
        description = "Install the newest freemapper-print release over this program. Call it only after the \
                       person agreed, with confirm true; without it nothing is installed. A running server \
                       keeps the old version until the assistant restarts it. Returns from, installed (null \
                       when this version is the newest), notes and a message."
    )]
    async fn install_update(
        &self,
        Parameters(args): Parameters<InstallUpdateArgs>,
    ) -> Result<CallToolResult, McpError> {
        let texts = match self.texts(args.lang.as_deref()) {
            Ok(texts) => texts,
            Err(message) => return failure(message),
        };
        if !release_build() {
            return source_build(&texts);
        }
        if !args.confirm {
            return failure(texts.plain("update-mcp-needs-confirm"));
        }
        blocking(texts, |texts| {
            let report = install_for_mcp(texts)?;
            json(
                texts,
                &InstallUpdateOut {
                    from: crate::update::print_app().current.to_string(),
                    installed: report.installed.map(|v| v.to_string()),
                    notes: report.notes,
                    message: report.message,
                },
            )
        })
        .await
    }
}

/// What the update tools say in a build from source: how to update.
fn source_build(texts: &Texts) -> Result<CallToolResult, McpError> {
    let message = texts.plain("update-source-build");
    match json(texts, &MessageOut { message }) {
        Ok(json) => text(json),
        Err(message) => failure(message),
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for PrintServer {
    /// The router's call, plus the note about a newer version on the one result that carries it.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let update_tool = matches!(request.name.as_ref(), "check_update" | "install_update");
        if update_tool {
            self.update_note().hold();
        }
        let response = self
            .tool_router
            .call(ToolCallContext::new(self, request, context))
            .await;
        if update_tool {
            let failed = match &response {
                Ok(CallToolResponse::Complete(result)) => result.is_error == Some(true),
                Ok(_) => false,
                Err(_) => true,
            };
            self.update_note().release(failed);
        }
        let mut response = response?;
        if !update_tool
            && let CallToolResponse::Complete(result) = &mut response
            && let Some(note) = self.update_note().take()
        {
            result.content.push(ContentBlock::text(note));
        }
        Ok(response)
    }

    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(
                Implementation::new("freemapper-print", env!("CARGO_PKG_VERSION"))
                    .with_website_url(WEBSITE),
            )
            .with_instructions(INSTRUCTIONS)
    }
}

/// Serves MCP on `transport` until the client disconnects.
async fn serve<T, E, A>(lang: Lang, transport: T) -> anyhow::Result<()>
where
    T: rmcp::transport::IntoTransport<rmcp::RoleServer, E, A>,
    E: std::error::Error + Send + Sync + 'static,
{
    serve_with(PrintServer::new(lang), transport).await
}

/// [`serve`] with a server made by the caller.
async fn serve_with<T, E, A>(server: PrintServer, transport: T) -> anyhow::Result<()>
where
    T: rmcp::transport::IntoTransport<rmcp::RoleServer, E, A>,
    E: std::error::Error + Send + Sync + 'static,
{
    let service = server.serve(transport).await?;
    service.waiting().await?;
    Ok(())
}

/// `freemapper-print mcp`: serves on stdin and stdout until stdin closes.
pub fn run(texts: &Texts) -> anyhow::Result<u8> {
    let lang = texts.lang().clone();
    tokio::runtime::Runtime::new()?.block_on(serve(lang, rmcp::transport::stdio()))?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::{viktoriapark, viktoriapark_copy};
    use serde_json::{Value, json};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, ReadHalf, WriteHalf};

    #[test]
    fn the_update_note_is_given_once() {
        let mut note = UpdateNote::default();
        assert_eq!(note.take(), None);
        note.know("newer".into());
        assert_eq!(note.take(), Some("newer".into()));
        assert_eq!(note.take(), None);
        // Once given, a later check adds nothing.
        note.know("again".into());
        assert_eq!(note.take(), None);
    }

    #[test]
    fn an_update_tool_holds_the_note_and_gives_it_back_when_it_fails() {
        // Known before a failed update tool: known after it.
        let mut note = UpdateNote::Known("newer".into());
        note.hold();
        assert_eq!(note.take(), None);
        note.release(true);
        assert_eq!(note.take(), Some("newer".into()));
        // Unknown before, found while the tool ran, the tool failed: known now.
        let mut note = UpdateNote::default();
        note.hold();
        note.know("found".into());
        assert_eq!(note.take(), None);
        note.release(true);
        assert_eq!(note.take(), Some("found".into()));
        // Unknown before and after a failed tool: still waiting for the check.
        let mut note = UpdateNote::default();
        note.hold();
        note.release(true);
        note.know("later".into());
        assert_eq!(note.take(), Some("later".into()));
        // An update tool that answered gave the news: no note follows.
        let mut note = UpdateNote::Known("newer".into());
        note.hold();
        note.release(false);
        note.know("again".into());
        assert_eq!(note.take(), None);
    }

    /// An MCP client in the same process, over a pipe: the messages an agent sends, line by line.
    struct Client {
        lines: tokio::io::Lines<BufReader<ReadHalf<DuplexStream>>>,
        writer: WriteHalf<DuplexStream>,
        next_id: u64,
        /// The answer to `initialize`.
        info: Value,
    }

    impl Client {
        async fn start() -> Client {
            Client::start_with(PrintServer::new(Lang::english())).await
        }

        /// A client of `server`.
        async fn start_with(server: PrintServer) -> Client {
            let (ours, theirs) = tokio::io::duplex(1 << 16);
            tokio::spawn(serve_with(server, theirs));
            let (reader, writer) = tokio::io::split(ours);
            let mut client = Client {
                lines: BufReader::new(reader).lines(),
                writer,
                next_id: 1,
                info: Value::Null,
            };
            let info = client
                .request(
                    "initialize",
                    json!({
                        "protocolVersion": "2025-06-18",
                        "capabilities": {},
                        "clientInfo": { "name": "test", "version": "1" }
                    }),
                )
                .await;
            assert_eq!(
                info["result"]["serverInfo"]["name"], "freemapper-print",
                "{info}"
            );
            client.info = info;
            client
                .send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
                .await;
            client
        }

        async fn send(&mut self, message: Value) {
            let line = format!("{message}\n");
            self.writer.write_all(line.as_bytes()).await.unwrap();
            self.writer.flush().await.unwrap();
        }

        /// The whole answer to a request.
        async fn request(&mut self, method: &str, params: Value) -> Value {
            let id = self.next_id;
            self.next_id += 1;
            self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
                .await;
            loop {
                let line = self
                    .lines
                    .next_line()
                    .await
                    .unwrap()
                    .expect("server closed");
                let message: Value = serde_json::from_str(&line).unwrap();
                if message["id"] == id {
                    return message;
                }
            }
        }

        /// Calls a tool; returns whether it failed and the text of its first content block.
        async fn call(&mut self, tool: &str, arguments: Value) -> (bool, String) {
            let answer = self
                .request(
                    "tools/call",
                    json!({ "name": tool, "arguments": arguments }),
                )
                .await;
            outcome(&answer)
        }

        /// Calls a tool and returns its result as JSON; panics when the call fails.
        async fn ok(&mut self, tool: &str, arguments: Value) -> Value {
            let (error, text) = self.call(tool, arguments).await;
            assert!(!error, "{tool}: {text}");
            serde_json::from_str(&text).unwrap()
        }

        /// Calls a tool that must fail; returns its message.
        async fn refused(&mut self, tool: &str, arguments: Value) -> String {
            let (error, text) = self.call(tool, arguments).await;
            assert!(error, "{tool} should fail: {text}");
            text
        }

        /// Sends all `calls` before it reads an answer; returns the outcomes in the order of `calls`.
        async fn call_together(&mut self, calls: &[(&str, Value)]) -> Vec<(bool, String)> {
            let first = self.next_id;
            for (tool, arguments) in calls {
                let id = self.next_id;
                self.next_id += 1;
                self.send(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "method": "tools/call",
                    "params": { "name": tool, "arguments": arguments },
                }))
                .await;
            }
            let mut answers: Vec<Option<(bool, String)>> = vec![None; calls.len()];
            while answers.iter().any(Option::is_none) {
                let line = self
                    .lines
                    .next_line()
                    .await
                    .unwrap()
                    .expect("server closed");
                let message: Value = serde_json::from_str(&line).unwrap();
                if let Some(id) = message["id"].as_u64()
                    && id >= first
                    && ((id - first) as usize) < calls.len()
                {
                    answers[(id - first) as usize] = Some(outcome(&message));
                }
            }
            answers.into_iter().map(Option::unwrap).collect()
        }
    }

    /// Whether a tool call failed, and the text of its first content block.
    fn outcome(answer: &Value) -> (bool, String) {
        let result = &answer["result"];
        assert!(result.is_object(), "{answer}");
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        (result["isError"] == true, text)
    }

    /// The project file of a copied project, as text.
    fn file_text(dir: &tempfile::TempDir) -> String {
        std::fs::read_to_string(dir.path().join(project::FILE_NAME)).unwrap()
    }

    fn folder(dir: &tempfile::TempDir) -> String {
        dir.path().to_str().unwrap().to_string()
    }

    /// A copy of the Lübeck example with three courses on two layouts, without its number correction.
    fn luebeck_copy() -> tempfile::TempDir {
        let from = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/examples/luebeck-competition-courses"
        ));
        let dir = tempfile::tempdir().unwrap();
        for name in ["luebeck.omap", "freemapper.toml", "courses.ppen"] {
            std::fs::copy(from.join(name), dir.path().join(name)).unwrap();
        }
        let text = std::fs::read_to_string(from.join(project::FILE_NAME)).unwrap();
        let cut = text.find("[[numbers]]").unwrap();
        std::fs::write(dir.path().join(project::FILE_NAME), &text[..cut]).unwrap();
        dir
    }

    fn project() -> String {
        viktoriapark().to_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn lists_the_read_and_write_tools() {
        let mut client = Client::start().await;
        let answer = client.request("tools/list", json!({})).await;
        let tools = answer["result"]["tools"].as_array().unwrap();
        let mut names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        names.sort();
        assert_eq!(
            names,
            [
                "add_frame_layouts",
                "assign_mask",
                "check_project",
                "check_update",
                "export_project",
                "init_project",
                "install_update",
                "list_courses",
                "list_descriptions",
                "masks_corridor",
                "masks_window",
                "numbers_accept",
                "project_info",
                "set_description_placement",
                "set_element",
                "set_layout",
                "set_variations",
                "update_project",
            ]
        );
        let required = |name: &str| match name {
            "init_project" => json!(["folder", "map"]),
            "masks_window" | "assign_mask" | "set_variations" => json!(["project", "course"]),
            "masks_corridor" => json!(["project", "points"]),
            "numbers_accept" => json!(["project", "course", "control", "scope"]),
            "set_layout" => json!(["project", "id"]),
            "set_element" => json!(["project", "id", "kind", "anchor"]),
            "set_description_placement" => json!(["project", "course"]),
            "export_project" => json!(["project", "out_dir"]),
            "check_update" | "install_update" => json!([]),
            _ => json!(["project"]),
        };
        let export = tools.iter().find(|t| t["name"] == "export_project");
        let about = export.unwrap()["description"].as_str().unwrap();
        for says in [
            "with one a PDF per course or part, named after it",
            "Parts that a map flip joins share one PDF",
        ] {
            assert!(about.contains(says), "{about}");
        }
        // The defaults the schema names are the ones the library applies.
        let field = |tool: &str, name: &str| {
            let tool = tools.iter().find(|t| t["name"] == tool).unwrap();
            tool["inputSchema"]["properties"][name]["description"]
                .as_str()
                .unwrap()
                .to_string()
        };
        use freemapper_print::mask_build::{DEFAULT_GAP_MM, DEFAULT_RADIUS_MM, DEFAULT_WIDTH_MM};
        let radius = field("masks_window", "radius");
        assert!(
            radius.ends_with(&format!("Default: {DEFAULT_RADIUS_MM}.")),
            "{radius}"
        );
        let gap = field("masks_window", "gap");
        assert!(
            gap.ends_with(&format!("Default: {DEFAULT_GAP_MM}.")),
            "{gap}"
        );
        let width = field("masks_corridor", "width");
        assert!(
            width.ends_with(&format!("Default: {DEFAULT_WIDTH_MM}.")),
            "{width}"
        );
        for tool in tools {
            assert!(tool["description"].as_str().unwrap().len() > 40, "{tool}");
            let schema = &tool["inputSchema"];
            assert!(schema["properties"]["lang"].is_object(), "{tool}");
            let mut wanted: Vec<Value> = required(tool["name"].as_str().unwrap())
                .as_array()
                .unwrap()
                .clone();
            let mut found = schema["required"].as_array().cloned().unwrap_or_default();
            wanted.sort_by_key(|v| v.to_string());
            found.sort_by_key(|v| v.to_string());
            assert_eq!(found, wanted, "{tool}");
        }
        // The public home of the program goes with the server info.
        let info = &client.info["result"];
        assert_eq!(info["serverInfo"]["websiteUrl"], WEBSITE, "{info}");
        assert!(
            info["instructions"].as_str().unwrap().contains(WEBSITE),
            "{info}"
        );
        assert!(
            info["instructions"]
                .as_str()
                .unwrap()
                .contains("per part of a course with map exchanges"),
            "{info}"
        );
    }

    #[tokio::test]
    async fn project_info_describes_viktoriapark() {
        let mut client = Client::start().await;
        let (error, text) = client
            .call("project_info", json!({ "project": project() }))
            .await;
        assert!(!error, "{text}");
        assert!(!text.contains('\n'), "compact JSON: {text}");
        let info: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(info["title"], "Training Viktoriapark");
        assert_eq!(info["map_scale"], 4000);
        assert_eq!(info["courses"][0]["name"], "Training");
        assert_eq!(info["courses"][0]["controls"], 11);
        assert_eq!(info["courses"][0]["layout"], "a4-4000");
        assert_eq!(info["layouts"][0]["id"], "a4-4000");
        // The project file itself works as well as its folder.
        let file = viktoriapark().join("freemapper-print.toml");
        let (error, text) = client
            .call("project_info", json!({ "project": file }))
            .await;
        assert!(!error, "{text}");
    }

    #[tokio::test]
    async fn list_courses_names_the_course() {
        let mut client = Client::start().await;
        let (error, text) = client
            .call("list_courses", json!({ "project": project() }))
            .await;
        assert!(!error, "{text}");
        let list: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(list["courses_file"], "training.ppen");
        assert_eq!(
            list["courses"],
            json!([{ "name": "Training", "controls": 11, "layout": "a4-4000", "masks": [] }])
        );
    }

    #[tokio::test]
    async fn check_project_returns_notes_with_messages() {
        let mut client = Client::start().await;
        let (error, text) = client
            .call("check_project", json!({ "project": project() }))
            .await;
        assert!(!error, "{text}");
        let check: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(check["map_scale"], 4000);
        assert_eq!(check["needs_attention"], false);
        assert!(check.get("more").is_none(), "{check}");
        let course = &check["courses"][0];
        assert_eq!(course["outcome"], "drawn");
        assert_eq!(course["course"], "Training");
        assert_eq!(course["layout"], "a4-4000");
        let note = &course["notes"][0];
        let mut keys: Vec<&str> = note
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort();
        assert_eq!(keys, ["course", "kind", "message", "severity"]);
        assert_eq!(note["kind"], "map_cropped");
        assert_eq!(note["severity"], "info");
        assert_eq!(note["course"], "Training");
        assert!(!note["message"].as_str().unwrap().is_empty(), "{note}");
        assert_eq!(check["course_file"][0]["kind"], "fit_georef_skipped");
        assert_eq!(check["layouts"][0]["notes"][0]["course"], Value::Null);
        // The messages follow lang.
        let (_, en) = client
            .call(
                "check_project",
                json!({ "project": project(), "lang": "en" }),
            )
            .await;
        let (_, de) = client
            .call(
                "check_project",
                json!({ "project": project(), "lang": "de" }),
            )
            .await;
        let message = |text: &str| {
            serde_json::from_str::<Value>(text).unwrap()["courses"][0]["notes"][0]["message"]
                .as_str()
                .unwrap()
                .to_string()
        };
        assert_ne!(message(&en), message(&de));
    }

    #[tokio::test]
    async fn relative_and_unusable_paths_are_refused() {
        let mut client = Client::start().await;
        for tool in ["project_info", "check_project", "list_courses"] {
            let (error, text) = client
                .call(
                    tool,
                    json!({ "project": "tests/fixtures/examples/berlin-viktoriapark-training" }),
                )
                .await;
            assert!(error, "{tool}");
            assert!(
                text.contains("relative")
                    && text.contains("absolute")
                    && text.contains("working folder"),
                "{text}"
            );
        }
        let (error, text) = client.call("project_info", json!({ "project": "" })).await;
        assert!(error && text.contains("empty"), "{text}");
        let (error, text) = client
            .call("project_info", json!({ "project": "/tmp/a\u{0}b" }))
            .await;
        assert!(error && text.contains("NUL"), "{text}");
        let (error, text) = client
            .call(
                "project_info",
                json!({ "project": "relativ", "lang": "de" }),
            )
            .await;
        assert!(error && text.contains("relativer Pfad"), "{text}");
        let (error, text) = client
            .call(
                "project_info",
                json!({ "project": project(), "lang": "fr" }),
            )
            .await;
        assert!(
            error && text.contains("\"fr\"") && text.contains("de"),
            "{text}"
        );
    }

    #[tokio::test]
    async fn missing_or_broken_project_gives_a_clear_error() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        let mut client = Client::start().await;
        let (error, text) = client
            .call("check_project", json!({ "project": missing }))
            .await;
        assert!(error, "{text}");
        assert!(
            text.contains("could not load the project") && text.contains("missing"),
            "{text}"
        );
        let broken = dir.path().join("broken");
        std::fs::create_dir(&broken).unwrap();
        std::fs::write(broken.join("freemapper-print.toml"), "this is [no toml").unwrap();
        let (error, text) = client
            .call("project_info", json!({ "project": broken }))
            .await;
        assert!(error, "{text}");
        assert!(text.contains("could not load the project"), "{text}");
        // The server still answers.
        let (error, text) = client
            .call("list_courses", json!({ "project": project() }))
            .await;
        assert!(!error, "{text}");
    }

    #[tokio::test]
    async fn a_window_mask_is_written_and_the_next_write_sees_it() {
        let dir = viktoriapark_copy();
        let project = folder(&dir);
        let before = file_text(&dir);
        let mut client = Client::start().await;
        let window = client
            .ok(
                "masks_window",
                json!({ "project": project, "course": "Training", "controls": "1-3", "assign": true }),
            )
            .await;
        assert_eq!(window["id"], "window-Training", "{window}");
        assert_eq!(window["assigned"]["layout"], "a4-4000");
        assert_eq!(window["windows"][1]["code"], "34");
        // The start and 34 lie 30.65 mm apart on paper: both windows shrink to keep the gap (ADR 0063).
        assert_eq!(window["gap_mm"], 3.0, "{window}");
        assert_eq!(window["reduced"][0]["stop"]["kind"], "start", "{window}");
        assert_eq!(window["reduced"][1]["stop"]["code"], "34", "{window}");
        assert_eq!(window["reduced"][1]["requested_mm"], 15.0, "{window}");
        assert_eq!(window["reduced"].as_array().unwrap().len(), 2, "{window}");
        let messages = window["messages"].as_array().unwrap();
        assert!(
            messages[0].as_str().unwrap().contains("window-Training"),
            "{window}"
        );
        // One line for each, in the server's language: 13.83 mm (13,83 in German).
        let reduced_lines = messages
            .iter()
            .filter_map(|m| m.as_str())
            .filter(|m| m.contains(" 13.83 mm ") || m.contains(" 13,83 mm "))
            .count();
        assert_eq!(reduced_lines, 2, "{window}");
        let text = file_text(&dir);
        // Everything before stays, comments included: the assignment gets its mask line, the mask follows.
        let without = text.replacen("mask = \"window-Training\"\n", "", 1);
        assert!(without.starts_with(before.trim_end()), "{text}");
        assert!(
            text.contains("[[masks]]\nid = \"window-Training\""),
            "{text}"
        );
        assert!(
            text.contains("[[assignments]]\nmask = \"window-Training\"\ncourse = \"Training\""),
            "{text}"
        );
        // The second write sees the first: the id is taken and the course has its mask.
        let taken = client
            .refused(
                "masks_window",
                json!({ "project": project, "course": "Training", "id": "window-Training" }),
            )
            .await;
        assert!(taken.contains("window-Training"), "{taken}");
        let has_mask = client
            .refused(
                "masks_corridor",
                json!({ "project": project, "points": "10,10;40,20", "course": "Training", "assign": true }),
            )
            .await;
        assert!(has_mask.contains("window-Training"), "{has_mask}");
        let accepted = client
            .ok(
                "numbers_accept",
                json!({
                    "project": project, "course": "Training", "control": "34", "scope": "sheet",
                    "direction": 45.0, "gap": 0.74
                }),
            )
            .await;
        assert_eq!(
            accepted["scope"],
            json!({ "kind": "course", "name": "Training" })
        );
        let after = file_text(&dir);
        assert!(after.starts_with(&text), "{after}");
        assert!(after.contains("[[numbers]]"), "{after}");
        let info = client
            .ok("project_info", json!({ "project": project }))
            .await;
        assert_eq!(info["courses"][0]["masks"], json!(["window-Training"]));
        let (error, check) = client
            .call("check_project", json!({ "project": project }))
            .await;
        assert!(!error, "{check}");
    }

    #[tokio::test]
    async fn bad_corridor_and_number_arguments_are_refused_and_nothing_is_written() {
        let dir = viktoriapark_copy();
        let project = folder(&dir);
        let before = file_text(&dir);
        let mut client = Client::start().await;
        let width = client
            .refused(
                "masks_corridor",
                json!({ "project": project, "points": "10,10;40,20", "width": 0.01 }),
            )
            .await;
        assert!(width.contains("0.01"), "{width}");
        let no_course = client
            .refused(
                "masks_corridor",
                json!({ "project": project, "points": "10,10;40,20", "assign": true }),
            )
            .await;
        assert!(no_course.contains("assign needs a course"), "{no_course}");
        let half = client
            .refused(
                "numbers_accept",
                json!({
                    "project": project, "course": "Training", "control": "34", "scope": "sheet",
                    "direction": 45.0
                }),
            )
            .await;
        assert!(half.contains("direction and gap go together"), "{half}");
        let scope = client
            .refused(
                "numbers_accept",
                json!({ "project": project, "course": "Training", "control": "34", "scope": "both" }),
            )
            .await;
        assert!(scope.contains("layout_wide"), "{scope}");
        assert_eq!(file_text(&dir), before);
    }

    #[tokio::test]
    async fn numbers_accept_takes_the_proposal_of_check_on_luebeck() {
        let dir = luebeck_copy();
        let project = folder(&dir);
        let before = file_text(&dir);
        let mut client = Client::start().await;
        let accepted = client
            .ok(
                "numbers_accept",
                json!({ "project": project, "course": "A", "control": "49", "scope": "sheet", "lang": "de" }),
            )
            .await;
        assert_eq!(accepted["direction"], 161.0, "{accepted}");
        assert_eq!(accepted["gap_mm"], 0.5, "{accepted}");
        assert_eq!(accepted["proposed"], true);
        assert!(
            accepted["messages"][0].as_str().unwrap().contains("49"),
            "{accepted}"
        );
        let text = file_text(&dir);
        assert!(text.starts_with(before.trim_end()), "{text}");
        assert!(
            text.contains("[[numbers]]\ncontrol = \"49\"\ncourse = \"A\""),
            "{text}"
        );
        let again = client
            .refused(
                "numbers_accept",
                json!({ "project": project, "course": "A", "control": "49", "scope": "sheet" }),
            )
            .await;
        assert!(again.contains("49"), "{again}");
        assert_eq!(file_text(&dir), text);
    }

    #[tokio::test]
    async fn every_din_paper_is_a_paper_of_set_layout() {
        let dir = viktoriapark_copy();
        let project = folder(&dir);
        let mut client = Client::start().await;
        for paper in ["A6", "A5", "A4", "A3", "A2"] {
            let id = paper.to_lowercase();
            let added = client
                .ok(
                    "set_layout",
                    json!({ "project": project, "id": id, "paper": paper }),
                )
                .await;
            assert_eq!(added["layout"]["paper"], paper, "{added}");
        }
    }

    #[tokio::test]
    async fn layouts_and_elements_are_added_and_changed_and_the_project_still_checks() {
        let dir = viktoriapark_copy();
        let project = folder(&dir);
        let mut client = Client::start().await;
        let added = client
            .ok(
                "set_layout",
                json!({ "project": project, "id": "a3", "paper": "A3", "print_scale": 3000 }),
            )
            .await;
        assert_eq!(added["change"], "added", "{added}");
        assert_eq!(added["layout"]["paper"], "A3");
        assert_eq!(added["layout"]["map_frame"]["margin_mm"], 8.0);
        let changed = client
            .ok(
                "set_layout",
                json!({ "project": project, "id": "a3", "margin_mm": 12.0, "orientation": "landscape" }),
            )
            .await;
        assert_eq!(changed["change"], "changed", "{changed}");
        // The keys left out keep their value.
        assert_eq!(changed["layout"]["print_scale"], 3000);
        assert_eq!(changed["layout"]["map_frame"]["margin_mm"], 12.0);
        let same = client
            .ok(
                "set_layout",
                json!({ "project": project, "id": "a3", "margin_mm": 12.0 }),
            )
            .await;
        assert_eq!(same["change"], "unchanged");
        // null prints the course layout at the map scale again.
        let scale = client
            .ok(
                "set_layout",
                json!({ "project": project, "id": "a4-4000", "print_scale": null }),
            )
            .await;
        assert_eq!(scale["layout"]["print_scale"], Value::Null, "{scale}");
        assert_eq!(scale["layout"]["elements"][0]["id"], "descriptions");
        let note = json!({
            "project": project, "layout": "a3", "id": "note", "kind": "text",
            "anchor": { "to": "page", "corner": "bottom_left", "offset_mm": [5.0, 5.0] },
            "lines": ["Start 10:00"]
        });
        let element = client.ok("set_element", note.clone()).await;
        assert_eq!(element["change"], "added", "{element}");
        let mut again = note.clone();
        again["lines"] = json!(["Start 10:30", "{event}"]);
        let element = client.ok("set_element", again).await;
        assert_eq!(element["change"], "changed", "{element}");
        let shared = client
            .ok(
                "set_element",
                json!({
                    "project": project, "id": "credit", "kind": "credit_line", "size_pt": 6.0,
                    "anchor": { "to": "page", "corner": "bottom_right" }
                }),
            )
            .await;
        assert_eq!(shared["layout"], Value::Null, "{shared}");
        let box_with_text = client
            .ok(
                "set_element",
                json!({
                    "project": project, "layout": "a3", "id": "texts", "kind": "control_descriptions",
                    "content": "symbols_and_text", "columns": 2,
                    "anchor": { "to": "page", "corner": "top_left" }
                }),
            )
            .await;
        assert_eq!(box_with_text["element"]["content"], "symbols_and_text");
        assert_eq!(box_with_text["element"]["columns"], 2, "{box_with_text}");
        // A value the project file refuses is not written.
        let before = file_text(&dir);
        let refused = client
            .refused(
                "set_element",
                json!({
                    "project": project, "layout": "a3", "id": "bad", "kind": "scale_check_bar",
                    "lines": ["x"], "anchor": { "to": "page", "corner": "top" }
                }),
            )
            .await;
        assert!(
            refused.contains("was not changed") && refused.contains("lines"),
            "{refused}"
        );
        assert_eq!(file_text(&dir), before);
        let text = file_text(&dir);
        assert!(text.contains("# Vorschlag für Sprintkarten."), "{text}");
        assert!(
            text.contains("lines = [\n    \"Start 10:30\",\n    \"{event}\",\n]"),
            "{text}"
        );
        let check = client
            .ok("check_project", json!({ "project": project }))
            .await;
        let layouts: Vec<&str> = check["layouts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["layout"].as_str().unwrap())
            .collect();
        assert!(layouts.contains(&"a3"), "{check}");
        let info = client
            .ok("project_info", json!({ "project": project }))
            .await;
        assert_eq!(info["layouts"][1]["elements"][0]["id"], "note", "{info}");
        assert_eq!(info["shared_elements"][2]["id"], "credit", "{info}");
    }

    #[tokio::test]
    async fn set_description_placement_sets_accepts_and_check_reports_the_box() {
        let dir = viktoriapark_copy();
        let project = folder(&dir);
        let mut client = Client::start().await;
        let before = file_text(&dir);
        // A dry run and a refused call write nothing.
        let dry = client
            .ok(
                "set_description_placement",
                json!({ "project": project, "course": "Training", "dry_run": true }),
            )
            .await;
        assert_eq!(dry["dry_run"], true);
        assert_eq!(dry["change"], "added");
        let unknown = client
            .refused(
                "set_description_placement",
                json!({ "project": project, "course": "Nope" }),
            )
            .await;
        assert!(unknown.contains("Nope"), "{unknown}");
        let bad = client
            .refused(
                "set_description_placement",
                json!({ "project": project, "course": "Training", "cell_mm": 12 }),
            )
            .await;
        assert!(bad.contains("cell_mm"), "{bad}");
        let bad = client
            .refused(
                "set_description_placement",
                json!({ "project": project, "course": "Training", "columns": 5 }),
            )
            .await;
        assert!(bad.starts_with("columns must"), "{bad}");
        let word = client
            .refused(
                "set_description_placement",
                json!({ "project": project, "course": "Training", "at": "middle" }),
            )
            .await;
        assert!(word.contains("\"middle\""), "{word}");
        assert_eq!(file_text(&dir), before);
        // Nothing to accept without a row.
        let none = client
            .refused(
                "set_description_placement",
                json!({ "project": project, "course": "Training", "accept": true }),
            )
            .await;
        assert!(none.contains("no placement row"), "{none}");
        let set = client
            .ok(
                "set_description_placement",
                json!({ "project": project, "course": "Training", "at": "auto", "fallback": "omit", "columns": 2 }),
            )
            .await;
        assert_eq!(set["change"], "added");
        assert_eq!(set["row"]["columns"], 2);
        assert_eq!(set["row"]["fallback"], "omit");
        // `check_project` reports where the box went.
        let check = client
            .ok("check_project", json!({ "project": project }))
            .await;
        let placed = &check["courses"][0]["description"];
        assert_eq!(placed["auto"], true, "{check}");
        assert!(placed["rect_mm"]["width"].as_f64().unwrap() > 10.0);
        let alone = client
            .refused(
                "set_description_placement",
                json!({ "project": project, "course": "Training", "accept": true, "cell_mm": 5 }),
            )
            .await;
        assert!(alone.contains("accept"), "{alone}");
        let accepted = client
            .ok(
                "set_description_placement",
                json!({ "project": project, "course": "Training", "accept": true }),
            )
            .await;
        assert_eq!(accepted["change"], "changed");
        assert_eq!(accepted["row"]["at"]["to"], "page", "{accepted}");
        assert_eq!(accepted["row"]["fallback"], "omit");
        assert_eq!(accepted["row"]["columns"], 2);
        let check = client
            .ok("check_project", json!({ "project": project }))
            .await;
        assert_eq!(check["courses"][0]["description"]["auto"], false, "{check}");
        let again = client
            .refused(
                "set_description_placement",
                json!({ "project": project, "course": "Training", "accept": true }),
            )
            .await;
        assert!(again.contains("fixed already"), "{again}");
        // An anchor of one's own.
        let fixed = client
            .ok(
                "set_description_placement",
                json!({ "project": project, "course": "Training",
                        "at": { "to": "map_frame", "corner": "top_right", "offset_mm": [3, 4] } }),
            )
            .await;
        assert_eq!(fixed["row"]["at"]["corner"], "top_right", "{fixed}");
    }

    #[tokio::test]
    async fn assign_mask_takes_known_masks_only() {
        let dir = viktoriapark_copy();
        let project = folder(&dir);
        let mut client = Client::start().await;
        let before = file_text(&dir);
        let unknown = client
            .refused(
                "assign_mask",
                json!({ "project": project, "course": "Training", "mask": "nope" }),
            )
            .await;
        assert!(unknown.contains("no mask variant \"nope\""), "{unknown}");
        assert_eq!(file_text(&dir), before);
        let corridor = client
            .ok(
                "masks_corridor",
                json!({ "project": project, "points": "10,10;40,20;70,15" }),
            )
            .await;
        let id = corridor["id"].as_str().unwrap().to_string();
        let unknown = client
            .refused(
                "assign_mask",
                json!({ "project": project, "course": "Training", "mask": "nope" }),
            )
            .await;
        assert!(unknown.contains(&format!("\"{id}\"")), "{unknown}");
        let assigned = client
            .ok(
                "assign_mask",
                json!({ "project": project, "course": "Training", "mask": id }),
            )
            .await;
        assert_eq!(assigned["change"], "changed", "{assigned}");
        assert_eq!(assigned["assignment"]["mask"], json!(id));
        assert_eq!(assigned["assignment"]["layout"], "a4-4000");
        let info = client
            .ok("project_info", json!({ "project": project }))
            .await;
        assert_eq!(info["courses"][0]["masks"], json!([id]));
        let removed = client
            .ok(
                "assign_mask",
                json!({ "project": project, "course": "Training" }),
            )
            .await;
        assert_eq!(removed["assignment"]["mask"], Value::Null, "{removed}");
        let course = client
            .refused(
                "assign_mask",
                json!({ "project": project, "course": "Lang" }),
            )
            .await;
        assert!(course.contains("Lang"), "{course}");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_project_file_that_is_a_link_is_not_written() {
        let dir = viktoriapark_copy();
        let real = dir.path().join("real.toml");
        let link = dir.path().join(project::FILE_NAME);
        std::fs::rename(&link, &real).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let before = std::fs::read_to_string(&real).unwrap();
        let project = folder(&dir);
        let mut client = Client::start().await;
        for (tool, arguments) in [
            (
                "masks_window",
                json!({ "project": project, "course": "Training", "assign": true }),
            ),
            (
                "numbers_accept",
                json!({
                    "project": project, "course": "Training", "control": "34", "scope": "sheet",
                    "direction": 45.0, "gap": 0.7
                }),
            ),
            ("set_layout", json!({ "project": link, "id": "a3" })),
            (
                "assign_mask",
                json!({ "project": project, "course": "Training" }),
            ),
        ] {
            let message = client.refused(tool, arguments).await;
            assert!(message.contains("is a link"), "{tool}: {message}");
        }
        assert_eq!(std::fs::read_to_string(&real).unwrap(), before);
        assert!(
            std::fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        // Reading through the link still works.
        let (error, text) = client
            .call("project_info", json!({ "project": project }))
            .await;
        assert!(!error, "{text}");
    }

    #[tokio::test]
    async fn the_write_tools_refuse_relative_paths() {
        let mut client = Client::start().await;
        let anchor = json!({ "to": "page", "corner": "top" });
        for (tool, arguments) in [
            ("masks_window", json!({ "project": "p", "course": "A" })),
            (
                "masks_corridor",
                json!({ "project": "p", "points": "0,0;1,1" }),
            ),
            (
                "numbers_accept",
                json!({ "project": "p", "course": "A", "control": "31", "scope": "sheet" }),
            ),
            ("set_layout", json!({ "project": "p", "id": "a4" })),
            (
                "set_element",
                json!({ "project": "p", "id": "t", "kind": "text", "anchor": anchor }),
            ),
            ("assign_mask", json!({ "project": "p", "course": "A" })),
            ("set_variations", json!({ "project": "p", "course": "A" })),
            ("update_project", json!({ "project": "p" })),
            (
                "update_project",
                json!({ "project": "/p", "courses": "c.ppen" }),
            ),
            ("init_project", json!({ "folder": "p", "map": "/m.omap" })),
            ("init_project", json!({ "folder": "/p", "map": "m.omap" })),
            (
                "init_project",
                json!({ "folder": "/p", "map": "/m.omap", "courses": "c.ppen" }),
            ),
        ] {
            let message = client.refused(tool, arguments.clone()).await;
            assert!(message.contains("relative path"), "{arguments}: {message}");
        }
        // A logo path is the agent's too.
        let dir = viktoriapark_copy();
        let message = client
            .refused(
                "set_element",
                json!({
                    "project": folder(&dir), "id": "logo", "kind": "logo", "file": "logo.png",
                    "width_mm": 20.0, "anchor": anchor
                }),
            )
            .await;
        assert!(message.contains("relative path"), "{message}");
    }

    #[tokio::test]
    async fn two_writes_sent_together_both_land() {
        let dir = viktoriapark_copy();
        let project = folder(&dir);
        let mut client = Client::start().await;
        let answers = client
            .call_together(&[
                (
                    "set_layout",
                    json!({ "project": project, "id": "a3", "paper": "A3" }),
                ),
                (
                    "set_layout",
                    json!({ "project": project, "id": "a5-like", "margin_mm": 20.0 }),
                ),
                (
                    "masks_corridor",
                    json!({ "project": project, "points": "10,10;40,20" }),
                ),
            ])
            .await;
        for (error, text) in &answers {
            assert!(!error, "{text}");
        }
        let loaded = project::load(&dir.path().join(project::FILE_NAME)).unwrap();
        let ids: Vec<&str> = loaded
            .project
            .layouts
            .iter()
            .map(|l| l.id.as_str())
            .collect();
        assert_eq!(ids.len(), 3, "{ids:?}");
        assert!(ids.contains(&"a3") && ids.contains(&"a5-like"), "{ids:?}");
        assert_eq!(loaded.project.masks.len(), 1);
    }

    #[tokio::test]
    async fn check_and_export_of_an_ocd_project_return_the_import_notes() {
        use freemapper_print::scale::MapKind;
        let dir = tempfile::tempdir().unwrap();
        let folder = crate::ops::testing::ocd_project(dir.path(), "shapes", MapKind::Sprint);
        let mut client = Client::start().await;
        let check = client
            .ok("check_project", json!({ "project": folder, "lang": "en" }))
            .await;
        let note = &check["map_file"][0];
        assert_eq!(note["kind"], "ocd_symbol_unmapped", "{check}");
        assert_eq!(note["severity"], "warning");
        assert!(
            note["message"].as_str().unwrap().contains("704.001"),
            "{note}"
        );
        assert_eq!(check["needs_attention"], true);
        let out = dir.path().join("pdf");
        std::fs::create_dir(&out).unwrap();
        let export = client
            .ok(
                "export_project",
                json!({ "project": folder, "out_dir": out, "lang": "de" }),
            )
            .await;
        assert_eq!(
            export["notes"][0]["kind"], "ocd_symbol_unmapped",
            "{export}"
        );
        assert!(
            export["notes"][0]["message"]
                .as_str()
                .unwrap()
                .contains("Symbolnummern"),
            "{export}"
        );
        assert_eq!(export["files"].as_array().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn init_project_writes_a_project_once() {
        let maps = viktoriapark_copy();
        let target = tempfile::tempdir().unwrap();
        let folder = target.path().join("event");
        let mut client = Client::start().await;
        let arguments = json!({
            "folder": folder,
            "map": maps.path().join("berlin-viktoriapark.omap"),
            "courses": maps.path().join("training.ppen"),
            "lang": "en"
        });
        let init = client.ok("init_project", arguments.clone()).await;
        assert_eq!(init["kind"], "sprint", "{init}");
        assert_eq!(init["kind_source"], "sidecar", "{init}");
        assert_eq!(init["layouts"][0]["courses"], json!(["Training"]), "{init}");
        assert_eq!(init["assignments"], 1);
        let messages: Vec<&str> = init["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m.as_str().unwrap())
            .collect();
        assert!(
            messages.iter().any(|m| m.contains("Training")),
            "{messages:?}"
        );
        assert!(folder.join(project::FILE_NAME).is_file());
        let exists = client.refused("init_project", arguments).await;
        assert!(exists.contains("exists"), "{exists}");
        let (error, text) = client
            .call("check_project", json!({ "project": folder }))
            .await;
        assert!(!error, "{text}");
    }

    /// The names in `dir`, sorted.
    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// Every file in `dir` is a whole PDF: no partial file, nothing cut short.
    fn only_whole_pdfs(dir: &Path) -> usize {
        let names = names_in(dir);
        for name in &names {
            assert!(name.ends_with(".pdf"), "{name} in {names:?}");
            let bytes = std::fs::read(dir.join(name)).unwrap();
            assert!(bytes.starts_with(b"%PDF"), "{name}");
            assert!(bytes.trim_ascii_end().ends_with(b"%%EOF"), "{name}");
        }
        names.len()
    }

    /// The hostile case of ADR 0040 (ruling R41): a course file of 1000 courses with 200 controls each, on a copy
    /// of the Lübeck map, every course on one A3 layout. Exporting it all takes minutes.
    fn hostile_copy() -> tempfile::TempDir {
        let from = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/examples/luebeck-competition-courses"
        ));
        let dir = tempfile::tempdir().unwrap();
        for name in ["luebeck.omap", "freemapper.toml"] {
            std::fs::copy(from.join(name), dir.path().join(name)).unwrap();
        }
        std::fs::write(dir.path().join("hostile.xml"), hostile_courses(1000, 200)).unwrap();
        std::fs::write(
            dir.path().join(project::FILE_NAME),
            "format = 1\n\n[event]\ntitle = \"Hostile\"\nlang = \"en\"\n\n[sources]\n\
             map = \"luebeck.omap\"\ncourses = \"hostile.xml\"\n\n[map]\nkind = \"sprint\"\n\n\
             [[layouts]]\nid = \"a3\"\npaper = \"A3\"\nmap_frame = { crop = true }\n",
        )
        .unwrap();
        dir
    }

    /// IOF XML with `courses` courses, each visiting `controls` controls on a grid over the Lübeck map in its own
    /// shuffled order, so that legs cross and numbers collide.
    fn hostile_courses(courses: usize, controls: usize) -> String {
        let mut xml = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<CourseData \
             xmlns=\"http://www.orienteering.org/datastandard/3.0\" iofVersion=\"3.0\">\n\
             <RaceCourseData><Map><Scale>4000</Scale></Map>\n\
             <Control type=\"Start\"><Id>S1</Id><MapPosition x=\"-100\" y=\"0\" unit=\"mm\"/></Control>\n",
        );
        for i in 0..controls {
            let (x, y) = (-95 + (i % 20) as i32 * 10, -70 + (i / 20) as i32 * 15);
            xml += &format!(
                "<Control type=\"Control\"><Id>{}</Id><MapPosition x=\"{x}\" y=\"{y}\" unit=\"mm\"/></Control>\n",
                100 + i
            );
        }
        xml += "<Control type=\"Finish\"><Id>F1</Id><MapPosition x=\"100\" y=\"0\" unit=\"mm\"/></Control>\n";
        for c in 0..courses {
            xml += &format!(
                "<Course><Name>K{}</Name><CourseControl type=\"Start\"><Control>S1</Control></CourseControl>",
                c + 1
            );
            let mut order: Vec<usize> = (0..controls).collect();
            let mut seed = (c * 7919 + 1) as u64;
            for i in (1..controls).rev() {
                seed = (seed * 1_103_515_245 + 12_345) % (1 << 31);
                order.swap(i, seed as usize % (i + 1));
            }
            for k in order {
                xml += &format!(
                    "<CourseControl type=\"Control\"><Control>{}</Control></CourseControl>",
                    100 + k
                );
            }
            xml +=
                "<CourseControl type=\"Finish\"><Control>F1</Control></CourseControl></Course>\n";
        }
        xml + "</RaceCourseData></CourseData>\n"
    }

    #[tokio::test]
    async fn export_project_writes_the_pdf_the_cli_writes() {
        let dir = viktoriapark_copy();
        let out = tempfile::tempdir().unwrap();
        let mut client = Client::start().await;
        let export = client
            .ok(
                "export_project",
                json!({ "project": folder(&dir), "out_dir": out.path() }),
            )
            .await;
        let pdf = out.path().join("Training.pdf");
        // Byte for byte the PDF in the example, which the CLI wrote.
        let committed = std::fs::read(viktoriapark().join("out/Training.pdf")).unwrap();
        assert!(std::fs::read(&pdf).unwrap() == committed, "{export}");
        assert_eq!(export["out_dir"], json!(out.path()));
        assert_eq!(
            export["files"],
            json!([{
                "path": pdf, "bytes": committed.len(), "course": "Training", "layout": "a4-4000",
                "paper": "A4",
                "print": export["files"][0]["print"].clone(),
            }])
        );
        assert_eq!(export["files"][0]["print"]["print_scale"], 4000);
        let kinds: Vec<&str> = export["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["kind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["fit_georef_skipped", "map_cropped"], "{export}");
        assert!(export.get("more").is_none(), "{export}");
        let reminder = Texts::new(&Lang::english()).plain("reminder-actual-size");
        assert_eq!(export["reminder"], json!(reminder));
        assert!(reminder.contains("100 %"), "{reminder}");
        assert_eq!(names_in(out.path()), ["Training.pdf"]);
        // The map's own folder can take the PDFs: a PDF never has the map's name, and the map stays as it was.
        let map = std::fs::read(dir.path().join("berlin-viktoriapark.omap")).unwrap();
        let export = client
            .ok(
                "export_project",
                json!({ "project": folder(&dir), "out_dir": dir.path(), "lang": "de" }),
            )
            .await;
        assert_eq!(
            std::fs::read(dir.path().join("berlin-viktoriapark.omap")).unwrap(),
            map
        );
        assert!(std::fs::read(dir.path().join("Training.pdf")).unwrap() == committed);
        assert!(
            export["reminder"]
                .as_str()
                .unwrap()
                .contains("Originalgröße"),
            "{export}"
        );
    }

    #[tokio::test]
    async fn single_file_puts_the_luebeck_courses_on_three_pages() {
        let dir = luebeck_copy();
        let out = tempfile::tempdir().unwrap();
        let mut client = Client::start().await;
        let export = client
            .ok(
                "export_project",
                json!({ "project": folder(&dir), "out_dir": out.path(), "single_file": true }),
            )
            .await;
        let files = export["files"].as_array().unwrap();
        assert_eq!(files.len(), 1, "{export}");
        assert_eq!(files[0]["pages"], 3, "{export}");
        assert!(files[0].get("course").is_none(), "{export}");
        let path = PathBuf::from(files[0]["path"].as_str().unwrap());
        assert_eq!(
            path,
            out.path().join("Stadtsprint Lübeck - alle Bahnen.pdf")
        );
        let pdf = std::fs::read(&path).unwrap();
        assert_eq!(files[0]["bytes"], pdf.len());
        assert_eq!(crate::ops::testing::page_count(&pdf), 3);
        assert_eq!(only_whole_pdfs(out.path()), 1);
        let courses: Vec<&str> = export["notes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|n| n["course"].as_str())
            .collect();
        for course in ["A", "B", "C"] {
            assert!(courses.contains(&course), "{export}");
        }
        // Courses by name, and layouts as such.
        let some = client
            .ok(
                "export_project",
                json!({ "project": folder(&dir), "out_dir": out.path(), "courses": ["C", "A"] }),
            )
            .await;
        let picked: Vec<(&str, &str)> = some["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| (f["course"].as_str().unwrap(), f["layout"].as_str().unwrap()))
            .collect();
        assert_eq!(picked, [("C", "a3-3000"), ("A", "a4-4000")], "{some}");
        let layouts = client
            .ok(
                "export_project",
                json!({ "project": folder(&dir), "out_dir": out.path(), "layouts": ["a3-3000"] }),
            )
            .await;
        assert_eq!(layouts["files"][0]["layout"], "a3-3000", "{layouts}");
        assert!(layouts["files"][0].get("course").is_none(), "{layouts}");
        assert_eq!(only_whole_pdfs(out.path()), 4);
    }

    #[tokio::test]
    async fn a_training_view_is_set_on_a_layout_and_given_to_an_export() {
        let dir = viktoriapark_copy();
        let project = folder(&dir);
        let mut client = Client::start().await;
        let set = client
            .ok(
                "set_layout",
                json!({ "project": project, "id": "a4-4000", "view": ["no-paths", "no-north-lines"] }),
            )
            .await;
        assert_eq!(
            set["layout"]["view"],
            json!(["no-paths", "no-north-lines"]),
            "{set}"
        );
        // Keys left out keep the view.
        let kept = client
            .ok(
                "set_layout",
                json!({ "project": project, "id": "a4-4000", "margin_mm": 9.0 }),
            )
            .await;
        assert_eq!(
            kept["layout"]["view"],
            json!(["no-paths", "no-north-lines"]),
            "{kept}"
        );
        let cleared = client
            .ok(
                "set_layout",
                json!({ "project": project, "id": "a4-4000", "view": [] }),
            )
            .await;
        assert!(cleared["layout"].get("view").is_none(), "{cleared}");
        let message = client
            .refused(
                "set_layout",
                json!({ "project": project, "id": "a4-4000", "view": ["bogus"] }),
            )
            .await;
        assert!(message.contains("bogus"), "{message}");
        let out = tempfile::tempdir().unwrap();
        let message = client
            .refused(
                "export_project",
                json!({ "project": project, "out_dir": out.path(), "layouts": ["a4-4000"], "views": ["bogus"] }),
            )
            .await;
        assert!(message.contains("bogus"), "{message}");
        let exported = client
            .ok(
                "export_project",
                json!({ "project": project, "out_dir": out.path(), "layouts": ["a4-4000"], "views": ["brown-only"] }),
            )
            .await;
        assert_eq!(exported["files"][0]["layout"], "a4-4000", "{exported}");
        assert_eq!(only_whole_pdfs(out.path()), 1);
    }

    #[tokio::test]
    async fn export_project_refuses_what_the_cli_refuses() {
        let dir = viktoriapark_copy();
        let out = tempfile::tempdir().unwrap();
        let project = folder(&dir);
        let mut client = Client::start().await;
        for arguments in [
            json!({ "project": project, "out_dir": out.path(), "layouts": ["a4-4000"], "courses": ["Training"] }),
            json!({ "project": project, "out_dir": out.path(), "layouts": ["a4-4000"], "single_file": true }),
        ] {
            let message = client.refused("export_project", arguments).await;
            assert!(
                message.contains("does not go with courses or single_file"),
                "{message}"
            );
        }
        let unknown = client
            .refused(
                "export_project",
                json!({ "project": project, "out_dir": out.path(), "courses": ["Training", "Lang"] }),
            )
            .await;
        assert!(
            unknown.contains("\"Lang\"") && unknown.contains("\"Training\""),
            "{unknown}"
        );
        let layout = client
            .refused(
                "export_project",
                json!({ "project": project, "out_dir": out.path(), "layouts": ["a5"] }),
            )
            .await;
        assert!(
            layout.contains("a5") && layout.contains("a4-4000"),
            "{layout}"
        );
        let relative = client
            .refused(
                "export_project",
                json!({ "project": project, "out_dir": "out" }),
            )
            .await;
        assert!(relative.contains("relative path"), "{relative}");
        let missing = out.path().join("missing");
        let message = client
            .refused(
                "export_project",
                json!({ "project": project, "out_dir": missing }),
            )
            .await;
        assert!(
            message.contains("does not exist") && message.contains("missing"),
            "{message}"
        );
        // A file is no folder.
        let file = dir.path().join("training.ppen");
        let message = client
            .refused(
                "export_project",
                json!({ "project": project, "out_dir": file }),
            )
            .await;
        assert!(message.contains("does not exist"), "{message}");
        let relative = client
            .refused(
                "export_project",
                json!({ "project": "p", "out_dir": out.path() }),
            )
            .await;
        assert!(relative.contains("relative path"), "{relative}");
        assert!(names_in(out.path()).is_empty());
        assert!(!dir.path().join("out").exists());
    }

    #[tokio::test]
    async fn a_hostile_export_comes_back_with_its_notes_capped() {
        let dir = hostile_copy();
        let out = tempfile::tempdir().unwrap();
        let mut client = Client::start().await;
        let started = std::time::Instant::now();
        let export = client
            .ok(
                "export_project",
                json!({ "project": folder(&dir), "out_dir": out.path(), "courses": ["K1", "K2"] }),
            )
            .await;
        let took = started.elapsed();
        eprintln!("hostile export of two courses: {took:?}");
        assert!(took < std::time::Duration::from_secs(120), "{took:?}");
        assert_eq!(export["files"].as_array().unwrap().len(), 2);
        assert_eq!(export["notes"].as_array().unwrap().len(), MAX_NOTES);
        assert!(export["more"].as_u64().unwrap() > 0, "{}", export["more"]);
        assert_eq!(only_whole_pdfs(out.path()), 2);
    }

    #[tokio::test]
    async fn cancelling_a_hostile_export_stops_it_after_the_sheet_in_hand() {
        let dir = hostile_copy();
        let out = tempfile::tempdir().unwrap();
        let mut client = Client::start().await;
        let id = client.next_id;
        client.next_id += 1;
        client
            .send(json!({
                "jsonrpc": "2.0", "id": id, "method": "tools/call",
                "params": {
                    "name": "export_project",
                    "arguments": { "project": folder(&dir), "out_dir": out.path() },
                },
            }))
            .await;
        // Wait for the first course PDF, then cancel the call.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
        while !names_in(out.path()).iter().any(|n| n.ends_with(".pdf")) {
            assert!(std::time::Instant::now() < deadline, "no PDF after 300 s");
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        client
            .send(json!({
                "jsonrpc": "2.0", "method": "notifications/cancelled",
                "params": { "requestId": id, "reason": "test" },
            }))
            .await;
        let cancelled = std::time::Instant::now();
        // The next export waits for the lock, so it answers once the cancelled one has stopped.
        let other = viktoriapark_copy();
        let other_out = tempfile::tempdir().unwrap();
        client
            .ok(
                "export_project",
                json!({ "project": folder(&other), "out_dir": other_out.path() }),
            )
            .await;
        let took = cancelled.elapsed();
        eprintln!("cancelled hostile export stopped within {took:?}");
        assert!(took < std::time::Duration::from_secs(60), "{took:?}");
        let written = only_whole_pdfs(out.path());
        assert!((1..1000).contains(&written), "{written}");
    }

    #[tokio::test]
    async fn messages_name_the_tools_and_fields_not_the_cli_flags() {
        let dir = viktoriapark_copy();
        let project = folder(&dir);
        let mut client = Client::start().await;
        for lang in ["en", "de"] {
            let id = format!("window-{lang}");
            let window = client
                .ok(
                    "masks_window",
                    json!({ "project": project, "course": "Training", "id": id, "lang": lang }),
                )
                .await;
            let messages: Vec<&str> = window["messages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m.as_str().unwrap())
                .collect();
            assert!(
                messages.iter().any(|m| m.contains("assign_mask")),
                "{messages:?}"
            );
            assert!(
                messages.iter().any(|m| m.contains("check_project")),
                "{messages:?}"
            );
            let taken = client
                .refused(
                    "masks_window",
                    json!({ "project": project, "course": "Training", "id": id, "lang": lang }),
                )
                .await;
            let radius_for = client
                .refused(
                    "masks_window",
                    json!({ "project": project, "course": "Training", "radius_for": ["35:20"], "lang": lang }),
                )
                .await;
            assert!(radius_for.contains("radius_for"), "{radius_for}");
            // 45 and 58 lie 16.75 mm apart: with a gap of 7 mm their windows do not fit, and the message names
            // the fields to change.
            let too_close = client
                .refused(
                    "masks_window",
                    json!({ "project": project, "course": "Training", "gap": 7, "lang": lang }),
                )
                .await;
            assert!(
                too_close.contains("controls")
                    && too_close.contains("gap")
                    && too_close.contains("6"),
                "{too_close}"
            );
            let no_proposal = client
                .refused(
                    "numbers_accept",
                    json!({ "project": project, "course": "Training", "control": "34", "scope": "sheet", "lang": lang }),
                )
                .await;
            assert!(no_proposal.contains("direction"), "{no_proposal}");
            for text in messages.iter().copied().chain([
                taken.as_str(),
                radius_for.as_str(),
                too_close.as_str(),
                no_proposal.as_str(),
            ]) {
                assert!(!text.contains("--"), "{text}");
            }
        }
        // A project without a course file: init's messages and the export refusal name the tools and fields.
        let target = tempfile::tempdir().unwrap();
        let event = target.path().join("event");
        let init = client
            .ok(
                "init_project",
                json!({ "folder": event, "map": dir.path().join("berlin-viktoriapark.omap") }),
            )
            .await;
        let messages = init["messages"].to_string();
        assert!(messages.contains("check_project"), "{messages}");
        assert!(!messages.contains("--"), "{messages}");
        let out = tempfile::tempdir().unwrap();
        let refused = client
            .refused(
                "export_project",
                json!({ "project": event, "out_dir": out.path(), "single_file": true }),
            )
            .await;
        assert!(refused.contains("single_file"), "{refused}");
        assert!(!refused.contains("--"), "{refused}");
    }

    #[tokio::test]
    async fn unknown_arguments_are_refused_by_name() {
        let dir = viktoriapark_copy();
        let project = folder(&dir);
        let before = file_text(&dir);
        let mut client = Client::start().await;
        let anchor = json!({ "to": "page", "corner": "top" });
        for (tool, arguments, field) in [
            (
                "set_layout",
                json!({ "project": project, "id": "a4-4000", "print_scal": 5000 }),
                "print_scal",
            ),
            (
                "set_element",
                json!({
                    "project": project, "id": "t", "kind": "text", "lines": ["x"],
                    "anchor": { "to": "page", "corner": "top", "offset": [1.0, 1.0] }
                }),
                "offset",
            ),
            (
                "set_element",
                json!({ "project": project, "id": "t", "kind": "text", "size": 10, "anchor": anchor }),
                "size",
            ),
            (
                "masks_window",
                json!({ "project": project, "course": "Training", "radius_mm": 12 }),
                "radius_mm",
            ),
            (
                "project_info",
                json!({ "project": project, "language": "de" }),
                "language",
            ),
            (
                "export_project",
                json!({ "project": project, "out_dir": dir.path(), "course": ["Training"] }),
                "course",
            ),
        ] {
            let message = client.refused(tool, arguments).await;
            assert!(
                message.contains("unknown field") && message.contains(&format!("`{field}`")),
                "{tool}: {message}"
            );
        }
        assert_eq!(file_text(&dir), before);
        assert!(!dir.path().join("Training.pdf").exists());
    }

    #[tokio::test]
    async fn a_write_cancelled_while_it_waits_for_the_lock_writes_nothing() {
        let dir = viktoriapark_copy();
        let project = folder(&dir);
        let before = file_text(&dir);
        let server = PrintServer::new(Lang::english());
        // Another write holds the lock.
        let held = server.writes.clone().lock_owned().await;
        let mut client = Client::start_with(server).await;
        let id = client.next_id;
        client.next_id += 1;
        client
            .send(json!({
                "jsonrpc": "2.0", "id": id, "method": "tools/call",
                "params": {
                    "name": "masks_window",
                    "arguments": { "project": project, "course": "Training", "assign": true },
                },
            }))
            .await;
        client
            .send(json!({
                "jsonrpc": "2.0", "method": "notifications/cancelled",
                "params": { "requestId": id, "reason": "test" },
            }))
            .await;
        // The server handles messages in order, so once this read answers it has seen the cancel.
        client
            .ok("project_info", json!({ "project": project }))
            .await;
        assert_eq!(file_text(&dir), before);
        drop(held);
        // The next write waits until the cancelled one has given up.
        let corridor = client
            .ok(
                "masks_corridor",
                json!({ "project": project, "points": "10,10;40,20" }),
            )
            .await;
        let text = file_text(&dir);
        assert!(!text.contains("window-Training"), "{text}");
        assert!(
            text.contains(&format!("id = \"{}\"", corridor["id"].as_str().unwrap())),
            "{text}"
        );
        assert!(text.starts_with(before.trim_end()), "{text}");
    }

    #[tokio::test]
    async fn a_panic_in_an_op_is_an_internal_error_and_the_server_goes_on() {
        let dir = viktoriapark_copy();
        let project = folder(&dir);
        let panics = dir.path().join("panic-for-test");
        let mut client = Client::start().await;
        for (tool, arguments) in [
            ("project_info", json!({ "project": panics })),
            (
                "masks_window",
                json!({ "project": panics, "course": "Training" }),
            ),
        ] {
            let message = client.refused(tool, arguments).await;
            assert!(
                message.contains("internal error") && message.contains("a panic for the test"),
                "{tool}: {message}"
            );
        }
        // Reads and writes still work: the write lock is free again.
        client
            .ok("project_info", json!({ "project": project }))
            .await;
        let window = client
            .ok(
                "masks_window",
                json!({ "project": project, "course": "Training" }),
            )
            .await;
        assert_eq!(window["id"], "window-Training", "{window}");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_project_folder_that_is_a_link_is_followed() {
        let dir = viktoriapark_copy();
        let links = tempfile::tempdir().unwrap();
        let link = links.path().join("linked-project");
        std::os::unix::fs::symlink(dir.path(), &link).unwrap();
        let mut client = Client::start().await;
        let window = client
            .ok(
                "masks_window",
                json!({ "project": link, "course": "Training", "assign": true }),
            )
            .await;
        assert_eq!(window["id"], "window-Training", "{window}");
        assert!(file_text(&dir).contains("[[masks]]\nid = \"window-Training\""));
        assert!(
            std::fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        let layout = client
            .ok(
                "set_layout",
                json!({ "project": link.join(project::FILE_NAME), "id": "a3", "paper": "A3" }),
            )
            .await;
        assert_eq!(layout["change"], "added", "{layout}");
        let info = client.ok("project_info", json!({ "project": link })).await;
        assert_eq!(info["courses"][0]["masks"], json!(["window-Training"]));
        assert_eq!(info["layouts"][1]["id"], "a3", "{info}");
    }

    #[tokio::test]
    async fn a_table_not_written_on_its_own_is_named_once_in_the_language_of_the_call() {
        let dir = viktoriapark_copy();
        let file = dir.path().join(project::FILE_NAME);
        let body = "format = 1\nlayouts = [{ id = \"a4\" }]\n[event]\ntitle = \"T\"\n[sources]\n\
                    map = \"berlin-viktoriapark.omap\"\n[map]\nkind = \"sprint\"\n";
        std::fs::write(&file, body).unwrap();
        let path = file.display().to_string();
        let mut client = Client::start().await;
        for (lang, not_changed, what) in [
            (
                "en",
                "was not changed",
                "layout \"a4\" is not written as a table [[layouts]] of its own",
            ),
            (
                "de",
                "wurde nicht geändert",
                "Das Layout „a4“ steht nicht als eigene Tabelle [[layouts]]",
            ),
        ] {
            let message = client
                .refused(
                    "set_layout",
                    json!({ "project": folder(&dir), "id": "a4", "print_scale": 4000, "lang": lang }),
                )
                .await;
            assert_eq!(message.matches(not_changed).count(), 1, "{message}");
            assert_eq!(message.matches(&path).count(), 1, "{message}");
            assert!(message.contains(what), "{message}");
            assert!(!message.contains("unchanged"), "{message}");
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap(), body);
    }

    #[tokio::test]
    async fn an_export_that_fails_after_a_sheet_names_the_pdfs_it_wrote() {
        let dir = luebeck_copy();
        let out = tempfile::tempdir().unwrap();
        // The second course cannot be written: a folder with content has its file name.
        std::fs::create_dir_all(out.path().join("B.pdf").join("inside")).unwrap();
        let mut client = Client::start().await;
        for lang in ["en", "de"] {
            let message = client
                .refused(
                    "export_project",
                    json!({ "project": folder(&dir), "out_dir": out.path(), "lang": lang }),
                )
                .await;
            let first = out.path().join("A.pdf");
            assert!(first.is_file(), "{message}");
            assert!(
                message.contains(&format!(": {}", first.display())),
                "{message}"
            );
            assert!(
                message.contains("PDF written before it stays")
                    || message.contains("zuvor geschriebene PDF bleibt"),
                "{message}"
            );
            assert!(!out.path().join("C.pdf").exists(), "{message}");
        }
    }

    #[test]
    fn written_before_names_the_first_files_and_counts_them_all() {
        let texts = Texts::for_agent(&Lang::english());
        assert_eq!(written_before(&texts, "boom".into(), &[]), "boom");
        let many: Vec<PathBuf> = (0..MAX_ENTRIES + 5)
            .map(|i| PathBuf::from(format!("/out/{i}.pdf")))
            .collect();
        let message = written_before(&texts, "boom".into(), &many);
        assert!(
            message.starts_with(&format!(
                "boom. The {} PDFs written before it stay: /out/0.pdf, /out/1.pdf",
                MAX_ENTRIES + 5
            )),
            "{message}"
        );
        assert!(message.ends_with("/out/199.pdf, …"), "{message}");
    }

    #[test]
    fn variation_courses_are_capped_and_the_agent_texts_name_the_tools() {
        let dir = crate::ops::testing::variations_copy("luebeck-variations.ppen", false, "");
        let info = ops::project::info(&ops::project::InfoArgs {
            project: dir.path().to_path_buf(),
        })
        .unwrap();
        assert_eq!(info.variation_courses.len(), 2);
        // The base name of a course with forks or loops is never one of the courses.
        assert!(
            info.courses
                .iter()
                .all(|c| c.name != "Gabel" && c.name != "Schleife")
        );
        let list = serde_json::to_value(courses_out(info.clone(), 1)).unwrap();
        assert_eq!(
            list["variation_courses"].as_array().unwrap().len(),
            1,
            "{list}"
        );
        assert_eq!(list["variation_courses"][0]["course"], "Gabel", "{list}");
        assert_eq!(list["more_variation_courses"], 1, "{list}");
        let capped = serde_json::to_value(info_out(info, 1)).unwrap();
        assert_eq!(capped["more_variation_courses"], 1, "{capped}");
        for lang in crate::text::available() {
            let texts = Texts::for_agent(&lang);
            let many = crate::notes::variation_note_line(
                &texts,
                &freemapper_print::variations::VariationNote::Unchosen {
                    course: "Acht".into(),
                    count: 40_320,
                    codes: Vec::new(),
                },
            );
            assert!(many.contains("check_project"), "{many}");
            assert!(many.contains("export_project"), "{many}");
            assert!(!many.contains("--variant"), "{many}");
            let too_many = op_message(
                &texts,
                ops::OpError::Selection(Box::new(
                    freemapper_print::variations::SelectionError::TooManyVariants {
                        course: "Acht".into(),
                        given: 501,
                        max: 500,
                    },
                )),
            );
            assert!(
                too_many.contains("variants") && too_many.contains("501"),
                "{too_many}"
            );
            assert!(!too_many.contains("--variant"), "{too_many}");
        }
    }

    #[test]
    fn long_lists_of_info_check_and_init_are_capped() {
        let dir = luebeck_copy();
        let info = ops::project::info(&ops::project::InfoArgs {
            project: dir.path().to_path_buf(),
        })
        .unwrap();
        assert_eq!(info.courses.len(), 3);
        let capped = serde_json::to_value(info_out(info.clone(), 2)).unwrap();
        assert_eq!(capped["courses"].as_array().unwrap().len(), 2, "{capped}");
        assert_eq!(capped["more_courses"], 1, "{capped}");
        assert_eq!(
            capped["more_assignments"],
            info.assignments.len().saturating_sub(2),
            "{capped}"
        );
        assert_eq!(capped["title"], json!(info.title));
        let all = serde_json::to_value(info_out(info.clone(), MAX_ENTRIES)).unwrap();
        for field in ["more_courses", "more_masks", "more_assignments"] {
            assert!(all.get(field).is_none(), "{all}");
        }
        let list = serde_json::to_value(courses_out(info.clone(), 1)).unwrap();
        assert_eq!(list["courses"][0]["name"], "A", "{list}");
        assert_eq!(list["more_courses"], 2, "{list}");
        // check: the first sheets in order, and needs_attention over all of them.
        let mut result = ops::check::check(&ops::check::CheckArgs {
            project: dir.path().to_path_buf(),
        })
        .unwrap();
        // The third course, which the cap of 2 leaves out, needs attention.
        let ops::check::SheetCheck::Drawn(third) = &mut result.courses[2] else {
            panic!("{:?}", result.courses[2]);
        };
        third.needs_attention = true;
        let texts = Texts::for_agent(&Lang::english());
        let full =
            serde_json::to_value(check_out(&texts, &result, MAX_ENTRIES, MAX_NOTES)).unwrap();
        let capped = serde_json::to_value(check_out(&texts, &result, 2, MAX_NOTES)).unwrap();
        let courses: Vec<&str> = capped["courses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["course"].as_str().unwrap())
            .collect();
        assert_eq!(courses, ["A", "B"], "{capped}");
        let sheets = result.courses.len() + result.layouts.len();
        assert_eq!(capped["more_sheets"], sheets - 2, "{capped}");
        let cut_needing = result.courses[2..]
            .iter()
            .chain(&result.layouts)
            .filter(|s| s.needs_attention())
            .count();
        assert!(cut_needing >= 1);
        assert_eq!(
            capped["more_sheets_needing_attention"], cut_needing,
            "{capped}"
        );
        assert_eq!(capped["needs_attention"], true, "{capped}");
        assert!(full.get("more_sheets").is_none(), "{full}");
        assert!(
            full.get("more_sheets_needing_attention").is_none(),
            "{full}"
        );
        assert_eq!(capped["needs_attention"], full["needs_attention"]);
        let layouts = vec![
            ops::init::InitLayout {
                id: "a".into(),
                paper: Paper::A4,
                margin_mm: 8.0,
                print_scale: 4000,
                fits: true,
                courses: vec!["A".into(), "B".into()],
            },
            ops::init::InitLayout {
                id: "b".into(),
                paper: Paper::A3,
                margin_mm: 8.0,
                print_scale: 3000,
                fits: true,
                courses: vec!["C".into()],
            },
        ];
        let (cut, more) = init_layouts(&layouts, 2);
        assert_eq!(cut[0].courses, ["A", "B"]);
        assert!(cut[1].courses.is_empty());
        assert_eq!(more, 1);
        assert_eq!(init_layouts(&layouts, MAX_ENTRIES), (layouts, 0));
    }

    #[test]
    fn export_files_past_the_cap_are_counted() {
        let dir = luebeck_copy();
        let out = tempfile::tempdir().unwrap();
        let result = ops::export::export(
            &ops::export::ExportArgs {
                project: dir.path().to_path_buf(),
                layouts: Vec::new(),
                courses: Vec::new(),
                sheets: Vec::new(),
                single_file: false,
                out_dir: Some(out.path().to_path_buf()),
                views: Vec::new(),
                variants: Vec::new(),
            },
            &mut |_| ControlFlow::Continue(()),
        )
        .unwrap();
        assert_eq!(result.files.len(), 3);
        let texts = Texts::for_agent(&Lang::english());
        let capped = serde_json::to_value(export_out(&texts, &result, 2, MAX_NOTES)).unwrap();
        let courses: Vec<&str> = capped["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["course"].as_str().unwrap())
            .collect();
        assert_eq!(courses, ["A", "B"], "{capped}");
        assert_eq!(capped["more_files"], 1, "{capped}");
        // Under the cap the field is left out.
        let all =
            serde_json::to_value(export_out(&texts, &result, MAX_ENTRIES, MAX_NOTES)).unwrap();
        assert_eq!(all["files"].as_array().unwrap().len(), 3);
        assert!(all.get("more_files").is_none(), "{all}");
    }

    #[test]
    fn note_budget_keeps_the_first_and_counts_the_rest() {
        let mut budget = NoteBudget::new(5);
        assert_eq!(budget.take(vec![1, 2, 3]), [1, 2, 3]);
        assert_eq!(budget.take(vec![4, 5, 6, 7]), [4, 5]);
        assert_eq!(budget.take(vec![8]), Vec::<i32>::new());
        assert_eq!(budget.cut, 3);
    }

    #[test]
    fn absolute_path_refuses_relative_empty_and_nul() {
        let texts = Texts::new(&Lang::english());
        let absolute = std::env::temp_dir().join("project");
        assert_eq!(
            absolute_path(&texts, absolute.to_str().unwrap()).unwrap(),
            absolute
        );
        for (path, expected) in [
            ("project", "relative"),
            ("./project", "relative"),
            ("", "empty"),
            ("/a\u{0}b", "NUL"),
        ] {
            let err = absolute_path(&texts, path).unwrap_err();
            assert!(err.message.contains(expected), "{path:?}: {}", err.message);
        }
    }
}
