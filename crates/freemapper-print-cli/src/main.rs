// SPDX-License-Identifier: AGPL-3.0-or-later

//! The `freemapper-print` binary. Commands come with the milestones in the design
//! (`docs/superpowers/specs/2026-11-08-freemapper-print-design.md`).

mod ops;
mod start;
mod text;

use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow, bail};
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use fluent_bundle::FluentArgs;
use freemapper_print::course::fit::{SkipReason, YAxis};
use freemapper_print::course::{CourseNote, FitNote};
use freemapper_print::courses::{CorrectionScope, MaskNote, Stale, StopName};
use freemapper_print::export::ExportError;
use freemapper_print::mask_build::{self, BuildError};
use freemapper_print::numbers::{Conflict, NumberConflict};
use freemapper_print::omap::MapDocument;
use freemapper_print::output::{self, OutputError};
use freemapper_print::print::{Orientation, Paper, PrintOptions, PrintReport, print_map};
use freemapper_print::project::{self, SheetLang};
use freemapper_print::scale::{MapKind, is_standard};
use freemapper_print::sheet::{
    FooterContent, LogoSimplification, LogoSkipReason, MaskedObject, MissingItem, NoBoxReason,
    SheetNote,
};
use freemapper_print::variations::VariationNote;

use text::{Lang, Texts, detect_lang};

#[derive(Parser)]
// The help texts come from the catalogs (see `localised_command`).
#[command(name = "freemapper-print", version, arg_required_else_help = true)]
struct Cli {
    #[arg(long = "lang", global = true, value_name = "LANG")]
    _lang: Option<String>,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Render(RenderArgs),
    Init(InitArgs),
    Check(CheckArgs),
    Frames(FramesArgs),
    Export(ExportArgs),
    Numbers(NumbersArgs),
    Descriptions(DescriptionsArgs),
    Masks(MasksArgs),
    Edit(editor::EditArgs),
    Mcp,
    Update(UpdateArgs),
}

impl Commands {
    /// Whether the daily update check runs after this command (ADR 0060, P3): the commands a
    /// person looks at the result of. Mask and number edits come in series and `check` follows
    /// them; `mcp` and `edit` tell at their start instead; `update` is the check itself.
    fn update_check(&self) -> bool {
        matches!(
            self,
            Commands::Init(_) | Commands::Check(_) | Commands::Export(_) | Commands::Render(_)
        )
    }
}

#[derive(Args)]
struct UpdateArgs {
    #[arg(long, conflicts_with_all = ["yes", "rollback"])]
    check: bool,
    #[arg(long)]
    yes: bool,
    #[arg(long, value_name = "X.Y.Z")]
    version: Option<freemapper_update::Version>,
    #[arg(long, conflicts_with = "version")]
    rollback: bool,
    #[arg(long, value_enum, conflicts_with_all = ["check", "yes", "version", "rollback"])]
    mode: Option<UpdateModeArg>,
}

#[derive(Clone, Copy, ValueEnum)]
enum UpdateModeArg {
    Notify,
    Install,
    Off,
}

impl From<UpdateModeArg> for freemapper_update::Mode {
    fn from(mode: UpdateModeArg) -> Self {
        match mode {
            UpdateModeArg::Notify => Self::Notify,
            UpdateModeArg::Install => Self::Install,
            UpdateModeArg::Off => Self::Off,
        }
    }
}

#[derive(Args)]
struct RenderArgs {
    map: PathBuf,
    #[arg(long)]
    out: PathBuf,
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    scale: Option<u32>,
    #[arg(long, value_enum, default_value_t = PaperArg::A4)]
    paper: PaperArg,
    #[arg(long, value_enum, default_value_t = OrientationArg::Auto)]
    orientation: OrientationArg,
    #[arg(long, value_enum)]
    kind: Option<KindArg>,
    #[arg(long)]
    show_sheet_objects: bool,
    #[arg(long = "view", value_name = "VIEW")]
    view: Vec<String>,
}

#[derive(Args)]
struct InitArgs {
    folder: PathBuf,
    #[arg(long, required_unless_present = "update", conflicts_with = "update")]
    map: Option<PathBuf>,
    #[arg(long, conflicts_with = "update")]
    title: Option<String>,
    #[arg(long, value_enum, conflicts_with = "update")]
    kind: Option<KindArg>,
    #[arg(long, value_name = "FILE")]
    courses: Option<PathBuf>,
    /// Add what the course file has new to an existing project.
    #[arg(long)]
    update: bool,
    // Checked in `init`: clap's `requires` counts the false default of the `update` flag as given.
    #[arg(long)]
    dry_run: bool,
}

#[derive(Args)]
struct CheckArgs {
    project: PathBuf,
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct FramesArgs {
    project: PathBuf,
    #[arg(long)]
    dry_run: bool,
}

#[derive(Args)]
struct ExportArgs {
    project: PathBuf,
    #[arg(long = "layout", value_name = "ID", conflicts_with_all = ["course", "single_file"])]
    layout: Vec<String>,
    #[arg(long = "course", value_name = "NAME")]
    course: Vec<String>,
    #[arg(long = "variant", value_name = "CODE", requires = "course")]
    variant: Vec<String>,
    #[arg(long)]
    single_file: bool,
    #[arg(long, value_name = "DIR")]
    out_dir: Option<PathBuf>,
    #[arg(long = "view", value_name = "VIEW")]
    view: Vec<String>,
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct NumbersArgs {
    #[command(subcommand)]
    command: NumbersCommand,
}

#[derive(Subcommand)]
enum NumbersCommand {
    Accept(AcceptArgs),
}

#[derive(Args)]
#[command(group(clap::ArgGroup::new("scope").required(true).args(["layout_wide", "sheet"])))]
struct AcceptArgs {
    project: PathBuf,
    #[arg(long, value_name = "NAME")]
    course: String,
    #[arg(long, value_name = "CODE")]
    control: String,
    #[arg(long)]
    layout_wide: bool,
    #[arg(long)]
    sheet: bool,
    #[arg(long, requires = "gap", allow_negative_numbers = true)]
    direction: Option<f64>,
    #[arg(long, requires = "direction", allow_negative_numbers = true)]
    gap: Option<f64>,
}

#[derive(Args)]
#[command(
    args_conflicts_with_subcommands = true,
    subcommand_precedence_over_arg = true
)]
struct DescriptionsArgs {
    #[command(subcommand)]
    command: Option<DescriptionsCommand>,
    /// Without a subcommand: the project to list.
    project: Option<PathBuf>,
    #[arg(long, value_name = "NAME")]
    course: Option<String>,
}

#[derive(Subcommand)]
enum DescriptionsCommand {
    List(DescriptionsListArgs),
    Set(DescriptionsSetArgs),
    Accept(DescriptionsAcceptArgs),
}

#[derive(Args)]
struct DescriptionsListArgs {
    project: PathBuf,
    #[arg(long, value_name = "NAME")]
    course: Option<String>,
}

#[derive(Args)]
struct DescriptionsSetArgs {
    project: PathBuf,
    #[arg(long, value_name = "NAME")]
    course: String,
    #[arg(long, value_name = "AT", allow_hyphen_values = true)]
    at: Option<String>,
    #[arg(long, value_enum)]
    fallback: Option<FallbackArg>,
    #[arg(long = "cell-mm", value_name = "MM", allow_negative_numbers = true)]
    cell_mm: Option<f64>,
    #[arg(long)]
    dry_run: bool,
}

#[derive(Args)]
struct DescriptionsAcceptArgs {
    project: PathBuf,
    #[arg(long, value_name = "NAME")]
    course: String,
    #[arg(long)]
    dry_run: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum FallbackArg {
    Warn,
    Omit,
    Back,
}

impl From<FallbackArg> for project::DescriptionFallback {
    fn from(f: FallbackArg) -> Self {
        match f {
            FallbackArg::Warn => project::DescriptionFallback::Warn,
            FallbackArg::Omit => project::DescriptionFallback::Omit,
            FallbackArg::Back => project::DescriptionFallback::Back,
        }
    }
}

#[derive(Args)]
struct MasksArgs {
    #[command(subcommand)]
    command: MasksCommand,
}

#[derive(Subcommand)]
enum MasksCommand {
    Window(WindowArgs),
    Corridor(CorridorArgs),
}

#[derive(Args)]
struct WindowArgs {
    project: PathBuf,
    #[arg(long, value_name = "NAME")]
    course: String,
    #[arg(long, value_name = "LIST|RANGE")]
    controls: Option<String>,
    #[arg(long, value_name = "MM", allow_negative_numbers = true)]
    radius: Option<f64>,
    #[arg(long = "radius-for", value_name = "CODE=MM")]
    radius_for: Vec<String>,
    #[arg(long, value_name = "MM", allow_negative_numbers = true)]
    gap: Option<f64>,
    #[arg(long)]
    no_start: bool,
    #[arg(long)]
    no_finish: bool,
    #[arg(long, value_name = "ID")]
    id: Option<String>,
    #[arg(long)]
    assign: bool,
}

#[derive(Args)]
struct CorridorArgs {
    project: PathBuf,
    #[arg(long, value_name = "X,Y;X,Y;…", allow_hyphen_values = true)]
    points: String,
    #[arg(long, value_name = "MM", allow_negative_numbers = true)]
    width: Option<f64>,
    #[arg(long, value_name = "ID")]
    id: Option<String>,
    #[arg(long, requires = "course")]
    assign: bool,
    #[arg(long, value_name = "NAME")]
    course: Option<String>,
}

#[derive(Clone, Copy, ValueEnum)]
enum PaperArg {
    A6,
    A5,
    A4,
    A3,
    A2,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum OrientationArg {
    Auto,
    Portrait,
    Landscape,
}

#[derive(Clone, Copy, ValueEnum)]
enum KindArg {
    Sprint,
    Schoolyard,
    Forest,
}

impl From<PaperArg> for Paper {
    fn from(p: PaperArg) -> Self {
        match p {
            PaperArg::A6 => Paper::A6,
            PaperArg::A5 => Paper::A5,
            PaperArg::A4 => Paper::A4,
            PaperArg::A3 => Paper::A3,
            PaperArg::A2 => Paper::A2,
        }
    }
}

impl From<OrientationArg> for Orientation {
    fn from(o: OrientationArg) -> Self {
        match o {
            OrientationArg::Auto => Orientation::Auto,
            OrientationArg::Portrait => Orientation::Portrait,
            OrientationArg::Landscape => Orientation::Landscape,
        }
    }
}

impl From<KindArg> for MapKind {
    fn from(k: KindArg) -> Self {
        match k {
            KindArg::Sprint => MapKind::Sprint,
            KindArg::Schoolyard => MapKind::Schoolyard,
            KindArg::Forest => MapKind::Forest,
        }
    }
}

/// A wrong command line found after clap parsed it, such as an unknown layout id: exit code 2.
#[derive(Debug)]
struct UsageError(String);

impl std::fmt::Display for UsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UsageError {}

/// Message arguments: `args!("name" => value, ...)`.
macro_rules! args {
    ($($name:literal => $value:expr),* $(,)?) => {{
        let mut a = FluentArgs::new();
        $(a.set($name, $value);)*
        a
    }};
}

// After `args!`, which it uses.
mod editor;
mod import_text;
mod mcp;
mod report;
// The self-update (ADR 0060); after `args!`, which its command uses.
mod update;

fn render(texts: &Texts, args: &RenderArgs) -> anyhow::Result<u8> {
    let map = read_map(texts, &args.map)?;
    // What the import of an OCAD file left out comes first, also when the kind cannot be told; an `.omap` has none.
    for note in ops::Notice::imports(&map) {
        eprintln!("{}", note.describe(texts).message);
    }
    let (kind, _) = ops::init::detect_kind(
        &map,
        &args.map,
        args.kind.map(MapKind::from),
        &mut |error| sidecar_note(texts, error),
    )
    .map_err(|e| op_error(texts, e))?;
    // The warning for a forest map needs the kind.
    if let Some(note) = ops::Notice::forest_symbols(&args.map, kind) {
        eprintln!("{}", note.describe(texts).message);
    }
    let parent = match args.out.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    if !parent.is_dir() {
        bail!(texts.get(
            "error-out-folder-missing",
            Some(&args!("path" => parent.display().to_string()))
        ));
    }
    if same_file(&args.map, &args.out) {
        bail!(texts.get(
            "error-out-is-map",
            Some(&args!("path" => args.map.display().to_string()))
        ));
    }
    // A training view leaves objects out of the map before it is drawn (ADR 0071); `render` has no layout, so no
    // north lines are generated and there is nothing else to switch off.
    let view = if args.view.is_empty() {
        freemapper_print::omap::View::default()
    } else {
        freemapper_print::omap::View::parse(&args.view.join("+")).map_err(|error| {
            op_error(
                texts,
                ops::OpError::BadView {
                    text: args.view.join("+"),
                    error,
                },
            )
        })?
    };
    let colours = freemapper_print::omap::SymbolColours::of(&map.symbol_set);
    let map = freemapper_print::sheet::without_view(std::borrow::Cow::Owned(map), &view, &colours)
        .into_owned();
    let options = PrintOptions {
        print_scale: args.scale,
        kind,
        paper: args.paper.into(),
        page_mm: None,
        orientation: args.orientation.into(),
        centre: None,
        show_sheet_objects: args.show_sheet_objects,
        frame_margin_mm: None,
    };
    let title = args
        .map
        .file_stem()
        .map_or_else(|| "map".into(), |s| s.to_string_lossy().into_owned());
    // Library errors keep their English text for now (ADR 0024); the lead-in is translated.
    let (pdf, report, footer_notes) = print_map(&map, &options, &title, sheet_lang(texts))
        .with_context(|| texts.plain("error-print"))?;
    freemapper_print::output::write_pdf_file(&args.out, &pdf)
        .map_err(|e| output_error(texts, &e))?;
    let mut lines = report_lines(
        texts,
        &report,
        args.paper,
        args.orientation,
        kind,
        map.georef.scale_denominator,
        &args.out,
    );
    // The footer notes go before the closing reminder.
    let reminder = lines.pop();
    lines.extend(footer_notes.iter().map(|n| render_note_line(texts, n)));
    lines.extend(reminder);
    for line in lines {
        eprintln!("{line}");
    }
    Ok(0)
}

/// The sheet language that goes with the program language: German for `de`, else English.
fn sheet_lang(texts: &Texts) -> SheetLang {
    if texts.lang().code() == "de" {
        SheetLang::De
    } else {
        SheetLang::En
    }
}

/// The message for a note about `render`'s footer. `render` has no layout and no passe-partout
/// to widen, so two notes get their own text.
fn render_note_line(texts: &Texts, note: &SheetNote) -> String {
    match note {
        SheetNote::FooterOverlapsMap { content } => texts.get(
            "note-render-footer-on-map",
            Some(&args!("content" => footer_content(*content))),
        ),
        SheetNote::CopyrightTruncated { total, shown, .. } => texts.get(
            "note-render-copyright-truncated",
            Some(&args!("total" => *total, "shown" => *shown)),
        ),
        other => sheet_note_line(texts, other),
    }
}

fn read_map(texts: &Texts, path: &Path) -> anyhow::Result<MapDocument> {
    ops::read_map(path).map_err(|e| op_error(texts, e))
}

/// `source`, with the text of a refusal of the OCAD reader in the program language where it is known (core words
/// them in English only).
fn localized_read_error(texts: &Texts, source: anyhow::Error) -> anyhow::Error {
    match source
        .downcast_ref::<freemapper_print::omap::OmapError>()
        .and_then(|e| import_text::read_error_text(texts, e))
    {
        Some(text) => anyhow!(text),
        None => source,
    }
}

/// The message for an op that stopped. A wrong command line, such as an unknown course, is a [`UsageError`]
/// (exit code 2).
fn op_error(texts: &Texts, err: ops::OpError) -> anyhow::Error {
    use ops::OpError as E;
    match err {
        E::LoadProject { path, source } => source.context(texts.get(
            "error-load-project",
            Some(&args!("path" => path.display().to_string())),
        )),
        // A rule of this program rather than a typo, so it is said in the user's language (ADR 0044).
        E::BasePartHidden { path, file, field } => anyhow!(texts.get(
            "error-base-part-hidden",
            Some(&args!("path" => file, "field" => field)),
        ))
        .context(texts.get(
            "error-load-project",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::ReadMap { path, source } => localized_read_error(texts, source).context(texts.get(
            "error-read-map",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::ReadFrames { path, source } => source.context(texts.get(
            "error-read-frames",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::Courses(source) => source.context(texts.plain("error-courses")),
        E::BadView { text, error } => {
            use freemapper_print::omap::ViewError;
            let (key, part) = match error {
                ViewError::UnknownName(part) => ("error-bad-view-name", part),
                ViewError::EmptyList(part) => ("error-bad-view-empty", part),
                ViewError::BadCode(part) => ("error-bad-view-code", part),
            };
            UsageError(texts.get(
                key,
                Some(&args!("part" => printable(&part), "view" => printable(&text))),
            ))
            .into()
        }
        E::UnknownLayout { id, known } => {
            let known: Vec<String> = known.iter().map(|id| printable(id)).collect();
            UsageError(texts.get(
                "error-unknown-layout",
                Some(&args!("id" => printable(&id), "known" => known.join(", "))),
            ))
            .into()
        }
        E::UnknownCourse { name, known } => UsageError(texts.get(
            "error-unknown-course",
            Some(&args!("name" => printable(&name), "known" => quoted_list(texts, &known))),
        ))
        .into(),
        E::Selection(err) => UsageError(selection_error(texts, &err)).into(),
        E::NeedsVariation {
            course,
            first_codes,
        } => UsageError(texts.get(
            "error-needs-variation",
            Some(&args!(
                "course" => printable(&course),
                "code" => printable(first_codes.first().map_or("A", String::as_str)),
                "codes" => code_list(&first_codes),
            )),
        ))
        .into(),
        E::SetVariations(err) => UsageError(set_variations_error(texts, &err)).into(),
        E::NothingChosen {
            course,
            count,
            first_codes,
        } => {
            let (count, saturated) = variation_count(count);
            UsageError(texts.get(
                "error-nothing-chosen",
                Some(&args!(
                    "course" => printable(&course),
                    "count" => count,
                    "saturated" => saturated,
                    "codes" => code_list(&first_codes),
                )),
            ))
            .into()
        }
        E::VariationChoice(notes) => {
            // The error line says "Error:" once; the notes, which start with it too, follow without it.
            let prefix = texts.get("error-line", Some(&args!("message" => "")));
            let lines: Vec<String> = notes
                .iter()
                .map(|n| {
                    let line = variation_note_line(texts, n);
                    match line.strip_prefix(prefix.as_str()) {
                        Some(rest) => rest.to_string(),
                        None => line,
                    }
                })
                .collect();
            anyhow!(texts.get(
                "error-variation-choice",
                Some(&args!("notes" => lines.join(" "))),
            ))
        }
        E::ExportNeedsCourseFile => UsageError(texts.plain("error-no-course-file")).into(),
        E::OutDirMissing { path } => anyhow!(texts.get(
            "error-out-dir-missing",
            Some(&args!("path" => path.display().to_string()))
        )),
        E::CreateFolder { path, source } => source.context(texts.get(
            "error-create-folder",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::Output(err) => output_error(texts, &err),
        E::Export(err) => export_error(texts, &err),
        E::ExportStopped { written } => anyhow!(texts.get(
            "error-export-stopped",
            Some(&args!("count" => written.len())),
        )),
        E::MasksNeedCourseFile => UsageError(texts.plain("error-masks-no-course-file")).into(),
        E::Build { error, course } => build_error(texts, error, &course),
        E::RadiusFor { text } => UsageError(texts.get(
            "error-masks-radius-for",
            Some(&args!("text" => printable(&text))),
        ))
        .into(),
        E::MasksMapScale => anyhow!(texts.plain("error-masks-map-scale")),
        E::MaskId => UsageError(texts.get(
            "error-masks-id",
            Some(&args!("max" => freemapper_print::mask::MAX_ID_CHARS.to_string())),
        ))
        .into(),
        E::MaskIdTaken { id } => {
            UsageError(texts.get("error-masks-id-taken", Some(&args!("id" => printable(&id)))))
                .into()
        }
        E::CourseHasMask { course, mask } => UsageError(texts.get(
            "error-masks-course-has-mask",
            Some(&args!("course" => printable(&course), "mask" => printable(&mask))),
        ))
        .into(),
        E::AssignmentInline { course, mask, new } => UsageError(texts.get(
            if new {
                "error-masks-assignments-inline"
            } else {
                "error-masks-assignment-inline"
            },
            Some(&args!("course" => printable(&course), "id" => printable(&mask))),
        ))
        .into(),
        E::Serve { source } => source.context(texts.plain("error-serve")),
        E::WriteFile { path, source } => source.context(texts.get(
            "error-write-file",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::LoadChangedMask { path, source } => source.context(texts.get(
            "error-load-changed-mask",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::MasksScales { scales } => {
            let scales: Vec<String> = scales.iter().map(|s| format!("1:{s}")).collect();
            UsageError(texts.get(
                "error-masks-scales",
                Some(&args!("scales" => join_and(texts, scales))),
            ))
            .into()
        }
        E::NumbersNeedCourseFile => UsageError(texts.plain("error-numbers-no-course-file")).into(),
        E::UnknownControl {
            course,
            control,
            known,
        } => {
            let known: Vec<String> = known.iter().map(|c| printable(c)).collect();
            UsageError(texts.get(
                "error-unknown-control",
                Some(&args!(
                    "course" => printable(&course),
                    "control" => printable(&control),
                    "known" => known.join(", "),
                )),
            ))
            .into()
        }
        E::NumbersExists { control, scope } => UsageError(texts.get(
            "error-numbers-exists",
            Some(&args!(
                "control" => printable(&control),
                "scope" => scope_text(texts, &scope),
            )),
        ))
        .into(),
        E::NumbersValue => UsageError(texts.get(
            "error-numbers-value",
            Some(&args!("max" => project::MAX_NUMBER_GAP_MM.to_string())),
        ))
        .into(),
        E::NumbersNoProposal { control, course } => UsageError(texts.get(
            "error-numbers-no-proposal",
            Some(&args!("control" => printable(&control), "course" => printable(&course))),
        ))
        .into(),
        E::NumbersLayoutConflict {
            control,
            layout,
            courses,
            course,
            direction,
            gap_mm,
        } => UsageError(texts.get(
            "error-numbers-layout-conflict",
            Some(&args!(
                "control" => printable(&control),
                "layout" => printable(&layout),
                "courses" => quoted_list(texts, &courses),
                "course" => printable(&course),
                "direction" => short_decimal(texts, direction, 1),
                "gap" => short_decimal(texts, gap_mm, 2),
            )),
        ))
        .into(),
        E::DescriptionsNeedCourseFile => {
            UsageError(texts.plain("error-descriptions-no-course-file")).into()
        }
        E::DescriptionCellValue => UsageError(texts.get(
            "error-descriptions-cell",
            Some(&args!(
                "min" => project::MIN_DESCRIPTION_CELL_MM.to_string(),
                "max" => project::MAX_DESCRIPTION_CELL_MM.to_string(),
            )),
        ))
        .into(),
        // A usage error like `numbers accept` without a proposal: the course has nothing to accept (ADR 0081).
        E::DescriptionNotAccepted { course, reason } => {
            use ops::descriptions::Refusal;
            UsageError(texts.get(
                match reason {
                    Refusal::NoRow => "error-descriptions-no-row",
                    Refusal::Fixed => "error-descriptions-fixed",
                    Refusal::NoSpot => "error-descriptions-no-spot",
                },
                Some(&args!("course" => printable(&course))),
            ))
            .into()
        }
        E::TitleControl => UsageError(texts.plain("error-title-control")).into(),
        E::KindUnknown => anyhow!(texts.plain("error-kind-unknown")),
        E::ProjectExists { path } => anyhow!(texts.get(
            "error-project-exists",
            Some(&args!("path" => path.display().to_string()))
        )),
        E::ReadCourses { path, source } => source.context(texts.get(
            "error-read-courses",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::AssignNeedsCourseFile => UsageError(texts.plain("error-assign-no-course-file")).into(),
        E::UpdateCoursesDiffer { given, project } => UsageError(texts.get(
            "error-update-courses-differ",
            Some(&args!(
                "given" => given.display().to_string(),
                "project" => project.display().to_string()
            )),
        ))
        .into(),
        E::UpdateCourseFileMissing { given, project } => UsageError(texts.get(
            "error-update-course-file-missing",
            Some(&args!(
                "given" => given.display().to_string(),
                "project" => project.display().to_string()
            )),
        ))
        .into(),
        E::UpdateChangedMeanwhile { path } => anyhow!(texts.get(
            "error-update-changed-meanwhile",
            Some(&args!("path" => path.display().to_string()))
        )),
        E::UpdateStopped {
            path,
            sources,
            layouts,
            assignments,
            cause,
        } => anyhow!(texts.get(
            "error-update-stopped",
            Some(&args!(
                "path" => path.display().to_string(),
                "sources" => if sources { "yes" } else { "no" },
                "layouts" => layouts,
                "assignments" => assignments,
                "cause" => format!("{:#}", op_error(texts, *cause)),
            )),
        )),
        E::UpdateNeedsCourseFile => UsageError(texts.plain("error-update-no-course-file")).into(),
        E::UnknownMask { id, known } => UsageError(if known.is_empty() {
            texts.get(
                "error-unknown-mask-none",
                Some(&args!("id" => printable(&id))),
            )
        } else {
            texts.get(
                "error-unknown-mask",
                Some(&args!("id" => printable(&id), "known" => quoted_list(texts, &known))),
            )
        })
        .into(),
        E::NotEditable { path, target } => {
            use project::EditTarget as T;
            let (id, name) = match &target {
                T::Layout(id) => ("error-not-editable-layout", id.as_str()),
                T::LayoutElements(id) => ("error-not-editable-elements", id.as_str()),
                T::SharedElements => ("error-not-editable-shared", ""),
                T::SourcesCourses => ("error-not-editable-sources", ""),
                T::Assignment(course) => ("error-not-editable-assignment", course.as_str()),
                T::DescriptionPlacement(course) => {
                    ("error-not-editable-description-placement", course.as_str())
                }
            };
            anyhow!(texts.get(
                id,
                Some(&args!("path" => path.display().to_string(), "name" => printable(name))),
            ))
        }
        E::EditProject { path, source } => anyhow::Error::new(source).context(texts.get(
            "error-edit-project",
            Some(&args!("path" => path.display().to_string())),
        )),
        E::AppendCorrection { path, source } => {
            // A file that no longer loads has been put back as it was.
            let lead_in = match source {
                project::ProjectError::Write { .. } => "error-write-file",
                _ => "error-load-changed-project",
            };
            anyhow::Error::new(source)
                .context(texts.get(lead_in, Some(&args!("path" => path.display().to_string()))))
        }
    }
}

/// Metres with the decimal separator of the language and no needless `.0`: `2.5`, `5`.
fn metres(texts: &Texts, value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        texts.decimal(&format!("{value}"))
    }
}

/// The note about a map's `freemapper.toml` that could not be read: the kind is inferred instead.
fn sidecar_note(texts: &Texts, error: &str) {
    eprintln!("{}", sidecar_note_line(texts, error));
}

fn sidecar_note_line(texts: &Texts, error: &str) -> String {
    texts.get("note-sidecar", Some(&args!("error" => printable(error))))
}

/// The comments `init` writes into the new project file for the map kind and the contour interval the starter
/// proposes.
fn init_comments(
    texts: &Texts,
    kind: MapKind,
    contour: Option<f64>,
    from_sidecar: bool,
) -> ops::init::FileComments {
    ops::init::FileComments {
        contour: match contour {
            Some(_) if from_sidecar => texts.plain("init-comment-contour-sidecar"),
            Some(_) => texts.get(
                "init-comment-contour",
                Some(&args!("kind" => texts.plain(kind_word_id(kind)))),
            ),
            None => texts.plain("init-comment-no-contour"),
        },
        footer: texts.plain("init-comment-footer"),
    }
}

/// The line `init` prints for a step while it works.
fn init_progress_line(texts: &Texts, progress: &ops::init::InitProgress<'_>) -> String {
    use ops::init::{InitProgress, KindSource};
    match progress {
        InitProgress::SidecarUnusable { error } => sidecar_note_line(texts, error),
        InitProgress::Kind { kind, source } => {
            let source_id = match source {
                KindSource::Given => "init-kind-flag",
                KindSource::Sidecar => "init-kind-sidecar",
                KindSource::Inferred => "init-kind-inferred",
            };
            texts.get(
                source_id,
                Some(&args!("kind" => texts.plain(kind_word_id(*kind)))),
            )
        }
        InitProgress::CoursesRead { path, count } => texts.get(
            "init-courses-read",
            // As the project file names it: relative to the project folder.
            Some(&args!(
                "path" => path.display().to_string(),
                "count" => *count,
            )),
        ),
        InitProgress::Fitting { scale } => {
            texts.get("init-fitting", Some(&args!("scale" => scale.to_string())))
        }
    }
}

/// `init`: writes a starter project file and says what it holds: the layouts (per print scale with a course
/// file), whether the map fits, where the kind and the contour interval came from, and what to do next.
fn init(texts: &Texts, args: &InitArgs) -> anyhow::Result<u8> {
    if args.update {
        return init_update(texts, args);
    }
    if args.dry_run {
        return Err(UsageError(texts.plain("error-init-dry-run-needs-update")).into());
    }
    let result = ops::init::init(
        &ops::init::InitArgs {
            folder: args.folder.clone(),
            // clap requires `--map` without `--update`.
            map: args
                .map
                .clone()
                .expect("--map is required without --update"),
            title: args.title.clone(),
            kind: args.kind.map(MapKind::from),
            courses: args.courses.clone(),
            sheet_lang: sheet_lang(texts),
        },
        &|kind, contour, from_sidecar| init_comments(texts, kind, contour, from_sidecar),
        &mut |progress| eprintln!("{}", init_progress_line(texts, &progress)),
    )
    .map_err(|e| op_error(texts, e))?;
    for line in init_written_lines(texts, &result) {
        eprintln!("{line}");
    }
    Ok(0)
}

/// `init --update`: adds the layouts and assignments the course file has new, and says what it did. The report
/// goes to stdout, the progress lines to stderr, as for `init`.
fn init_update(texts: &Texts, args: &InitArgs) -> anyhow::Result<u8> {
    let result = ops::init::update(
        &ops::init::UpdateArgs {
            project: args.folder.clone(),
            courses: args.courses.clone(),
            dry_run: args.dry_run,
            sheet_lang: sheet_lang(texts),
        },
        &mut |progress| eprintln!("{}", init_progress_line(texts, &progress)),
    )
    .map_err(|e| op_error(texts, e))?;
    for line in update_lines(texts, &result, args.dry_run) {
        println!("{line}");
    }
    Ok(0)
}

/// The lines `init --update` prints: layouts and assignments added (or that would be), the courses present
/// already, stale entries as information.
fn update_lines(texts: &Texts, result: &ops::init::UpdateResult, dry_run: bool) -> Vec<String> {
    use ops::init::StaleEntry;
    let mut lines = Vec::new();
    for layout in &result.layouts_added {
        lines.push(texts.get(
            if dry_run {
                "update-layout-would-add"
            } else {
                "update-layout-added"
            },
            Some(&args!(
                "layout" => printable(&layout.id),
                "scale" => layout.print_scale.to_string(),
                "paper" => paper_name(layout.paper),
                "margin" => metres(texts, layout.margin_mm),
            )),
        ));
        if !layout.fits {
            lines.push(texts.get(
                "init-courses-no-fit",
                Some(&args!(
                    "scale" => layout.print_scale.to_string(),
                    "layout" => printable(&layout.id),
                )),
            ));
        }
    }
    if let Some(courses) = &result.sources_added {
        lines.push(texts.get(
            if dry_run {
                "update-sources-would-add"
            } else {
                "update-sources-added"
            },
            Some(&args!("path" => printable(&courses.display().to_string()))),
        ));
    }
    for ops::init::AssignmentAdded { course, layout } in &result.assignments_added {
        lines.push(texts.get(
            if dry_run {
                "update-would-assign"
            } else {
                "update-assigned"
            },
            Some(&args!(
                "course" => printable(course),
                "layout" => printable(layout),
            )),
        ));
    }
    if result.present > 0 {
        lines.push(texts.get("update-present", Some(&args!("count" => result.present))));
    }
    for entry in &result.stale {
        lines.push(match entry {
            StaleEntry::NoCourse { course } => texts.get(
                "update-stale-no-course",
                Some(&args!("course" => printable(course))),
            ),
            StaleEntry::ScaleDiffers {
                course,
                layout,
                layout_scale,
                file_scale,
            } => texts.get(
                "update-stale-scale",
                Some(&args!(
                    "course" => printable(course),
                    "layout" => printable(layout),
                    "layout_scale" => layout_scale.to_string(),
                    "file_scale" => file_scale.to_string(),
                )),
            ),
        });
    }
    if result.layouts_added.is_empty()
        && result.assignments_added.is_empty()
        && result.sources_added.is_none()
    {
        lines.push(texts.plain("update-nothing-new"));
    } else if dry_run {
        lines.push(texts.plain("update-dry-run"));
    } else {
        lines.push(texts.get(
            "init-next",
            Some(&args!("path" => result.path.display().to_string())),
        ));
    }
    lines
}

/// The lines `init` prints after it wrote the file.
fn init_written_lines(texts: &Texts, result: &ops::init::InitResult) -> Vec<String> {
    let mut lines = Vec::new();
    let path = result.path.display().to_string();
    let kind_word = texts.plain(kind_word_id(result.kind));
    let map_scale = result.map_scale;
    match &result.course_file {
        None => {
            let layout = &result.layouts[0];
            lines.push(texts.get(
                "init-written",
                Some(&args!(
                    "path" => path.clone(),
                    "layout" => layout.id.clone(),
                    "paper" => paper_name(layout.paper),
                    "margin" => metres(texts, layout.margin_mm),
                    "scale" => map_scale.to_string(),
                    "kind" => kind_word.clone(),
                )),
            ));
            if !result.fits() {
                lines.push(texts.get(
                    "init-no-fit",
                    Some(&args!("scale" => map_scale.to_string())),
                ));
                lines.extend(result.check.iter().flat_map(|c| check_lines(texts, c)));
            }
        }
        Some(courses) => lines.extend(course_init_lines(texts, result, courses, &path, &kind_word)),
    }
    lines.push(match result.contour_interval_m {
        Some(value) if result.contour_from_sidecar => texts.get(
            "init-contour-sidecar-hint",
            Some(&args!("value" => metres(texts, value))),
        ),
        Some(value) => texts.get(
            "init-contour-hint",
            Some(&args!("value" => metres(texts, value), "kind" => kind_word)),
        ),
        None => texts.plain("init-no-contour-hint"),
    });
    if !result.frame_layouts.is_empty() {
        lines.push(texts.get(
            "init-frames",
            Some(&args!(
                "count" => result.frame_layouts.len(),
                "layouts" => result.frame_layouts.join(", "),
            )),
        ));
    }
    let next = if result.fits() {
        "init-next"
    } else {
        "init-next-with-notes"
    };
    lines.push(texts.get(next, Some(&args!("path" => path))));
    lines
}

/// The lines `init --courses` prints after it wrote the file: what was written, each layout with its
/// courses, where the scales and the description box came from.
fn course_init_lines(
    texts: &Texts,
    result: &ops::init::InitResult,
    courses: &ops::init::InitCourses,
    path: &str,
    kind_word: &str,
) -> Vec<String> {
    let mut lines = vec![texts.get(
        "init-written-courses",
        Some(&args!(
            "path" => path.to_string(),
            "layouts" => result.layouts.len(),
            "assignments" => result.assignments,
            "kind" => kind_word.to_string(),
        )),
    )];
    for layout in &result.layouts {
        lines.push(texts.get(
            "init-courses-layout",
            Some(&args!(
                "layout" => printable(&layout.id),
                "scale" => layout.print_scale.to_string(),
                "paper" => paper_name(layout.paper),
                "margin" => metres(texts, layout.margin_mm),
                "courses" => quoted_list(texts, &layout.courses),
            )),
        ));
        if !layout.fits {
            lines.push(texts.get(
                "init-courses-no-fit",
                Some(&args!(
                    "scale" => layout.print_scale.to_string(),
                    "layout" => printable(&layout.id),
                )),
            ));
        }
    }
    let scales_id = if courses.iof {
        "init-courses-scales-iof"
    } else {
        "init-courses-scales-ppen"
    };
    lines.push(texts.get(
        scales_id,
        Some(&args!("scale" => result.map_scale.to_string())),
    ));
    if !courses.iof {
        lines.push(texts.plain("init-courses-description-box"));
    }
    lines.push(texts.plain("init-courses-crop"));
    lines
}

/// `numbers accept`: appends a number correction to the project file (ADR 0025, addendum).
fn numbers_accept(texts: &Texts, args: &AcceptArgs) -> anyhow::Result<u8> {
    use ops::numbers::AcceptScope;
    let result = ops::numbers::accept(&ops::numbers::AcceptArgs {
        project: args.project.clone(),
        course: args.course.clone(),
        control: args.control.clone(),
        // clap takes exactly one of `--sheet` and `--layout-wide`.
        scope: if args.sheet {
            AcceptScope::Sheet
        } else {
            AcceptScope::Layout
        },
        // clap takes `--direction` and `--gap` only together.
        position: args.direction.zip(args.gap),
    })
    .map_err(|e| op_error(texts, e))?;
    eprintln!("{}", numbers_accepted_line(texts, &result));
    Ok(0)
}

/// What `numbers accept` says after it wrote the correction.
fn numbers_accepted_line(texts: &Texts, result: &ops::numbers::AcceptResult) -> String {
    texts.get(
        "numbers-accepted",
        Some(&args!(
            "control" => printable(&result.control),
            "scope" => scope_text(texts, &result.scope),
            "path" => result.path.display().to_string(),
            "direction" => short_decimal(texts, result.direction, 1),
            "gap" => short_decimal(texts, result.gap_mm, 2),
        )),
    )
}

/// "for course "A"", "for layout a4": the scope of a number correction.
fn scope_text(texts: &Texts, scope: &ops::numbers::Scope) -> String {
    match scope {
        ops::numbers::Scope::Course(name) => texts.get(
            "stale-scope-course",
            Some(&args!("name" => printable(name))),
        ),
        ops::numbers::Scope::Layout(name) => texts.get(
            "stale-scope-layout",
            Some(&args!("name" => printable(name))),
        ),
    }
}

/// `descriptions`: lists the description boxes, or sets or accepts a placement row.
fn descriptions(texts: &Texts, args: DescriptionsArgs) -> anyhow::Result<u8> {
    match args.command {
        None => {
            let project = args
                .project
                .ok_or_else(|| UsageError(texts.plain("error-descriptions-no-project")))?;
            descriptions_list(
                texts,
                &DescriptionsListArgs {
                    project,
                    course: args.course,
                },
            )
        }
        Some(DescriptionsCommand::List(list)) => descriptions_list(texts, &list),
        Some(DescriptionsCommand::Set(set)) => descriptions_set(texts, &set),
        Some(DescriptionsCommand::Accept(accept)) => {
            let result = ops::descriptions::accept(&accept.project, &accept.course, accept.dry_run)
                .map_err(|e| op_error(texts, e))?;
            eprintln!("{}", description_set_line(texts, &result, true));
            Ok(0)
        }
    }
}

fn descriptions_list(texts: &Texts, args: &DescriptionsListArgs) -> anyhow::Result<u8> {
    let lines = ops::descriptions::list(&args.project, args.course.clone())
        .map_err(|e| op_error(texts, e))?;
    for line in &lines {
        println!("{}", description_line(texts, line));
        for note in &line.notes {
            println!("{}", note.describe(texts).message);
        }
    }
    Ok(0)
}

fn descriptions_set(texts: &Texts, args: &DescriptionsSetArgs) -> anyhow::Result<u8> {
    let at = match &args.at {
        Some(text) => Some(ops::descriptions::parse_at(text).ok_or_else(|| {
            UsageError(texts.get(
                "error-descriptions-at",
                Some(&args!("text" => printable(text))),
            ))
        })?),
        None => None,
    };
    let result = ops::descriptions::set(&ops::descriptions::DescriptionArgs {
        project: args.project.clone(),
        course: args.course.clone(),
        at,
        fallback: args.fallback.map(Into::into),
        cell_mm: args.cell_mm,
        dry_run: args.dry_run,
    })
    .map_err(|e| op_error(texts, e))?;
    eprintln!("{}", description_set_line(texts, &result, false));
    Ok(0)
}

/// The words of a serde-named value: `top_left`, `map_frame`, `omit`.
fn token(value: &impl serde::Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => s,
        _ => String::new(),
    }
}

/// "automatic, fallback warn, start cell 5 mm": the keys of a placement row.
fn description_row_text(texts: &Texts, row: &project::DescriptionPlacement) -> String {
    let at = match &row.at {
        project::DescriptionAt::Auto => texts.plain("descriptions-at-auto"),
        project::DescriptionAt::Fixed(a) => texts.get(
            "descriptions-at-fixed",
            Some(&args!(
                "corner" => token(&a.corner),
                "to" => token(&a.to),
                "x" => short_decimal(texts, a.offset_mm[0], 3),
                "y" => short_decimal(texts, a.offset_mm[1], 3),
            )),
        ),
    };
    let cell = row.cell_mm.map_or_else(String::new, |c| {
        texts.get(
            "descriptions-row-cell",
            Some(&args!("cell" => short_decimal(texts, c, 3))),
        )
    });
    texts.get(
        "descriptions-row",
        Some(&args!("at" => at, "fallback" => token(&row.fallback), "cell" => cell)),
    )
}

/// What `descriptions set` and `accept` say after the row is written, or would be.
fn description_set_line(
    texts: &Texts,
    result: &ops::descriptions::DescriptionSet,
    accepted: bool,
) -> String {
    use ops::descriptions::Change;
    let id = match (result.dry_run, accepted, result.change) {
        (true, _, Change::Added) => "descriptions-dry-run-added",
        (true, _, Change::Changed) => "descriptions-dry-run-changed",
        (true, _, Change::Unchanged) => "descriptions-dry-run-unchanged",
        (false, true, _) => "descriptions-accepted",
        (false, false, Change::Added) => "descriptions-added",
        (false, false, Change::Changed) => "descriptions-changed",
        (false, false, Change::Unchanged) => "descriptions-unchanged",
    };
    texts.get(
        id,
        Some(&args!(
            "course" => printable(&result.row.course),
            "path" => result.path.display().to_string(),
            "row" => description_row_text(texts, &result.row),
        )),
    )
}

/// The line of `descriptions` for one course: its row (or that the layout decides) and where the box went, with
/// the facts MCP `list_descriptions` returns.
fn description_line(texts: &Texts, line: &ops::descriptions::DescriptionLine) -> String {
    let course = printable(&line.course);
    let Some(row) = &line.row else {
        return texts.get("descriptions-line-no-row", Some(&args!("course" => course)));
    };
    let mode = description_row_text(texts, row);
    match &line.placed {
        Some(p) => {
            let r = p.rect_mm;
            texts.get(
                if p.fallback {
                    "descriptions-line-box-warn"
                } else {
                    "descriptions-line-box"
                },
                Some(&args!(
                    "course" => course,
                    "mode" => mode,
                    "x" => short_decimal(texts, r.x, 3),
                    "y" => short_decimal(texts, r.y, 3),
                    "width" => short_decimal(texts, r.width, 3),
                    "height" => short_decimal(texts, r.height, 3),
                    "cell" => short_decimal(texts, p.cell_mm, 3),
                )),
            )
        }
        None => texts.get(
            "descriptions-line-no-box",
            Some(&args!("course" => course, "mode" => mode)),
        ),
    }
}

/// The message for a mask that could not be built: a usage error (exit 2).
fn build_error(texts: &Texts, err: BuildError, course: &str) -> anyhow::Error {
    let point = |p: [f64; 2]| {
        args!(
            "x" => short_decimal(texts, p[0], 3),
            "y" => short_decimal(texts, p[1], 3),
        )
    };
    let (id, a) = match err {
        BuildError::SizeOutOfRange { value } => (
            "error-masks-size",
            args!(
                "value" => if value.is_finite() { short_decimal(texts, value, 3) } else { value.to_string() },
                "min" => short_decimal(texts, mask_build::MIN_SIZE_MM, 1),
                "max" => short_decimal(texts, mask_build::MAX_SIZE_MM, 1),
            ),
        ),
        BuildError::WindowsTooClose {
            first,
            second,
            distance_mm,
            gap_mm,
            max_gap_mm,
        } => {
            // What to leave out: the start or the finish by its option, a control by the selection.
            let leave = match (&first, &second) {
                (StopName::Start(_), StopName::Finish(_)) => "start-finish",
                (StopName::Start(_), _) => "start",
                (_, StopName::Finish(_)) => "finish",
                _ => "controls",
            };
            (
                "error-masks-windows-too-close",
                args!(
                    "stops" => stops_phrase(texts, &[first, second], false),
                    "distance" => short_decimal(texts, distance_mm, 2),
                    "gap" => short_decimal(texts, gap_mm, 2),
                    "min" => short_decimal(texts, mask_build::MIN_WINDOW_RADIUS_MM, 1),
                    "leave" => leave,
                    "max_gap" => max_gap_mm.map_or_else(|| "none".to_string(), |g| short_decimal(texts, g, 1)),
                ),
            )
        }
        BuildError::BadSelection { text } => {
            ("error-masks-selection", args!("text" => printable(&text)))
        }
        BuildError::UnknownControl { code, known } => (
            "error-unknown-control",
            args!(
                "course" => printable(course),
                "control" => printable(&code),
                "known" => stops_with_codes(texts, &known),
            ),
        ),
        BuildError::RangeOutOfCourse { from, to, count } => (
            "error-masks-range",
            args!(
                "course" => printable(course),
                "from" => from.to_string(),
                "to" => to.to_string(),
                "count" => count,
            ),
        ),
        BuildError::RadiusForUnselected { code } => (
            "error-masks-radius-unselected",
            args!("control" => printable(&code)),
        ),
        BuildError::NoControls => (
            "error-masks-no-controls",
            args!("course" => printable(course)),
        ),
        BuildError::NoPosition { code } => (
            "error-masks-no-position",
            args!("control" => printable(&code)),
        ),
        BuildError::TooManyPoints => (
            "error-masks-too-many-points",
            args!("max" => freemapper_print::mask::MAX_TOTAL_POINTS.to_string()),
        ),
        BuildError::BadPoints { text } => ("error-masks-points", args!("text" => printable(&text))),
        BuildError::TooFewPoints => ("error-masks-too-few-points", FluentArgs::new()),
        BuildError::TooManyCorridorPoints => (
            "error-masks-too-many-corridor-points",
            args!("max" => mask_build::MAX_CORRIDOR_POINTS.to_string()),
        ),
        BuildError::PointOutOfReach { at } => ("error-masks-point-out-of-reach", point(at)),
        BuildError::SharpTurn { at } => ("error-masks-sharp-turn", point(at)),
        BuildError::SelfIntersecting { near } => ("error-masks-self-intersecting", point(near)),
        BuildError::Invalid(problem) => (
            "error-masks-invalid",
            args!("problem" => problem.to_string()),
        ),
    };
    UsageError(texts.get(id, Some(&a))).into()
}

/// The closing lines after a mask is written: who prints with it, and `check`.
fn mask_written_lines(
    texts: &Texts,
    id: &str,
    assigned: Option<&ops::masks::Assigned>,
) -> [String; 2] {
    [
        match assigned {
            Some(a) => texts.get(
                "masks-assigned",
                Some(&args!("course" => printable(&a.course), "layout" => printable(&a.layout))),
            ),
            None => texts.get("masks-not-assigned", Some(&args!("id" => printable(id)))),
        },
        texts.plain("masks-run-check"),
    ]
}

/// `masks window`: appends a mask with circular windows around the controls of a course (ADR 0047).
fn masks_window(texts: &Texts, args: &WindowArgs) -> anyhow::Result<u8> {
    let result = ops::masks::window(
        &ops::masks::WindowArgs {
            project: args.project.clone(),
            course: args.course.clone(),
            controls: args.controls.clone(),
            radius_mm: args.radius,
            radius_for: args.radius_for.clone(),
            gap_mm: args.gap,
            no_start: args.no_start,
            no_finish: args.no_finish,
            id: args.id.clone(),
            assign: args.assign,
        },
        &|r| window_comment(texts, r),
    )
    .map_err(|e| op_error(texts, e))?;
    for line in window_written_lines(texts, &result) {
        eprintln!("{line}");
    }
    Ok(0)
}

/// The comment written above a window mask.
fn window_comment(texts: &Texts, r: &ops::masks::WindowResult) -> String {
    let mut comment = texts.get("masks-window-comment", Some(&window_summary(texts, r)));
    for line in own_radius_lines(texts, r)
        .into_iter()
        .chain(reduced_lines(texts, r))
    {
        comment.push('\n');
        comment.push_str(&line);
    }
    comment
}

/// What `masks window` says after it wrote the mask.
fn window_written_lines(texts: &Texts, result: &ops::masks::WindowResult) -> Vec<String> {
    let mut summary = window_summary(texts, result);
    summary.set("path", result.path.display().to_string());
    let mut lines = vec![texts.get("masks-window-written", Some(&summary))];
    lines.extend(own_radius_lines(texts, result));
    lines.extend(reduced_lines(texts, result));
    if let Some(which) = result.without_window {
        let which = match which {
            ops::masks::StartFinish::Both => "both",
            ops::masks::StartFinish::Start => "start",
            ops::masks::StartFinish::Finish => "finish",
        };
        lines.push(texts.get("masks-no-start-finish", Some(&args!("which" => which))));
    }
    lines.extend(mask_written_lines(
        texts,
        &result.id,
        result.assigned.as_ref(),
    ));
    lines
}

/// The arguments of the messages about a window mask: id, number of windows, the stops, course, radius, gap and
/// print scale.
fn window_summary<'a>(texts: &Texts, r: &ops::masks::WindowResult) -> FluentArgs<'a> {
    args!(
        "id" => printable(&r.id),
        "count" => r.windows.len(),
        "controls" => stops_phrase(texts, &r.windows, true),
        "course" => printable(&r.course),
        "radius" => short_decimal(texts, r.radius_mm, 2),
        "gap" => short_decimal(texts, r.gap_mm, 2),
        "scale" => r.print_scale.to_string(),
    )
}

/// One line per window asked for with a radius other than the default. A window the gap made smaller has its
/// line from [`reduced_lines`] instead.
fn own_radius_lines(texts: &Texts, r: &ops::masks::WindowResult) -> Vec<String> {
    r.own_radius
        .iter()
        .filter(|w| !r.reduced.iter().any(|x| x.stop == w.stop))
        .map(|w| {
            texts.get(
                "masks-window-radius-for",
                Some(&args!(
                    "kind" => stop_kind(&w.stop),
                    "control" => printable(w.stop.code()),
                    "radius" => short_decimal(texts, w.radius_mm, 2),
                )),
            )
        })
        .collect()
}

/// One line per window the gap made smaller than asked (ADR 0063).
fn reduced_lines(texts: &Texts, r: &ops::masks::WindowResult) -> Vec<String> {
    r.reduced
        .iter()
        .map(|w| {
            texts.get(
                "masks-window-reduced",
                Some(&args!(
                    "kind" => stop_kind(&w.stop),
                    "control" => printable(w.stop.code()),
                    "radius" => short_decimal(texts, w.radius_mm, 2),
                    "requested" => short_decimal(texts, w.requested_mm, 2),
                )),
            )
        })
        .collect()
}

/// `start`, `finish` or `control`: a selector for the messages that name a stop by kind.
fn stop_kind(stop: &StopName) -> &'static str {
    match stop {
        StopName::Start(_) => "start",
        StopName::Control(_) => "control",
        StopName::Finish(_) => "finish",
    }
}

/// `stops` (course order) as a phrase in the user's language (ruling R13): the start and the finish by kind, the
/// controls between them by code, those next to each other in one group ("controls 31, 32 and 33"). `accusative`
/// picks the German article for an object ("um den Start").
fn stops_phrase(texts: &Texts, stops: &[StopName], accusative: bool) -> String {
    let mut items: Vec<String> = Vec::new();
    let mut group: Vec<String> = Vec::new();
    let flush = |group: &mut Vec<String>, items: &mut Vec<String>| {
        if !group.is_empty() {
            let count = group.len();
            let codes = join_and(texts, std::mem::take(group));
            items.push(texts.get(
                "stop-controls",
                Some(&args!("codes" => codes, "count" => count)),
            ));
        }
    };
    for stop in stops {
        match stop {
            StopName::Control(code) => group.push(printable(code)),
            other => {
                flush(&mut group, &mut items);
                let id = match (other, accusative) {
                    (StopName::Start(_), false) => "stop-start",
                    (StopName::Start(_), true) => "stop-start-acc",
                    _ => "stop-finish",
                };
                items.push(texts.plain(id));
            }
        }
    }
    flush(&mut group, &mut items);
    join_and(texts, items)
}

/// `stops` as a list of the codes the user can type, the start and the finish with their kind: "31, 32, start
/// (STA1) and finish (FIN1)".
fn stops_with_codes(texts: &Texts, stops: &[StopName]) -> String {
    let items = stops
        .iter()
        .map(|stop| match stop {
            StopName::Control(code) => printable(code),
            StopName::Start(code) => {
                texts.get("stop-start-code", Some(&args!("code" => printable(code))))
            }
            StopName::Finish(code) => {
                texts.get("stop-finish-code", Some(&args!("code" => printable(code))))
            }
        })
        .collect();
    join_and(texts, items)
}

/// `masks corridor`: appends a mask with a corridor along the polyline the user gives (ADR 0047).
fn masks_corridor(texts: &Texts, args: &CorridorArgs) -> anyhow::Result<u8> {
    let result = ops::masks::corridor(
        &ops::masks::CorridorArgs {
            project: args.project.clone(),
            points: args.points.clone(),
            width_mm: args.width,
            id: args.id.clone(),
            assign: args.assign,
            course: args.course.clone(),
        },
        &|r| corridor_comment(texts, r),
    )
    .map_err(|e| op_error(texts, e))?;
    for line in corridor_written_lines(texts, &result) {
        eprintln!("{line}");
    }
    Ok(0)
}

/// The comment written above a corridor mask.
fn corridor_comment(texts: &Texts, r: &ops::masks::CorridorResult) -> String {
    // The points as read, so that the command can be run again from the comment.
    let written: Vec<String> = r.points.iter().map(|[x, y]| format!("{x},{y}")).collect();
    format!(
        "{}\n--points \"{}\"",
        texts.get("masks-corridor-comment", Some(&corridor_summary(texts, r))),
        written.join(";")
    )
}

/// What `masks corridor` says after it wrote the mask.
fn corridor_written_lines(texts: &Texts, result: &ops::masks::CorridorResult) -> Vec<String> {
    let mut summary = corridor_summary(texts, result);
    summary.set("path", result.path.display().to_string());
    let mut lines = vec![texts.get("masks-corridor-written", Some(&summary))];
    lines.extend(mask_written_lines(
        texts,
        &result.id,
        result.assigned.as_ref(),
    ));
    lines
}

/// The arguments of the messages about a corridor mask: id, number of points, width and print scale.
fn corridor_summary<'a>(texts: &Texts, r: &ops::masks::CorridorResult) -> FluentArgs<'a> {
    args!(
        "id" => printable(&r.id),
        "count" => r.points.len(),
        "width" => short_decimal(texts, r.width_mm, 2),
        "scale" => r.print_scale.to_string(),
    )
}

/// The lines about one sheet: the first line (message `id` with `keys`, the page size, scales and factors), then
/// its notes.
fn sheet_lines(
    texts: &Texts,
    id: &str,
    keys: &[(&'static str, String)],
    sheet: &ops::Sheet,
) -> Vec<String> {
    let mut lines = vec![summary_line(texts, id, keys, &sheet.print, sheet.map_scale)];
    lines.extend(sheet.notes.iter().map(|n| n.describe(texts).message));
    lines
}

/// What `check` prints for one sheet. A sheet that cannot be drawn gives its error line.
fn check_lines(texts: &Texts, sheet: &ops::check::SheetCheck) -> Vec<String> {
    match sheet {
        ops::check::SheetCheck::Drawn(s) => match &s.course {
            Some(course) => sheet_lines(
                texts,
                "check-course-summary",
                &[
                    ("course", printable(course)),
                    ("layout", printable(&s.layout)),
                ],
                s,
            ),
            None => sheet_lines(
                texts,
                "check-summary",
                &[("layout", printable(&s.layout))],
                s,
            ),
        },
        ops::check::SheetCheck::Failed { error, .. } => vec![error.describe(texts).message],
    }
}

/// Prints `value` as the one JSON document of `--json` on stdout.
fn print_json<T: serde::Serialize>(value: &T) -> anyhow::Result<()> {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, value)?;
    writeln!(out)?;
    out.flush()?;
    Ok(())
}

/// Prints the lines of `sheets` and returns how many of them need a look.
fn print_checks(texts: &Texts, sheets: &[ops::check::SheetCheck]) -> usize {
    let mut with_notes = 0;
    for sheet in sheets {
        for line in check_lines(texts, sheet) {
            eprintln!("{line}");
        }
        with_notes += usize::from(sheet.needs_attention());
    }
    with_notes
}

/// `frames`: one layout per paper frame of the map that no layout prints yet (ADR 0079).
fn frames(texts: &Texts, args: &FramesArgs) -> anyhow::Result<u8> {
    let result = ops::frames::frames(&ops::frames::FramesArgs {
        project: args.project.clone(),
        dry_run: args.dry_run,
    })
    .map_err(|e| op_error(texts, e))?;
    if result.found == 0 && result.skipped == 0 {
        eprintln!("{}", texts.plain("frames-none"));
        return Ok(0);
    }
    for layout in &result.added {
        let page = layout.portrait_mm();
        eprintln!(
            "{}",
            texts.get(
                if args.dry_run {
                    "frames-would-add"
                } else {
                    "frames-added"
                },
                Some(&args!(
                    "layout" => layout.id.clone(),
                    "width" => page.0,
                    "height" => page.1,
                    "scale" => result.map_scale,
                )),
            )
        );
    }
    if !result.present.is_empty() {
        eprintln!(
            "{}",
            texts.get(
                "frames-present",
                Some(&args!("layouts" => result.present.join(", "))),
            )
        );
    }
    if result.skipped > 0 {
        eprintln!(
            "{}",
            texts.get("frames-skipped", Some(&args!("count" => result.skipped)))
        );
    }
    Ok(0)
}

/// The document of `check --json`: the whole result, with no limit on the lists (the MCP server cuts at 200).
fn check_document(
    texts: &Texts,
    result: &ops::check::CheckResult,
) -> report::Versioned<report::CheckOut> {
    report::Versioned::new(report::check_out(
        texts,
        result,
        report::NO_LIMIT,
        report::NO_LIMIT,
    ))
}

/// The document of `export --json`, without limits.
fn export_document(
    texts: &Texts,
    result: &ops::export::ExportResult,
) -> report::Versioned<report::ExportOut> {
    report::Versioned::new(report::export_out(
        texts,
        result,
        report::NO_LIMIT,
        report::NO_LIMIT,
    ))
}

/// Whether the command writes a JSON document to stdout. Then nothing else may go there, the update report
/// included.
fn owns_stdout(command: &Commands) -> bool {
    matches!(command, Commands::Check(a) if a.json)
        || matches!(command, Commands::Export(a) if a.json)
}

/// `check`: without a course file every layout; with one, the notes of the file once, then every course on its
/// layout, then every layout sheet without a course, as `export --layout` writes it (ruling R40). Exit code 1
/// when the file, a course or a layout sheet has notes that count.
fn check(texts: &Texts, args: &CheckArgs) -> anyhow::Result<u8> {
    let result = ops::check::check(&ops::check::CheckArgs {
        project: args.project.clone(),
    })
    .map_err(|e| op_error(texts, e))?;
    if args.json {
        let doc = check_document(texts, &result);
        let needs_attention = doc.body.needs_attention;
        print_json(&doc)?;
        return Ok(u8::from(needs_attention));
    }
    for note in &result.map_file {
        eprintln!("{}", note.describe(texts).message);
    }
    let map_notes = result.map_file_needs_attention();
    let Some(file_notes) = &result.course_file else {
        let total = result.layouts.len();
        let with_notes = print_checks(texts, &result.layouts);
        if map_notes {
            eprintln!("{}", texts.plain("check-map-file-notes"));
        }
        if with_notes == 0 && !map_notes {
            // Info notes of the map file do not count, but "no notes" would follow them as a contradiction.
            let id = if result.map_file.is_empty() {
                "check-clean"
            } else {
                "check-clean-info-only"
            };
            eprintln!("{}", texts.get(id, Some(&args!("count" => total))));
            return Ok(0);
        }
        if with_notes == 0 {
            return Ok(1);
        }
        eprintln!(
            "{}",
            texts.get(
                "check-with-notes",
                Some(&args!("count" => with_notes, "total" => total))
            )
        );
        return Ok(1);
    };
    for note in file_notes {
        eprintln!("{}", note.describe(texts).message);
    }
    for line in variation_lines(texts, &result.variations) {
        eprintln!("{line}");
    }
    let file_notes = result.course_file_needs_attention();
    let total = result.courses.len();
    let with_notes = print_checks(texts, &result.courses);
    let layouts = result.layouts.len();
    let layouts_with_notes = print_checks(texts, &result.layouts);
    if file_notes {
        eprintln!("{}", texts.plain("check-course-file-notes"));
    }
    if map_notes {
        eprintln!("{}", texts.plain("check-map-file-notes"));
    }
    if with_notes == 0 && layouts_with_notes == 0 && !file_notes && !map_notes {
        let id = if result.map_file.is_empty() {
            "check-courses-clean"
        } else {
            "check-courses-clean-info-only"
        };
        eprintln!(
            "{}",
            texts.get(id, Some(&args!("count" => total, "layouts" => layouts)))
        );
        Ok(0)
    } else if with_notes == 0 && layouts_with_notes == 0 && !file_notes {
        // Only the map file has notes; the line above says so, and "0 of N courses" would contradict it.
        Ok(1)
    } else {
        eprintln!(
            "{}",
            texts.get(
                "check-courses-with-notes",
                Some(&args!(
                    "count" => with_notes,
                    "total" => total,
                    "layouts" => layouts,
                    "layouts_with_notes" => layouts_with_notes,
                ))
            )
        );
        Ok(1)
    }
}

/// One line per course with forks or loops for `check`: how many variations it has, which print and its first
/// codes.
fn variation_lines(
    texts: &Texts,
    variations: &[freemapper_print::variations::CourseVariations],
) -> Vec<String> {
    variations
        .iter()
        .map(|v| {
            let (count, saturated) = variation_count(v.count);
            let printed = if v.chosen.is_empty() {
                texts.plain("check-variations-none")
            } else {
                code_list(&v.chosen)
            };
            texts.get(
                "check-variations",
                Some(&args!(
                    "course" => printable(&v.course),
                    "count" => count,
                    "saturated" => saturated,
                    "printed" => printed,
                    "codes" => code_list(&v.first_codes),
                )),
            )
        })
        .collect()
}

/// The lines about a page `export` drew.
fn export_page_lines(
    texts: &Texts,
    mode: ops::export::ExportMode,
    page: &ops::export::ExportedPage,
) -> Vec<String> {
    use ops::export::ExportMode;
    let sheet = &page.sheet;
    let course_keys = |out: String| {
        [
            ("out", out),
            (
                "course",
                printable(sheet.course.as_deref().unwrap_or_default()),
            ),
            ("layout", printable(&sheet.layout)),
            ("page", page.page.to_string()),
        ]
    };
    match mode {
        ExportMode::Layouts => sheet_lines(
            texts,
            "report-summary",
            &[("out", page.path.display().to_string())],
            sheet,
        ),
        ExportMode::Courses => sheet_lines(
            texts,
            "report-course-summary",
            &course_keys(page.path.display().to_string()),
            sheet,
        ),
        ExportMode::SingleFile => sheet_lines(
            texts,
            "report-course-page",
            &course_keys(String::new()),
            sheet,
        ),
    }
}

/// `export`: each page's lines as soon as it is written, then the single file and the reminder to print at
/// actual size.
fn export(texts: &Texts, args: &ExportArgs) -> anyhow::Result<u8> {
    use ops::export::ExportProgress;
    let result = ops::export::export(
        &ops::export::ExportArgs {
            project: args.project.clone(),
            layouts: args.layout.clone(),
            courses: args.course.clone(),
            variants: args.variant.clone(),
            single_file: args.single_file,
            out_dir: args.out_dir.clone(),
            views: args.view.clone(),
        },
        &mut |progress| {
            if args.json {
                // The document comes once, at the end; no progress lines.
                return std::ops::ControlFlow::Continue(());
            }
            match progress {
                ExportProgress::MapFileNotes(notes) => {
                    for note in notes {
                        eprintln!("{}", note.describe(texts).message);
                    }
                }
                ExportProgress::CourseFileNotes(notes) => {
                    for note in notes {
                        eprintln!("{}", note.describe(texts).message);
                    }
                }
                ExportProgress::Page { mode, page } => {
                    for line in export_page_lines(texts, mode, page) {
                        eprintln!("{line}");
                    }
                }
            }
            std::ops::ControlFlow::Continue(())
        },
    )
    .map_err(|e| op_error(texts, e))?;
    if args.json {
        print_json(&export_document(texts, &result))?;
        return Ok(0);
    }
    if result.mode != ops::export::ExportMode::Layouts && result.pages.is_empty() {
        // Every course was left out by the reader: nothing to write, not even an empty PDF.
        eprintln!("{}", texts.plain("note-no-courses-to-export"));
        return Ok(0);
    }
    if result.mode == ops::export::ExportMode::SingleFile
        && let Some(file) = result.files.first()
    {
        eprintln!(
            "{}",
            texts.get(
                "report-single-file",
                Some(&args!(
                    "out" => file.path.display().to_string(),
                    "count" => result.pages.len(),
                ))
            )
        );
    }
    eprintln!("{}", texts.plain("reminder-actual-size"));
    Ok(0)
}

/// The message for a full disk, translated whole. `available` is `None` when the volume did not
/// say how much is free.
fn disk_full_message(texts: &Texts, needed: u64, available: Option<u64>, path: &Path) -> String {
    const MB: u64 = 1024 * 1024;
    let mut a = args!(
        "path" => path.display().to_string(),
        "needed" => needed.div_ceil(MB).to_string(),
    );
    match available {
        Some(free) => {
            a.set("available", (free / MB).to_string());
            texts.get("error-disk-full", Some(&a))
        }
        None => texts.get("error-disk-full-unknown", Some(&a)),
    }
}

/// A write error with a translated lead-in; a full disk and a write refused because a link leads
/// out of the project folder are translated whole.
fn output_error(texts: &Texts, err: &OutputError) -> anyhow::Error {
    match err {
        OutputError::DiskFull {
            needed,
            available,
            path,
        } => anyhow!(disk_full_message(texts, *needed, *available, path)),
        OutputError::Io { path, source } if output::is_outside_project(source) => {
            anyhow!(texts.get(
                "error-outside-project",
                Some(&args!("path" => path.display().to_string()))
            ))
        }
        OutputError::Io { path, source } => chain(source).context(texts.get(
            "error-write-file",
            Some(&args!("path" => path.display().to_string())),
        )),
    }
}

/// An export error with a translated lead-in; a full disk is translated whole.
fn export_error(texts: &Texts, err: &ExportError) -> anyhow::Error {
    let sheet =
        |layout: &str| texts.get("error-sheet", Some(&args!("layout" => printable(layout))));
    match err {
        ExportError::Sheet { layout, error } => chain(error).context(sheet(layout)),
        ExportError::Pdf { layout, error } => chain(error).context(sheet(layout)),
        ExportError::Write { error, .. } => output_error(texts, error),
        ExportError::CourseSheet { course, error } => chain(error).context(texts.get(
            "error-course-sheet",
            Some(&args!("course" => printable(course))),
        )),
        ExportError::CoursePdf { course, error } => chain(error).context(texts.get(
            "error-course-sheet",
            Some(&args!("course" => printable(course))),
        )),
        ExportError::CourseWrite { error, .. } => output_error(texts, error),
    }
}

/// True when `out` names the same file as `map`, even through links or `..`.
fn same_file(map: &Path, out: &Path) -> bool {
    let Ok(map) = map.canonicalize() else {
        return false;
    };
    if out.canonicalize().is_ok_and(|out| out == map) {
        return true;
    }
    let parent = match out.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    match (parent.canonicalize(), out.file_name()) {
        (Ok(parent), Some(name)) => parent.join(name) == map,
        _ => false,
    }
}

/// Map text for the terminal. Control characters get Rust's readable escapes (`\n`, `\t`,
/// `\u{1b}`) and format characters such as bidi overrides get `\u{..}`, so a map cannot drive
/// the terminal.
fn printable(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_control() {
            out.extend(c.escape_debug());
        } else if ops::is_format(c) {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out
}

/// A millimetre value with one decimal, never below 0.1 for a positive value.
fn mm(texts: &Texts, value: f64) -> String {
    texts.decimal(&format!("{:.1}", value.max(0.1)))
}

/// The page named by its size: "A4" for a standard paper, else "148 × 210 mm" (a free page, ADR 0058, such as
/// the sheet of a paper frame).
fn page_word((w, h): (f64, f64)) -> String {
    let (short, long) = if w <= h { (w, h) } else { (h, w) };
    for (name, [pw, ph]) in [
        ("A6", [105.0, 148.0]),
        ("A5", [148.0, 210.0]),
        ("A4", [210.0, 297.0]),
        ("A3", [297.0, 420.0]),
        ("A2", [420.0, 594.0]),
    ] {
        if (short - pw).abs() < 0.5 && (long - ph).abs() < 0.5 {
            return name.to_string();
        }
    }
    format!("{short} \u{d7} {long} mm")
}

fn paper_name(paper: Paper) -> &'static str {
    match paper {
        Paper::A6 => "A6",
        Paper::A5 => "A5",
        Paper::A4 => "A4",
        Paper::A3 => "A3",
        Paper::A2 => "A2",
    }
}

/// The message id of the plural kind word: "sprint" in "sprint maps", "Sprintkarten".
fn kind_word_id(kind: MapKind) -> &'static str {
    match kind {
        MapKind::Sprint => "word-kind-sprint",
        MapKind::Schoolyard => "word-kind-schoolyard",
        MapKind::Forest => "word-kind-forest",
    }
}

/// `items` as "a, b and c" in the language of `texts`.
fn join_and(texts: &Texts, mut items: Vec<String>) -> String {
    match items.len() {
        0 | 1 => items.pop().unwrap_or_default(),
        _ => {
            let last = items.pop().unwrap_or_default();
            texts.get(
                "list-and",
                Some(&args!("first" => items.join(", "), "last" => last)),
            )
        }
    }
}

/// The first line about a printed page: message `id` with `keys` (the PDF path, the layout id, the course)
/// and the page size, scales and factors.
fn summary_line(
    texts: &Texts,
    id: &str,
    keys: &[(&'static str, String)],
    report: &ops::PrintFacts,
    map_scale: u32,
) -> String {
    let (w, h) = report.page_mm;
    let orientation = texts.plain(if w > h {
        "word-landscape"
    } else {
        "word-portrait"
    });
    let mut a = args!(
        "paper" => page_word(report.page_mm),
        "orientation" => orientation,
        "print_scale" => report.print_scale.to_string(),
        "map_scale" => map_scale.to_string(),
        "geometry" => texts.decimal(&format!("{:.3}", report.geometry_factor)),
        "symbol" => texts.decimal(&format!("{:.3}", report.symbol_factor)),
    );
    for (key, value) in keys {
        a.set(*key, value.clone());
    }
    texts.get(id, Some(&a))
}

/// The messages for a finished print, in the order they appear on stderr.
fn report_lines(
    texts: &Texts,
    report: &PrintReport,
    paper: PaperArg,
    orientation_arg: OrientationArg,
    kind: MapKind,
    map_scale: u32,
    out: &Path,
) -> Vec<String> {
    let mut lines = vec![summary_line(
        texts,
        "report-summary",
        &[("out", out.display().to_string())],
        &ops::PrintFacts::from(report),
        map_scale,
    )];
    lines.extend(print_notes(
        texts,
        report,
        paper.into(),
        orientation_arg != OrientationArg::Auto,
        kind,
        false,
    ));
    lines.push(texts.plain("reminder-actual-size"));
    lines
}

/// The message for one sheet note. No wildcard arm: a new kind of note does not compile until it
/// has a text.
fn sheet_note_line(texts: &Texts, note: &SheetNote) -> String {
    match note {
        SheetNote::ElementOutsidePage { id } => texts.get(
            "note-element-outside-page",
            Some(&args!("id" => printable(id))),
        ),
        SheetNote::ElementOverlapsMap { id } => texts.get(
            "note-element-overlaps-map",
            Some(&args!("id" => printable(id))),
        ),
        SheetNote::LargerThanA3 => texts.plain("note-larger-than-a3"),
        SheetNote::MissingScaleOrContour { layout, missing } => {
            let items: Vec<String> = missing
                .iter()
                .map(|item| {
                    let id = match item {
                        MissingItem::PrintScaleText => "missing-print-scale-text",
                        MissingItem::ContourText => "missing-contour-text",
                        MissingItem::ContourValue => "missing-contour-value",
                    };
                    texts.get(id, Some(&args!("name" => item.name())))
                })
                .collect();
            let count = items.len();
            texts.get(
                "note-missing-scale-or-contour",
                Some(&args!(
                    "layout" => printable(layout),
                    "missing" => join_and(texts, items),
                    "count" => count,
                )),
            )
        }
        SheetNote::MapCropped {
            overflow_mm: (x, y),
        } => texts.get(
            "note-map-cropped",
            Some(&args!("cut" => cut_text(texts, *x, *y))),
        ),
        SheetNote::MapCroppedToCourse {
            overflow_mm: (x, y),
        } => texts.get(
            "note-map-cropped-to-course",
            Some(&args!("cut" => cut_text(texts, *x, *y))),
        ),
        SheetNote::NorthLinesAdded { count } => {
            texts.get("note-north-lines-added", Some(&args!("count" => *count)))
        }
        SheetNote::NorthLinesWithoutSymbol { count } => texts.get(
            "note-north-lines-without-symbol",
            Some(&args!("count" => *count)),
        ),
        SheetNote::CopyrightTruncated {
            layout,
            total,
            shown,
        } => texts.get(
            "note-copyright-truncated",
            Some(&args!(
                "layout" => printable(layout),
                "total" => *total,
                "shown" => *shown,
            )),
        ),
        SheetNote::LogoSkipped { id, file, reason } => texts.get(
            "note-logo-skipped",
            Some(&args!(
                "id" => printable(id),
                "reason" => logo_skip_reason(texts, file.as_deref(), reason),
            )),
        ),
        SheetNote::LogoSimplified { id, reason } => texts.get(
            "note-logo-simplified",
            Some(&args!("id" => printable(id), "reason" => logo_simplification(texts, *reason))),
        ),
        SheetNote::UnknownPlaceholder { id, name } => texts.get(
            "note-unknown-placeholder",
            Some(&args!("id" => printable(id), "name" => printable(&format!("{{{name}}}")))),
        ),
        SheetNote::UnknownPart { layout, name } => texts.get(
            "note-unknown-part",
            Some(&args!("layout" => printable(layout), "name" => printable(name))),
        ),
        SheetNote::CopyrightLineCut { line } => texts.get(
            "note-copyright-line-cut",
            Some(&args!("line" => printable(line))),
        ),
        SheetNote::FooterOverlapsMap { content } => texts.get(
            "note-footer-overlaps-map",
            Some(&args!("content" => footer_content(*content))),
        ),
        SheetNote::FooterOutsidePage { content } => texts.get(
            "note-footer-outside-page",
            Some(&args!("content" => footer_content(*content))),
        ),
        SheetNote::FooterCoversElement { id, content } => texts.get(
            "note-footer-covers-element",
            Some(&args!("id" => printable(id), "content" => footer_content(*content))),
        ),
        SheetNote::MissingScaleCheckBar { layout } => texts.get(
            "note-missing-scale-check-bar",
            Some(&args!("layout" => printable(layout))),
        ),
        SheetNote::CreditLineMoved { id } => texts.get(
            "note-credit-line-moved",
            Some(&args!("id" => printable(id))),
        ),
        SheetNote::CourseOutsideFrame { course, controls } => texts.get(
            "note-course-outside-frame",
            Some(&args!(
                "course" => printable(course),
                "controls" => printable(&controls.join(", ")),
                "count" => controls.len(),
            )),
        ),
        SheetNote::DefaultLayout { course, layout } => texts.get(
            "note-default-layout",
            Some(&args!("course" => printable(course), "layout" => printable(layout))),
        ),
        SheetNote::NoDescriptionBox { course, reason } => texts.get(
            match reason {
                NoBoxReason::IofXml => "note-no-description-box-iof-xml",
                NoBoxReason::NoElement => "note-no-description-box-no-element",
                NoBoxReason::OutsidePage => "note-no-description-box-outside-page",
                NoBoxReason::NoDescriptions => "note-no-description-box-no-descriptions",
            },
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::DescriptionBelowStandard { course, cell_mm } => texts.get(
            "note-description-below-standard",
            Some(&args!(
                "course" => printable(course),
                "cell_mm" => short_decimal(texts, *cell_mm, 2),
            )),
        ),
        SheetNote::DescriptionBelowMinimum {
            course,
            cell_mm,
            min_mm,
        } => texts.get(
            "note-description-below-minimum",
            Some(&args!(
                "course" => printable(course),
                "cell_mm" => short_decimal(texts, *cell_mm, 2),
                "min_mm" => short_decimal(texts, *min_mm, 2),
            )),
        ),
        SheetNote::DescriptionOmitted { course } => texts.get(
            "note-description-omitted",
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::DescriptionOnBackPage { course } => texts.get(
            "note-description-on-back-page",
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::DescriptionCoversElement { course, id } => texts.get(
            "note-description-covers-element",
            Some(&args!("course" => printable(course), "id" => printable(id))),
        ),
        SheetNote::DescriptionCoversNumber { course, controls } => texts.get(
            "note-description-covers-number",
            Some(&args!(
                "course" => printable(course),
                "controls" => printable(&controls.join(", ")),
                "count" => controls.len(),
            )),
        ),
        SheetNote::ElementCoversCourse { element, controls } => texts.get(
            "note-element-covers-course",
            Some(&args!(
                "id" => printable(element),
                "controls" => printable(&controls.join(", ")),
                "count" => controls.len(),
            )),
        ),
        SheetNote::UnknownDescriptionSymbol { course, id } => texts.get(
            "note-unknown-description-symbol",
            Some(&args!("course" => printable(course), "id" => printable(id))),
        ),
        SheetNote::OverprintCut { course } => texts.get(
            "note-overprint-cut",
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::MasksCapped {
            course,
            applied,
            total,
        } => texts.get(
            "note-masks-capped",
            Some(&args!(
                "course" => printable(course),
                "applied" => *applied,
                "total" => *total,
            )),
        ),
        SheetNote::OverprintInMaskedArea {
            course,
            kind,
            count,
        } => {
            let id = match kind {
                MaskedObject::MarkedRoute => "masked-marked-route",
                MaskedObject::CrossingPoint => "masked-crossing-point",
                MaskedObject::ForbiddenRoute => "masked-forbidden-route",
                MaskedObject::Boundary => "masked-boundary",
                MaskedObject::OutOfBoundsArea => "masked-out-of-bounds-area",
                MaskedObject::DangerousArea => "masked-dangerous-area",
                MaskedObject::Text => "masked-text",
            };
            texts.get(
                "note-overprint-in-masked-area",
                Some(&args!(
                    "course" => printable(course),
                    "objects" => texts.get(id, Some(&args!("count" => *count))),
                    "count" => *count,
                )),
            )
        }
        SheetNote::ControlInMaskedArea { course, controls } => texts.get(
            "note-control-in-masked-area",
            Some(&args!(
                "course" => printable(course),
                "controls" => stops_phrase(texts, controls, false),
                "count" => controls.len(),
            )),
        ),
        SheetNote::MaskCoversNothing { course, mask } => texts.get(
            "note-mask-covers-nothing",
            Some(&args!("course" => printable(course), "mask" => printable(mask))),
        ),
        SheetNote::WhiteOutsCoverNothing { course, ids } => {
            // A course file can hold thousands: the first few by id, the rest counted.
            let mut shown: Vec<String> = ids
                .iter()
                .take(MAX_LISTED_WHITE_OUTS)
                .map(|id| printable(id))
                .collect();
            if ids.len() > MAX_LISTED_WHITE_OUTS {
                shown.push(texts.get(
                    "list-more",
                    Some(&args!("count" => ids.len() - MAX_LISTED_WHITE_OUTS)),
                ));
            }
            texts.get(
                "note-white-outs-cover-nothing",
                Some(&args!(
                    "course" => printable(course),
                    "ids" => join_and(texts, shown),
                    "count" => ids.len(),
                )),
            )
        }
        SheetNote::ElementCoversWindow {
            course,
            element,
            mask,
        } => texts.get(
            "note-element-covers-window",
            Some(&args!(
                "course" => printable(course),
                "id" => printable(element),
                "mask" => printable(mask),
            )),
        ),
        SheetNote::MaskLeavesNoWindow { course, mask } => texts.get(
            "note-mask-leaves-no-window",
            Some(&args!("course" => printable(course), "mask" => printable(mask))),
        ),
        SheetNote::MaskCheckLimited { course } => texts.get(
            "note-mask-check-limited",
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::CourseValueUnknown { course, id, name } => texts.get(
            "note-course-value-unknown",
            Some(&args!(
                "course" => printable(course),
                "id" => printable(id),
                "name" => format!("{{{name}}}"),
            )),
        ),
        SheetNote::CoursePlaceholderNotFilled { element, name } => texts.get(
            "note-course-placeholder-not-filled",
            Some(&args!("id" => printable(element), "name" => format!("{{{name}}}"))),
        ),
        SheetNote::NumberConflict(c) => number_conflict_line(texts, c),
        SheetNote::NumberSearchLimited { course } => texts.get(
            "note-number-search-limited",
            Some(&args!("course" => printable(course))),
        ),
        SheetNote::NumberGapOutOfRange {
            course,
            control,
            gap_mm,
            min,
            max,
        } => texts.get(
            "note-number-gap-out-of-range",
            Some(&args!(
                "course" => printable(course),
                "control" => printable(control),
                "gap" => short_decimal(texts, *gap_mm, 2),
                "min" => short_decimal(texts, *min, 2),
                "max" => short_decimal(texts, *max, 2),
            )),
        ),
        SheetNote::Course(note) => course_note_line(texts, note),
        SheetNote::Fit(note) => fit_note_line(texts, note),
        SheetNote::Stale(stale) => stale_line(texts, stale),
        SheetNote::Mask(note) => mask_note_line(texts, note),
        SheetNote::Variation(note) => variation_note_line(texts, note),
    }
}

/// The message for a remark about the choice of course variations. No wildcard arm.
fn variation_note_line(texts: &Texts, note: &VariationNote) -> String {
    match note {
        VariationNote::Unchosen {
            course,
            count,
            codes,
        } => {
            let (count, saturated) = variation_count(*count);
            if codes.is_empty() {
                texts.get(
                    "note-course-variations-many",
                    Some(&args!(
                        "course" => printable(course),
                        "count" => count,
                        "saturated" => saturated,
                    )),
                )
            } else {
                texts.get(
                    "note-course-variations",
                    Some(&args!(
                        "course" => printable(course),
                        "count" => count,
                        "codes" => code_list(codes),
                    )),
                )
            }
        }
        VariationNote::Unreadable { course, reason } => texts.get(
            "note-course-variations-unreadable",
            Some(&args!(
                "course" => printable(course),
                "reason" => variation_error_text(texts, reason),
            )),
        ),
        VariationNote::Unknown {
            course,
            code,
            valid,
        } => texts.get(
            "note-variation-unknown",
            Some(&args!(
                "course" => printable(course),
                "code" => printable(code),
                "valid" => code_list(valid),
            )),
        ),
        VariationNote::TooMany {
            course,
            chosen,
            max,
        } => texts.get(
            "note-variation-too-many",
            Some(&args!(
                "course" => printable(course),
                "count" => *chosen,
                "max" => *max,
            )),
        ),
        VariationNote::AssignmentsUnmatched { course, codes } => {
            let names: Vec<String> = codes
                .iter()
                .map(|code| freemapper_print::course::variation_name(course, code))
                .collect();
            texts.get(
                "note-variation-assignments-unmatched",
                Some(&args!(
                    "course" => printable(course),
                    "names" => quoted_list(texts, &names),
                )),
            )
        }
        VariationNote::FamilyUnknown { families, more } => texts.get(
            "note-variation-family-unknown",
            Some(&args!(
                "families" => quoted_list(texts, families),
                "more" => *more,
            )),
        ),
        VariationNote::TeamRowsUnmatched { rows, courses } => texts.get(
            "note-variation-team-rows-unmatched",
            Some(&args!("rows" => *rows, "names" => quoted_list(texts, courses))),
        ),
        VariationNote::TooManyInAll { chosen, max } => texts.get(
            "note-variation-too-many-in-all",
            Some(&args!("count" => *chosen, "max" => *max)),
        ),
        VariationNote::NameTaken { course, name } => texts.get(
            "note-variation-name-taken",
            Some(&args!("course" => printable(course), "name" => printable(name))),
        ),
        VariationNote::ControlNotVisited { course, control } => texts.get(
            "note-variation-control-not-visited",
            Some(&args!("course" => printable(course), "control" => printable(control))),
        ),
    }
}

/// The number of variations as the texts take it: the digits, and `yes` in `saturated` when the count reached
/// `u64::MAX` and so stands for "more than can be counted".
fn variation_count(count: u64) -> (String, &'static str) {
    (
        count.to_string(),
        if count == u64::MAX { "yes" } else { "no" },
    )
}

/// Variation codes, each made printable, joined by commas.
fn code_list(codes: &[String]) -> String {
    codes
        .iter()
        .map(|c| printable(c))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Why the reader cannot walk the forks and loops of a course, in the user's language. The core error is
/// `#[non_exhaustive]`: a case added there later shows its English text until it gets one here.
fn variation_error_text(texts: &Texts, error: &freemapper_print::course::VariationError) -> String {
    use freemapper_print::course::VariationError as V;
    match error {
        V::UnknownKind { value, .. } => texts.get(
            "note-variation-reason-unknown-kind",
            Some(&args!("value" => printable(value))),
        ),
        V::MissingEnd { .. } => texts.plain("note-variation-reason-missing-end"),
        V::MissingBranches { .. } => texts.plain("note-variation-reason-missing-branches"),
        V::BranchesWithoutVariation { .. } => {
            texts.plain("note-variation-reason-branches-without-variation")
        }
        V::Undefined { .. } => texts.plain("note-variation-reason-undefined"),
        V::Mismatch { .. } => texts.plain("note-variation-reason-mismatch"),
        V::Unreachable { .. } => texts.plain("note-variation-reason-unreachable"),
        V::UsedTwice { .. } => texts.plain("note-variation-reason-used-twice"),
        V::TooManyBranches => texts.get(
            "note-variation-reason-too-many-branches",
            Some(&args!("max" => freemapper_print::course::MAX_BRANCH_LETTERS)),
        ),
        V::TooDeep => texts.get(
            "note-variation-reason-too-deep",
            Some(&args!("max" => freemapper_print::course::MAX_SPLIT_DEPTH)),
        ),
        V::Unverified { shape } => texts.get(
            "note-variation-reason-unverified",
            Some(&args!("shape" => shape_text(texts, *shape))),
        ),
        V::Score => texts.plain("note-variation-reason-score"),
        V::Control { .. } => texts.plain("note-variation-reason-control"),
        V::TooManyStops => texts.get(
            "note-variation-reason-too-many-stops",
            Some(&args!("max" => freemapper_print::course::model::MAX_STOPS_PER_COURSE)),
        ),
        V::TooLarge => texts.plain("note-variation-reason-too-large"),
        other => other.to_string(),
    }
}

/// A shape of forks and loops whose letters no Purple Pen sample confirms. `Shape` is `#[non_exhaustive]`, so a
/// new one shows core's English text until it gets one here.
fn shape_text(texts: &Texts, shape: freemapper_print::course::Shape) -> String {
    use freemapper_print::course::Shape as S;
    match shape {
        S::LoopInLoopBody => texts.plain("note-variation-shape-loop-in-loop"),
        S::TwoForksInLoopBody => texts.plain("note-variation-shape-two-forks-in-loop"),
        S::SplitInForkInLoopBody => texts.plain("note-variation-shape-split-in-fork-in-loop"),
        S::DeepNesting => texts.plain("note-variation-shape-deep-nesting"),
        S::LoopAtEnd => texts.plain("note-variation-shape-loop-at-end"),
        S::LoopAtStart => texts.plain("note-variation-shape-loop-at-start"),
        other => other.to_string(),
    }
}

/// The message for a selection of courses and variants that cannot be used.
fn selection_error(texts: &Texts, error: &freemapper_print::variations::SelectionError) -> String {
    use freemapper_print::variations::SelectionError as S;
    match error {
        S::VariantNeedsOneCourse => texts.plain("error-variant-needs-one-course"),
        S::EmptyCode => texts.plain("error-variant-empty"),
        S::VariantOnPlainCourse { course } => texts.get(
            "error-variant-plain-course",
            Some(&args!("course" => printable(course))),
        ),
        S::VariantOnRefusedCourse { course } => texts.get(
            "error-variant-refused-course",
            Some(&args!("course" => printable(course))),
        ),
        S::UnknownVariant {
            course,
            code,
            valid,
        } => texts.get(
            "error-variant-unknown",
            Some(&args!(
                "course" => printable(course),
                "code" => printable(code),
                "valid" => code_list(valid),
            )),
        ),
        S::TooManyVariants { course, given, max } => texts.get(
            "error-variant-too-many",
            Some(&args!("course" => printable(course), "count" => *given, "max" => *max)),
        ),
    }
}

/// The message for codes that `set_variations` cannot write: the selection's messages, except where those name
/// `--variant` or `variants`.
fn set_variations_error(
    texts: &Texts,
    error: &freemapper_print::variations::SelectionError,
) -> String {
    use freemapper_print::variations::SelectionError as S;
    match error {
        S::VariantOnPlainCourse { course } => texts.get(
            "error-variations-plain-course",
            Some(&args!("course" => printable(course))),
        ),
        S::TooManyVariants { course, given, max } => texts.get(
            "error-variations-too-many",
            Some(&args!("course" => printable(course), "count" => *given, "max" => *max)),
        ),
        other => selection_error(texts, other),
    }
}

/// Most white-out ids one line names; the rest are counted.
const MAX_LISTED_WHITE_OUTS: usize = 10;

/// The message for a remark about the mask variants. No wildcard arm.
fn mask_note_line(texts: &Texts, note: &MaskNote) -> String {
    match note {
        MaskNote::MaskUnused { id } => {
            texts.get("note-mask-unused", Some(&args!("id" => printable(id))))
        }
        MaskNote::WhiteOutByNumber {
            course,
            id,
            centre,
            stand_in,
        } => texts.get(
            if *stand_in {
                "note-white-out-stand-in"
            } else {
                "note-white-out-by-number"
            },
            Some(&args!(
                "course" => printable(course),
                "id" => printable(id),
                "x" => short_decimal(texts, centre[0], 1),
                "y" => short_decimal(texts, centre[1], 1),
            )),
        ),
    }
}

/// `value` with at most `places` decimals, trailing zeros dropped, in the decimal style of the language.
fn short_decimal(texts: &Texts, value: f64, places: usize) -> String {
    let s = format!("{value:.places$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        &s
    };
    texts.decimal(s)
}

/// The message for a control number in conflict, with what it overlaps and the proposal. No wildcard arm.
fn number_conflict_line(texts: &Texts, c: &NumberConflict) -> String {
    let parts: Vec<String> = c
        .conflicts
        .iter()
        .map(|conflict| match conflict {
            Conflict::Symbol(control) => texts.get(
                "number-conflict-symbol",
                Some(&args!("control" => printable(control))),
            ),
            Conflict::Leg(from, to) => texts.get(
                "number-conflict-leg",
                Some(&args!("from" => printable(from), "to" => printable(to))),
            ),
            Conflict::Number(control) => texts.get(
                "number-conflict-number",
                Some(&args!("control" => printable(control))),
            ),
            Conflict::Element(id) => texts.get(
                "number-conflict-element",
                Some(&args!("id" => printable(id))),
            ),
            Conflict::OutsideFrame => texts.plain("number-conflict-outside"),
            Conflict::MapSymbol { line, code, count } => texts.get(
                if *line {
                    "number-conflict-line-symbol"
                } else {
                    "number-conflict-point-symbol"
                },
                Some(&args!("code" => printable(code), "count" => *count)),
            ),
        })
        .collect();
    if !c.searched {
        return texts.get(
            "note-number-conflict-unsearched",
            Some(&args!(
                "course" => printable(&c.course),
                "control" => printable(&c.control),
                "conflicts" => parts.join(", "),
            )),
        );
    }
    let proposal = texts.get(
        if c.free {
            "number-proposal-free"
        } else {
            "number-proposal-none"
        },
        Some(&args!(
            "direction" => short_decimal(texts, c.proposal.direction, 1),
            "gap" => short_decimal(texts, c.proposal.gap_mm, 2),
        )),
    );
    texts.get(
        "note-number-conflict",
        Some(&args!(
            "course" => printable(&c.course),
            "control" => printable(&c.control),
            "conflicts" => parts.join(", "),
            "proposal" => proposal,
        )),
    )
}

/// The message for a note of the course reader. No wildcard arm, as for sheet notes.
fn course_note_line(texts: &Texts, note: &CourseNote) -> String {
    match note {
        CourseNote::UnknownElement(name) => texts.get(
            "note-course-unknown-element",
            Some(&args!("name" => printable(name))),
        ),
        CourseNote::Forked { family, variants } => texts.get(
            "note-course-forked",
            Some(&args!(
                "family" => printable(family),
                "variants" => quoted_list(texts, variants),
            )),
        ),
        CourseNote::AlternativeControls(course) => texts.get(
            "note-course-alternative-controls",
            Some(&args!("course" => printable(course))),
        ),
        CourseNote::NotesTruncated => texts.plain("note-course-notes-truncated"),
        CourseNote::WhiteOutLaterInM4 => texts.plain("note-course-white-out"),
        CourseNote::NoDescriptions => texts.plain("note-course-no-descriptions"),
        CourseNote::MapIssueAsStart(code) => texts.get(
            "note-course-map-issue-as-start",
            Some(&args!("code" => printable(code))),
        ),
        CourseNote::Variations(course) => texts.get(
            "note-course-variations-left-out",
            Some(&args!("course" => printable(course))),
        ),
    }
}

/// Course names, each in the quotes of the language, joined by commas.
fn quoted_list(texts: &Texts, names: &[String]) -> String {
    names
        .iter()
        .map(|n| texts.get("quoted", Some(&args!("text" => printable(n)))))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The message for a note of fitting the course file to the map. No wildcard arm.
fn fit_note_line(texts: &Texts, note: &FitNote) -> String {
    match note {
        FitNote::YUpDetected => texts.plain("note-fit-y-up"),
        FitNote::OrientationAssumed => texts.plain("note-fit-orientation-assumed"),
        FitNote::AxisAgainstFormat { set, .. } => texts.get(
            "note-fit-axis-against-format",
            Some(&args!("set" => match set {
                YAxis::Up => "up",
                YAxis::Down => "down",
            })),
        ),
        FitNote::ScaleUnchecked => texts.plain("note-fit-scale-unchecked"),
        FitNote::GeorefChecked { controls, metres } => texts.get(
            "note-fit-georef-checked",
            Some(&args!(
                "count" => *controls,
                "metres" => texts.decimal(&format!("{metres:.1}")),
            )),
        ),
        FitNote::GeorefSkipped(reason) => {
            let reason = match reason {
                SkipReason::NotGeoreferenced => texts.plain("fit-skip-not-georeferenced"),
                SkipReason::UnsupportedCrs(crs) => texts.get(
                    "fit-skip-unsupported-crs",
                    Some(&args!("crs" => printable(crs))),
                ),
                SkipReason::NoLatLng => texts.plain("fit-skip-no-lat-lng"),
                SkipReason::CheckOff => texts.plain("fit-skip-check-off"),
            };
            texts.get("note-fit-georef-skipped", Some(&args!("reason" => reason)))
        }
        FitNote::GeorefCheckOff => texts.plain("note-fit-georef-check-off"),
        FitNote::PlacedByGeoref(controls) => texts.get(
            "note-fit-placed-by-georef",
            Some(&args!(
                "controls" => printable(&controls.join(", ")),
                "count" => controls.len(),
            )),
        ),
    }
}

/// The message for an entry of the project file that no longer matches the course file. No wildcard arm.
fn stale_line(texts: &Texts, stale: &Stale) -> String {
    match stale {
        Stale::Assignment { course } => texts.get(
            "note-stale-assignment",
            Some(&args!("course" => printable(course))),
        ),
        Stale::Correction { control, scope } => {
            let scope = match scope {
                CorrectionScope::Layout(l) => {
                    texts.get("stale-scope-layout", Some(&args!("name" => printable(l))))
                }
                CorrectionScope::Course(c) => {
                    texts.get("stale-scope-course", Some(&args!("name" => printable(c))))
                }
            };
            texts.get(
                "note-stale-correction",
                Some(&args!("control" => printable(control), "scope" => scope)),
            )
        }
        Stale::CorrectionOverridesChangedBase { control } => texts.get(
            "note-stale-changed-base",
            Some(&args!("control" => printable(control))),
        ),
        Stale::Mask { course, mask } => texts.get(
            "note-stale-mask",
            Some(&args!("course" => printable(course), "mask" => printable(mask))),
        ),
        Stale::VariationRow {
            table,
            course,
            base,
        } => texts.get(
            "note-stale-variation-row",
            Some(&args!(
                "table" => table.to_string(),
                "course" => printable(course),
                "base" => printable(base),
            )),
        ),
        Stale::VariationsOnPlainCourse { course } => texts.get(
            "note-stale-variations",
            Some(&args!("course" => printable(course))),
        ),
    }
}

/// The selector the footer messages take for what the footer holds.
fn footer_content(content: FooterContent) -> &'static str {
    match content {
        FooterContent::CopyrightAndCredit => "both",
        FooterContent::Copyright => "copyright",
        FooterContent::Credit => "credit",
    }
}

/// Why a logo is left out, in the program language. Details from the operating system, the
/// image decoder or the SVG check stay as they come (ADR 0024). No wildcard arm: a new reason
/// does not compile until it has a text.
fn logo_skip_reason(texts: &Texts, file: Option<&Path>, reason: &LogoSkipReason) -> String {
    use LogoSkipReason::*;
    let file = file.map_or_else(String::new, |f| printable(&f.display().to_string()));
    let with_file = |id: &str| texts.get(id, Some(&args!("file" => file.clone())));
    let with_detail = |id: &str, name: &str, detail: &str| {
        let mut a = args!("file" => file.clone());
        a.set(name.to_string(), printable(detail));
        texts.get(id, Some(&a))
    };
    let with_size = |id: &str, width: u32, height: u32| {
        texts.get(
            id,
            Some(&args!(
                "file" => file.clone(),
                "width" => width.to_string(),
                "height" => height.to_string(),
            )),
        )
    };
    match reason {
        NeedsFileAndWidth => texts.plain("logo-reason-needs-file-and-width"),
        NotFound => with_file("logo-reason-not-found"),
        Unreadable { error } => with_detail("logo-reason-unreadable", "error", error),
        NotAFile => with_file("logo-reason-not-a-file"),
        FileTooLarge => with_file("logo-reason-file-too-large"),
        UnknownFormat => with_file("logo-reason-unknown-format"),
        TooManyPixels { width, height } => {
            with_size("logo-reason-too-many-pixels", *width, *height)
        }
        TooWideOrHigh { width, height } => with_size("logo-reason-too-wide", *width, *height),
        Undecodable { error } => with_detail("logo-reason-undecodable", "error", error),
        DecoderLimit => with_file("logo-reason-decoder-limit"),
        SvgNotUtf8 => with_file("logo-reason-svg-not-utf8"),
        SvgUnreadable { error } => with_detail("logo-reason-svg-unreadable", "error", error),
        SvgUnsupported { what } => with_detail("logo-reason-svg-unsupported", "detail", what),
        SvgTooComplex { what } => with_detail("logo-reason-svg-too-complex", "detail", what),
        CannotSize => with_file("logo-reason-cannot-size"),
        PixelBudget => with_file("logo-reason-pixel-budget"),
        SvgBudget => with_file("logo-reason-svg-budget"),
    }
}

/// How an SVG logo is drawn simpler, in the program language.
fn logo_simplification(texts: &Texts, reason: LogoSimplification) -> String {
    texts.plain(match reason {
        LogoSimplification::Gradient => "logo-simplified-gradient",
        LogoSimplification::Pattern => "logo-simplified-pattern",
        LogoSimplification::Opacity => "logo-simplified-opacity",
        LogoSimplification::Dashes => "logo-simplified-dashes",
        LogoSimplification::Image => "logo-simplified-image",
        LogoSimplification::Text => "logo-simplified-text",
        LogoSimplification::ClipPath => "logo-simplified-clip-path",
    })
}

/// "12.3 mm too wide and 0.1 mm too tall": how far the map reaches past the frame in `x` and `y`
/// (mm), naming only the axes it does.
fn cut_text(texts: &Texts, x: f64, y: f64) -> String {
    let mut cut = Vec::new();
    if x > 0.0 {
        cut.push(texts.get("overflow-too-wide", Some(&args!("mm" => mm(texts, x)))));
    }
    if y > 0.0 {
        cut.push(texts.get("overflow-too-tall", Some(&args!("mm" => mm(texts, y)))));
    }
    if cut.len() == 2 {
        texts.get(
            "overflow-and",
            Some(&args!("first" => cut[0].clone(), "second" => cut[1].clone())),
        )
    } else {
        cut.pop().unwrap_or_default()
    }
}

/// The notes of a print report, without the summary and the reminder. `explicit_orientation`:
/// the orientation was chosen, so trying the other one is worth a hint. `in_layout`: the page is
/// a layout's sheet, so the overflow warning also points at `centre_map_mm` and `crop`.
fn print_notes(
    texts: &Texts,
    report: &PrintReport,
    paper: Paper,
    explicit_orientation: bool,
    kind: MapKind,
    in_layout: bool,
) -> Vec<String> {
    ops::note::print_notes(report, paper, explicit_orientation, kind, in_layout)
        .iter()
        .map(|n| print_note_line(texts, n))
        .collect()
}

/// The message of one note of the import of the map file; `mapped_percent` is the share that mapped.
fn import_note_line(
    texts: &Texts,
    note: &freemapper_print::omap::ImportNote,
    mapped_percent: Option<u32>,
) -> String {
    let info = note.severity == freemapper_print::omap::ImportSeverity::Info;
    import_text::import_message(
        texts,
        note.code,
        &note.symbols,
        note.count,
        mapped_percent,
        info,
    )
}

/// The message for one note of a print report. No wildcard arm.
fn print_note_line(texts: &Texts, note: &ops::note::PrintNote) -> String {
    use ops::note::PrintNote as P;
    match note {
        P::NonStandardScale { print_scale, kind } => texts.get(
            // A free scale below the base number enlarges the symbols by the formula; the standard's
            // reductions (and any scale above the base) keep the base size.
            if freemapper_print::scale::standard_enlargement(*kind, *print_scale)
                .is_some_and(|enlargement| enlargement > 1.0)
            {
                "warning-non-standard-scale-enlarged"
            } else {
                "warning-non-standard-scale"
            },
            Some(&args!(
                "print_scale" => print_scale.to_string(),
                "kind" => texts.plain(kind_word_id(*kind)),
                "base_scale" => kind.base_scale().to_string(),
            )),
        ),
        P::Overflow {
            x_mm,
            y_mm,
            paper,
            explicit_orientation,
            kind,
            print_scale,
            in_layout,
        } => {
            let cut = cut_text(texts, *x_mm, *y_mm);
            let mut hints = Vec::new();
            if matches!(paper, Paper::A6 | Paper::A5 | Paper::A4) {
                hints.push(texts.plain("hint-paper-a3"));
            }
            // Auto already took the orientation that cuts off less.
            if *explicit_orientation {
                hints.push(texts.plain("hint-other-orientation"));
            }
            // The next larger allowed number shrinks the map on the page.
            match freemapper_print::scale::allowed_scales(*kind)
                .into_iter()
                .find(|&s| s > *print_scale)
            {
                Some(next) => {
                    let id = if is_standard(*kind, next) {
                        "hint-scale-example"
                    } else {
                        "hint-scale-example-non-standard"
                    };
                    hints.push(texts.get(id, Some(&args!("next" => next.to_string()))));
                }
                None => hints.push(texts.plain("hint-scale-larger")),
            }
            let last = hints.pop().unwrap_or_default();
            let mut warning = if hints.is_empty() {
                texts.get(
                    "warning-overflow-single",
                    Some(&args!("cut" => cut, "last" => last)),
                )
            } else {
                texts.get(
                    "warning-overflow",
                    Some(&args!("cut" => cut, "hints" => hints.join(", "), "last" => last)),
                )
            };
            if *in_layout {
                warning.push(' ');
                warning.push_str(&texts.plain("hint-crop"));
            }
            warning
        }
        P::Skipped(count) => texts.get("note-skipped", Some(&args!("count" => *count))),
        P::UnknownType(count) => texts.get("note-unknown-type", Some(&args!("count" => *count))),
        P::Truncated(count) => texts.get("note-truncated", Some(&args!("count" => *count))),
        P::PageLimit(count) => texts.get("note-page-limit", Some(&args!("count" => *count))),
        P::DroppedPattern(count) => {
            texts.get("note-dropped-pattern", Some(&args!("count" => *count)))
        }
        P::SubstitutedFonts(fonts) => {
            let names: Vec<String> = fonts.iter().map(|f| printable(f)).collect();
            texts.get("note-fonts", Some(&args!("names" => names.join(", "))))
        }
        P::MissingGlyphs(glyphs) => {
            let chars: String = glyphs
                .iter()
                .map(|c| printable(&c.to_string()))
                .collect::<Vec<_>>()
                .join(" ");
            texts.get("note-missing-glyphs", Some(&args!("chars" => chars)))
        }
    }
}

impl ops::Notice {
    /// The note in words, with the message the CLI prints: the one conversion the CLI and the MCP server share.
    pub(crate) fn describe(&self, texts: &Texts) -> ops::note::Note {
        let message = match &self.value {
            ops::NoteValue::Sheet(note) => sheet_note_line(texts, note),
            ops::NoteValue::Print(note) => print_note_line(texts, note),
            ops::NoteValue::Import {
                note,
                mapped_percent,
            } => import_note_line(texts, note, *mapped_percent),
            ops::NoteValue::OcdForestSymbols => import_text::forest_message(texts),
            ops::NoteValue::SheetFailed(err) => {
                let message = printable(&format!("{:#}", export_error(texts, err)));
                texts.get("error-line", Some(&args!("message" => message)))
            }
        };
        ops::note::Note {
            kind: self.kind(),
            severity: self.severity(),
            course: self.course.clone(),
            message,
        }
    }
}

/// `err` and its sources as one message, "outer: inner: innermost", as anyhow's `{:#}` writes a chain.
fn chain(err: &dyn std::error::Error) -> anyhow::Error {
    let mut text = err.to_string();
    let mut source = err.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    anyhow::Error::msg(text)
}

/// The `--lang` value from the raw arguments, found before clap runs because the help texts
/// depend on it. The last occurrence wins, as it does for clap; `--` ends the options.
fn lang_from_args(args: &[std::ffi::OsString]) -> Option<String> {
    let mut found = None;
    let mut iter = args.iter().skip(1).map(|a| a.to_string_lossy());
    while let Some(arg) = iter.next() {
        if arg == "--" {
            break;
        } else if arg == "--lang" {
            found = iter.next().map(|v| v.into_owned());
        } else if let Some(value) = arg.strip_prefix("--lang=") {
            found = Some(value.to_owned());
        }
    }
    found
}

/// The derived command with its help texts taken from the catalog of `texts`. Clap's own
/// headings ("Usage", "Options") and its parse errors stay English.
fn localised_command(texts: &Texts) -> clap::Command {
    Cli::command()
        .about(texts.plain("cli-about"))
        .mut_arg("_lang", |a| a.help(texts.plain("help-lang")))
        .mut_subcommand("render", |c| {
            c.about(texts.plain("render-about"))
                .after_long_help(format!(
                    "{}\n\n{}",
                    texts.plain("render-after-size"),
                    texts.plain("render-after-exit-codes")
                ))
                .mut_arg("map", |a| a.help(texts.plain("help-map")))
                .mut_arg("out", |a| a.help(texts.plain("help-out")))
                .mut_arg("scale", |a| a.help(texts.plain("help-scale")))
                .mut_arg("paper", |a| a.help(texts.plain("help-paper")))
                .mut_arg("orientation", |a| a.help(texts.plain("help-orientation")))
                .mut_arg("kind", |a| a.help(texts.plain("help-kind")))
                .mut_arg("show_sheet_objects", |a| {
                    a.help(texts.plain("help-show-sheet-objects"))
                })
                .mut_arg("view", |a| a.help(texts.plain("help-view")))
        })
        .mut_subcommand("init", |c| {
            c.about(texts.plain("init-about"))
                .after_long_help(format!(
                    "{}\n\n{}",
                    texts.plain("init-after-content"),
                    texts.plain("init-after-exit-codes")
                ))
                .mut_arg("folder", |a| a.help(texts.plain("help-init-folder")))
                .mut_arg("map", |a| a.help(texts.plain("help-init-map")))
                .mut_arg("title", |a| a.help(texts.plain("help-init-title")))
                .mut_arg("kind", |a| a.help(texts.plain("help-init-kind")))
                .mut_arg("courses", |a| a.help(texts.plain("help-init-courses")))
                .mut_arg("update", |a| a.help(texts.plain("help-init-update")))
                .mut_arg("dry_run", |a| a.help(texts.plain("help-init-dry-run")))
        })
        .mut_subcommand("check", |c| {
            c.about(texts.plain("check-about"))
                .after_long_help(texts.plain("check-after-exit-codes"))
                .mut_arg("project", |a| a.help(texts.plain("help-project")))
                .mut_arg("json", |a| a.help(texts.plain("help-check-json")))
        })
        .mut_subcommand("frames", |c| {
            c.about(texts.plain("frames-about"))
                .after_long_help(texts.plain("frames-after-content"))
                .mut_arg("project", |a| a.help(texts.plain("help-project")))
                .mut_arg("dry_run", |a| a.help(texts.plain("help-frames-dry-run")))
        })
        .mut_subcommand("export", |c| {
            c.about(texts.plain("export-about"))
                .after_long_help(format!(
                    "{}\n\n{}",
                    texts.plain("render-after-size"),
                    texts.plain("export-after-exit-codes")
                ))
                .mut_arg("project", |a| a.help(texts.plain("help-project")))
                .mut_arg("layout", |a| a.help(texts.plain("help-layout")))
                .mut_arg("course", |a| a.help(texts.plain("help-course")))
                .mut_arg("variant", |a| a.help(texts.plain("help-variant")))
                .mut_arg("single_file", |a| a.help(texts.plain("help-single-file")))
                .mut_arg("out_dir", |a| a.help(texts.plain("help-out-dir")))
                .mut_arg("view", |a| a.help(texts.plain("help-view-export")))
                .mut_arg("json", |a| a.help(texts.plain("help-export-json")))
        })
        .mut_subcommand("numbers", |c| {
            c.about(texts.plain("numbers-about"))
                .mut_subcommand("accept", |c| {
                    c.about(texts.plain("numbers-accept-about"))
                        .after_long_help(format!(
                            "{}\n\n{}",
                            texts.plain("numbers-accept-after-content"),
                            texts.plain("numbers-accept-after-exit-codes")
                        ))
                        .mut_arg("project", |a| a.help(texts.plain("help-project")))
                        .mut_arg("course", |a| a.help(texts.plain("help-numbers-course")))
                        .mut_arg("control", |a| a.help(texts.plain("help-numbers-control")))
                        .mut_arg("layout_wide", |a| {
                            a.help(texts.plain("help-numbers-layout-wide"))
                        })
                        .mut_arg("sheet", |a| a.help(texts.plain("help-numbers-sheet")))
                        .mut_arg("direction", |a| {
                            a.help(texts.plain("help-numbers-direction"))
                        })
                        .mut_arg("gap", |a| a.help(texts.plain("help-numbers-gap")))
                })
        })
        .mut_subcommand("descriptions", |c| {
            c.about(texts.plain("descriptions-about"))
                .after_long_help(texts.plain("descriptions-after-content"))
                .mut_arg("project", |a| a.help(texts.plain("help-project")))
                .mut_arg("course", |a| {
                    a.help(texts.plain("help-descriptions-course-list"))
                })
                .mut_subcommand("list", |c| {
                    c.about(texts.plain("descriptions-list-about"))
                        .mut_arg("project", |a| a.help(texts.plain("help-project")))
                        .mut_arg("course", |a| {
                            a.help(texts.plain("help-descriptions-course-list"))
                        })
                })
                .mut_subcommand("set", |c| {
                    c.about(texts.plain("descriptions-set-about"))
                        .after_long_help(format!(
                            "{}\n\n{}",
                            texts.plain("descriptions-set-after-content"),
                            texts.plain("descriptions-after-exit-codes")
                        ))
                        .mut_arg("project", |a| a.help(texts.plain("help-project")))
                        .mut_arg("course", |a| {
                            a.help(texts.plain("help-descriptions-course"))
                        })
                        .mut_arg("at", |a| a.help(texts.plain("help-descriptions-at")))
                        .mut_arg("fallback", |a| {
                            a.help(texts.plain("help-descriptions-fallback"))
                        })
                        .mut_arg("cell_mm", |a| {
                            a.help(texts.plain("help-descriptions-cell-mm"))
                        })
                        .mut_arg("dry_run", |a| {
                            a.help(texts.plain("help-descriptions-dry-run"))
                        })
                })
                .mut_subcommand("accept", |c| {
                    c.about(texts.plain("descriptions-accept-about"))
                        .after_long_help(format!(
                            "{}\n\n{}",
                            texts.plain("descriptions-accept-after-content"),
                            texts.plain("descriptions-accept-after-exit-codes")
                        ))
                        .mut_arg("project", |a| a.help(texts.plain("help-project")))
                        .mut_arg("course", |a| {
                            a.help(texts.plain("help-descriptions-course"))
                        })
                        .mut_arg("dry_run", |a| {
                            a.help(texts.plain("help-descriptions-dry-run"))
                        })
                })
        })
        .mut_subcommand("masks", |c| {
            c.about(texts.plain("masks-about"))
                .mut_subcommand("window", |c| {
                    c.about(texts.plain("masks-window-about"))
                        .after_long_help(format!(
                            "{}\n\n{}",
                            texts.plain("masks-window-after-content"),
                            texts.plain("masks-after-exit-codes")
                        ))
                        .mut_arg("project", |a| a.help(texts.plain("help-project")))
                        .mut_arg("course", |a| {
                            a.help(texts.plain("help-masks-window-course"))
                        })
                        .mut_arg("controls", |a| a.help(texts.plain("help-masks-controls")))
                        .mut_arg("radius", |a| a.help(texts.plain("help-masks-radius")))
                        .mut_arg("radius_for", |a| {
                            a.help(texts.plain("help-masks-radius-for"))
                        })
                        .mut_arg("gap", |a| a.help(texts.plain("help-masks-gap")))
                        .mut_arg("no_start", |a| a.help(texts.plain("help-masks-no-start")))
                        .mut_arg("no_finish", |a| a.help(texts.plain("help-masks-no-finish")))
                        .mut_arg("id", |a| a.help(texts.plain("help-masks-window-id")))
                        .mut_arg("assign", |a| {
                            a.help(texts.plain("help-masks-window-assign"))
                        })
                })
                .mut_subcommand("corridor", |c| {
                    c.about(texts.plain("masks-corridor-about"))
                        .after_long_help(format!(
                            "{}\n\n{}",
                            texts.plain("masks-corridor-after-content"),
                            texts.plain("masks-after-exit-codes")
                        ))
                        .mut_arg("project", |a| a.help(texts.plain("help-project")))
                        .mut_arg("points", |a| a.help(texts.plain("help-masks-points")))
                        .mut_arg("width", |a| a.help(texts.plain("help-masks-width")))
                        .mut_arg("id", |a| a.help(texts.plain("help-masks-corridor-id")))
                        .mut_arg("assign", |a| {
                            a.help(texts.plain("help-masks-corridor-assign"))
                        })
                        .mut_arg("course", |a| {
                            a.help(texts.plain("help-masks-corridor-course"))
                        })
                })
        })
        .mut_subcommand("edit", |c| {
            c.about(texts.plain("edit-about"))
                .mut_arg("project", |a| a.help(texts.plain("help-project")))
                .mut_arg("port", |a| a.help(texts.plain("help-edit-port")))
                .mut_arg("no_browser", |a| a.help(texts.plain("edit-no-browser")))
        })
        .mut_subcommand("update", |c| {
            c.about(texts.plain("update-about"))
                .mut_arg("check", |a| a.help(texts.plain("help-update-check")))
                .mut_arg("yes", |a| a.help(texts.plain("help-update-yes")))
                .mut_arg("version", |a| a.help(texts.plain("help-update-version")))
                .mut_arg("rollback", |a| a.help(texts.plain("help-update-rollback")))
                .mut_arg("mode", |a| a.help(texts.plain("help-update-mode")))
        })
        .mut_subcommand("mcp", |c| {
            c.about(texts.plain("mcp-about")).after_long_help(format!(
                "{}\n\n{}",
                texts.plain("mcp-after-content"),
                texts.plain("mcp-after-exit-codes")
            ))
        })
}

fn main() -> std::process::ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let env = |name: &str| std::env::var(name).ok();
    let fixed_lang = editor::fixed_language(lang_from_args(&args).as_deref(), &env);
    // A double click: the console window closes with the program, so an error must wait for Enter (see
    // `start::hold_console`). A forced start is for tests and never waits.
    let double_click = start::opened_by_double_click(
        cfg!(windows),
        args.len(),
        std::io::stdin().is_terminal(),
        std::io::stdout().is_terminal(),
    );
    let hold = |texts: &Texts, failed: bool| {
        start::hold_console(
            double_click,
            failed,
            &texts.plain("start-press-enter"),
            &mut std::io::stdin().lock(),
            &mut std::io::stderr(),
        );
    };
    let lang = match detect_lang(lang_from_args(&args).as_deref(), &env) {
        Ok(lang) => lang,
        Err(unknown) => {
            // The language of the message itself comes from the environment alone.
            let texts = Texts::new(&detect_lang(None, &env).unwrap_or_else(|_| Lang::english()));
            let available: Vec<String> = unknown.available.iter().map(Lang::code).collect();
            let message = texts.get(
                "error-unknown-lang",
                Some(&args!(
                    "lang" => printable(&unknown.given),
                    "available" => available.join(", "),
                )),
            );
            eprintln!(
                "{}",
                texts.get("error-line", Some(&args!("message" => message)))
            );
            hold(&texts, true);
            return std::process::ExitCode::from(2);
        }
    };
    let texts = Texts::new(&lang);
    {
        let forced = start::forced(env("FREEMAPPER_PRINT_FORCE_START").as_deref());
        if start::is_bare_start(
            cfg!(windows),
            args.len(),
            std::io::stdin().is_terminal(),
            std::io::stdout().is_terminal(),
            forced,
        ) {
            return match start::run(&texts, fixed_lang, start::opens_browser(forced)) {
                Ok(()) => std::process::ExitCode::SUCCESS,
                Err(err) => {
                    let message = printable(&format!("{:#}", op_error(&texts, err)));
                    eprintln!(
                        "{}",
                        texts.get("error-line", Some(&args!("message" => message)))
                    );
                    hold(&texts, true);
                    std::process::ExitCode::from(1)
                }
            };
        }
    }
    let matches = localised_command(&texts).get_matches_from(args);
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    // The MCP server's stdout is the protocol, and a stale file may be an older server still
    // running; it is left alone.
    if !matches!(cli.command, Commands::Mcp) {
        update::background::remove_stale_files();
    }
    // `--json` owns stdout: the update report then goes to stderr.
    let json = owns_stdout(&cli.command);
    let daily = cli
        .command
        .update_check()
        .then(update::background::CheckContext::of_process)
        .and_then(|ctx| update::background::start_background_check(&ctx))
        .map(|daily| daily.stdout_is_data(json));
    let result = match cli.command {
        Commands::Render(args) => render(&texts, &args),
        Commands::Init(args) => init(&texts, &args),
        Commands::Check(args) => check(&texts, &args),
        Commands::Frames(args) => frames(&texts, &args),
        Commands::Export(args) => export(&texts, &args),
        Commands::Numbers(args) => match args.command {
            NumbersCommand::Accept(args) => numbers_accept(&texts, &args),
        },
        Commands::Descriptions(args) => descriptions(&texts, args),
        Commands::Masks(args) => match args.command {
            MasksCommand::Window(args) => masks_window(&texts, &args),
            MasksCommand::Corridor(args) => masks_corridor(&texts, &args),
        },
        Commands::Edit(mut args) => {
            args.lang = fixed_lang;
            // One line on stderr at the start, no page banner (ADR 0060, P4).
            update::background::check_for_server(
                &update::background::CheckContext::of_process(),
                texts.clone(),
                |note| eprintln!("{note}"),
            );
            editor::run(&args, &texts)
                .map(|()| 0)
                .map_err(|err| op_error(&texts, err))
        }
        Commands::Mcp => mcp::run(&texts),
        Commands::Update(args) => update::command::run(
            &texts,
            update::command::Request {
                check: args.check,
                yes: args.yes,
                version: args.version,
                rollback: args.rollback,
                mode: args.mode.map(Into::into),
            },
        ),
    };
    // Only a command that ended with exit code 0 counts as a success: mode `install` waits for the
    // next clean run (ADR 0060, P5).
    let command_ok = matches!(result, Ok(0));
    let code = match result {
        Ok(code) => std::process::ExitCode::from(code),
        Err(err) => {
            // Errors can quote map content, so they get the same escaping as the notes.
            let message = printable(&format!("{err:#}"));
            eprintln!(
                "{}",
                texts.get("error-line", Some(&args!("message" => message)))
            );
            let code = if err.downcast_ref::<UsageError>().is_some() {
                2
            } else {
                1
            };
            std::process::ExitCode::from(code)
        }
    };
    // After the command's own output, its error included.
    if let Some(report) = daily.and_then(|daily| daily.finish(&texts, command_ok)) {
        report.print(json);
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_commands_own_stdout() {
        let texts = Texts::new(&text::available()[0]);
        let parse = |args: &[&str]| {
            let m = localised_command(&texts).get_matches_from(args.iter().copied());
            Cli::from_arg_matches(&m).unwrap()
        };
        for (args, owns) in [
            (&["freemapper-print", "check", "p", "--json"][..], true),
            (&["freemapper-print", "export", "p", "--json"][..], true),
            (&["freemapper-print", "check", "p"][..], false),
            (&["freemapper-print", "export", "p"][..], false),
            (
                &["freemapper-print", "init", "p", "--map", "m.omap"][..],
                false,
            ),
        ] {
            assert_eq!(owns_stdout(&parse(args).command), owns, "{args:?}");
        }
    }

    /// The command line passes no limit: 250 notes stay 250 (the MCP server would cut at 200).
    #[test]
    fn json_documents_are_not_cut_at_200() {
        let texts = Texts::new(&text::available()[0]);
        let notices = || -> Vec<ops::note::Notice> {
            (0..250)
                .map(|_| {
                    ops::note::Notice::sheet(
                        None,
                        SheetNote::DescriptionOmitted {
                            course: "A".to_string(),
                        },
                    )
                })
                .collect()
        };
        let checked = ops::check::CheckResult {
            map_scale: 15000,
            map_file: Vec::new(),
            course_file: Some(notices()),
            courses: Vec::new(),
            layouts: Vec::new(),
            variations: Vec::new(),
        };
        let doc = serde_json::to_value(check_document(&texts, &checked)).unwrap();
        assert_eq!(doc["course_file"].as_array().unwrap().len(), 250);
        assert!(doc.get("more").is_none(), "{doc}");
        let exported = ops::export::ExportResult {
            mode: ops::export::ExportMode::Courses,
            out_dir: PathBuf::from("out"),
            map_file: Vec::new(),
            course_file: Some(notices()),
            pages: Vec::new(),
            files: Vec::new(),
        };
        let doc = serde_json::to_value(export_document(&texts, &exported)).unwrap();
        assert_eq!(doc["notes"].as_array().unwrap().len(), 250);
        assert!(doc.get("more").is_none(), "{doc}");
    }

    #[test]
    fn description_notes_render_with_their_values() {
        let c = || "Kurz".to_string();
        let notes = [
            SheetNote::DescriptionBelowStandard {
                course: c(),
                cell_mm: 4.5,
            },
            SheetNote::DescriptionBelowMinimum {
                course: c(),
                cell_mm: 4.5,
                min_mm: 5.5,
            },
            SheetNote::DescriptionOmitted { course: c() },
            SheetNote::DescriptionOnBackPage { course: c() },
            SheetNote::DescriptionCoversElement {
                course: c(),
                id: "logo1".to_string(),
            },
            SheetNote::DescriptionCoversNumber {
                course: c(),
                controls: vec!["31".to_string(), "47".to_string()],
            },
        ];
        let want: [&[&str]; 6] = [
            &["4#5"],
            &["4#5", "5#5"],
            &[],
            &[],
            &["logo1", "Element"],
            &["31, 47", "back"],
        ];
        for lang in text::available() {
            let texts = Texts::new(&lang);
            let de = lang.code().as_str() == "de";
            for (note, parts) in notes.iter().zip(want) {
                let line = sheet_note_line(&texts, note);
                assert!(line.contains("Kurz"), "{line}");
                assert!(!line.contains("note-description"), "{line}");
                for part in parts {
                    let part = if part.contains('#') {
                        part.replace('#', if de { "," } else { "." })
                    } else if *part == "Element" && !de {
                        "element".to_string()
                    } else {
                        part.to_string()
                    };
                    assert!(line.contains(&part), "{line} lacks {part}");
                }
            }
            let covers = sheet_note_line(&texts, &notes[4]);
            let move_hint = if de {
                "Verschieben Sie die Beschreibung oder das Element."
            } else {
                "Move the description or the element."
            };
            assert!(covers.contains(move_hint), "{covers}");
            // Each id maps to its own message: the texts differ from each other.
            let lines: std::collections::HashSet<_> =
                notes.iter().map(|n| sheet_note_line(&texts, n)).collect();
            assert_eq!(lines.len(), 6);
        }
    }

    #[test]
    fn every_din_paper_has_its_name_and_its_switch() {
        let switches = [
            PaperArg::A6,
            PaperArg::A5,
            PaperArg::A4,
            PaperArg::A3,
            PaperArg::A2,
        ];
        let names = switches.map(|s| paper_name(Paper::from(s)));
        assert_eq!(names, ["A6", "A5", "A4", "A3", "A2"]);
    }

    fn report() -> PrintReport {
        PrintReport {
            page_mm: (297.0, 210.0),
            print_scale: 4000,
            geometry_factor: 1.0,
            symbol_factor: 1.0,
            non_standard_scale: false,
            overflow_mm: None,
            skipped_objects: 0,
            unknown_type_objects: 0,
            truncated_objects: 0,
            objects_not_drawn_page_limit: 0,
            dropped_pattern_objects: 0,
            substituted_fonts: vec![],
            missing_glyphs: vec![],
            source_objects: vec![],
        }
    }

    fn lines(r: &PrintReport, paper: PaperArg) -> Vec<String> {
        report_lines(
            &Texts::new(&Lang::english()),
            r,
            paper,
            OrientationArg::Auto,
            MapKind::Sprint,
            4000,
            Path::new("o.pdf"),
        )
    }

    #[test]
    fn empty_report_has_summary_and_reminder_only() {
        let l = lines(&report(), PaperArg::A4);
        assert_eq!(l.len(), 2, "{l:?}");
        assert!(
            l[0].contains("A4 landscape") && l[0].contains("1:4000"),
            "{l:?}"
        );
        assert!(l[1].contains("actual size"), "{l:?}");
    }

    #[test]
    fn full_report_has_every_note_in_order() {
        let r = PrintReport {
            overflow_mm: Some((12.34, 0.04)),
            skipped_objects: 3,
            truncated_objects: 2,
            substituted_fonts: vec!["Comic Sans".into(), "Papyrus".into()],
            missing_glyphs: vec!['Ж', '猫'],
            source_objects: vec![],
            ..report()
        };
        let l = lines(&r, PaperArg::A4);
        assert_eq!(l.len(), 7, "{l:?}");
        assert!(
            l[1].contains("does not fit") && l[1].contains("12.3 mm too wide"),
            "{l:?}"
        );
        assert!(
            l[1].contains("0.1 mm too tall") && l[1].contains("A3"),
            "{l:?}"
        );
        assert!(l[2].contains("3 objects are not drawn"), "{l:?}");
        assert!(
            l[3].contains("2 objects were simplified or cut short"),
            "{l:?}"
        );
        assert!(l[4].contains("Comic Sans, Papyrus"), "{l:?}");
        assert!(l[5].contains("no glyph") && l[5].contains("Ж 猫"), "{l:?}");
        assert!(l[6].contains("actual size"), "{l:?}");
    }

    #[test]
    fn limit_notes_name_their_cause() {
        let r = PrintReport {
            unknown_type_objects: 2,
            objects_not_drawn_page_limit: 17,
            dropped_pattern_objects: 1,
            ..report()
        };
        let l = lines(&r, PaperArg::A4);
        assert_eq!(l.len(), 5, "{l:?}");
        assert!(l[1].contains("2 objects are not drawn") && l[1].contains("object type"));
        assert!(l[2].contains("17 objects are not drawn") && l[2].contains("drawing limit"));
        assert!(
            l[3].contains("1 object is drawn without an area pattern"),
            "{l:?}"
        );
    }

    #[test]
    fn every_sheet_note_has_a_text_with_its_fields() {
        let s = |v: &str| v.to_string();
        let mut notes: Vec<(SheetNote, Vec<&str>)> = vec![
            (
                SheetNote::ElementOutsidePage { id: s("logo1") },
                vec!["logo1"],
            ),
            (
                SheetNote::FooterOutsidePage {
                    content: FooterContent::Credit,
                },
                vec![],
            ),
            (
                SheetNote::ElementOverlapsMap { id: s("logo1") },
                vec!["logo1"],
            ),
            (
                SheetNote::FooterOverlapsMap {
                    content: FooterContent::CopyrightAndCredit,
                },
                vec!["margin_mm"],
            ),
            (SheetNote::LargerThanA3, vec!["A3"]),
            (
                SheetNote::MissingScaleOrContour {
                    layout: s("L1"),
                    missing: vec![
                        MissingItem::PrintScaleText,
                        MissingItem::ContourText,
                        MissingItem::ContourValue,
                    ],
                },
                vec![
                    "L1",
                    "{print_scale}",
                    "{contour_interval}",
                    "map.contour_interval_m",
                ],
            ),
            (SheetNote::NorthLinesAdded { count: 7 }, vec!["7"]),
            (
                SheetNote::MapCropped {
                    overflow_mm: (0.0, 14.0),
                },
                vec!["14", "map_frame.crop"],
            ),
            (
                SheetNote::NorthLinesWithoutSymbol { count: 3 },
                vec!["3", "601"],
            ),
            (
                SheetNote::CopyrightTruncated {
                    layout: s("L1"),
                    total: 9,
                    shown: 5,
                },
                vec!["L1", "9", "5"],
            ),
            (
                SheetNote::LogoSkipped {
                    id: s("logo1"),
                    file: Some(PathBuf::from("logos/x.png")),
                    reason: LogoSkipReason::Undecodable {
                        error: s("broken file"),
                    },
                },
                vec!["logo1", "logos/x.png", "broken file"],
            ),
            (
                SheetNote::LogoSimplified {
                    id: s("logo1"),
                    reason: LogoSimplification::ClipPath,
                },
                vec!["logo1"],
            ),
            (
                SheetNote::UnknownPlaceholder {
                    id: s("t1"),
                    name: s("curse"),
                },
                vec!["t1", "{curse}"],
            ),
            (
                SheetNote::UnknownPart {
                    layout: s("L1"),
                    name: s("courses"),
                },
                vec!["L1", "courses"],
            ),
            (
                SheetNote::CreditLineMoved { id: s("credit") },
                vec!["credit"],
            ),
            (
                SheetNote::CopyrightLineCut {
                    line: s("© Someone, a very long line"),
                },
                vec!["© Someone, a very long line"],
            ),
            (
                SheetNote::FooterCoversElement {
                    id: s("bar1"),
                    content: FooterContent::Copyright,
                },
                vec!["bar1"],
            ),
            (
                SheetNote::MissingScaleCheckBar { layout: s("L1") },
                vec!["L1", "scale_check_bar"],
            ),
            (
                SheetNote::CourseOutsideFrame {
                    course: s("D/H 12"),
                    controls: vec![s("31"), s("47")],
                },
                vec!["D/H 12", "31, 47", "map_frame.centre_map_mm"],
            ),
            (
                SheetNote::DefaultLayout {
                    course: s("Kurz"),
                    layout: s("a4"),
                },
                vec!["Kurz", "a4"],
            ),
            (
                SheetNote::NoDescriptionBox {
                    course: s("Kurz"),
                    reason: NoBoxReason::IofXml,
                },
                vec!["Kurz", "IOF"],
            ),
            (
                SheetNote::NoDescriptionBox {
                    course: s("Kurz"),
                    reason: NoBoxReason::NoElement,
                },
                vec!["Kurz", "control_descriptions"],
            ),
            (
                SheetNote::NoDescriptionBox {
                    course: s("Kurz"),
                    reason: NoBoxReason::OutsidePage,
                },
                vec!["Kurz", "cell_mm"],
            ),
            (
                SheetNote::NoDescriptionBox {
                    course: s("Kurz"),
                    reason: NoBoxReason::NoDescriptions,
                },
                vec!["Kurz", "Purple Pen"],
            ),
            (
                SheetNote::ElementCoversCourse {
                    element: s("descriptions"),
                    controls: vec![s("S1"), s("31")],
                },
                vec!["descriptions", "S1, 31"],
            ),
            (
                SheetNote::UnknownDescriptionSymbol {
                    course: s("Kurz"),
                    id: s("99.9"),
                },
                vec!["Kurz", "99.9"],
            ),
            (SheetNote::OverprintCut { course: s("Kurz") }, vec!["Kurz"]),
            (
                SheetNote::MasksCapped {
                    course: s("Kurz"),
                    applied: 1000,
                    total: 2345,
                },
                vec!["Kurz", "1000", "2345"],
            ),
            (
                SheetNote::ControlInMaskedArea {
                    course: s("Kurz"),
                    controls: vec![
                        StopName::Start(s("S1")),
                        StopName::Control(s("31")),
                        StopName::Control(s("32")),
                        StopName::Finish(s("F1")),
                    ],
                },
                vec!["Kurz", "31", "32"],
            ),
            (
                SheetNote::ControlInMaskedArea {
                    course: s("Kurz"),
                    controls: vec![StopName::Control(s("32"))],
                },
                vec!["Kurz", "32"],
            ),
            (
                SheetNote::MaskCoversNothing {
                    course: s("Kurz"),
                    mask: s("fenster"),
                },
                vec!["Kurz", "fenster"],
            ),
            (
                SheetNote::WhiteOutsCoverNothing {
                    course: s("Kurz"),
                    ids: vec![s("whiteout-1"), s("whiteout-3")],
                },
                vec!["Kurz", "whiteout-1", "whiteout-3"],
            ),
            (
                SheetNote::WhiteOutsCoverNothing {
                    course: s("Kurz"),
                    ids: (1..=12).map(|i| format!("whiteout-{i}")).collect(),
                },
                vec!["Kurz", "whiteout-10", "12", "2"],
            ),
            (
                SheetNote::ElementCoversWindow {
                    course: s("Kurz"),
                    element: s("descriptions"),
                    mask: s("fenster"),
                },
                vec!["Kurz", "descriptions", "fenster"],
            ),
            (
                SheetNote::MaskLeavesNoWindow {
                    course: s("Kurz"),
                    mask: s("fenster"),
                },
                vec!["Kurz", "fenster"],
            ),
            (
                SheetNote::MaskCheckLimited { course: s("Kurz") },
                vec!["Kurz"],
            ),
            (
                SheetNote::Mask(MaskNote::MaskUnused { id: s("spare") }),
                vec!["spare", "[[masks]]"],
            ),
            (
                SheetNote::Mask(MaskNote::WhiteOutByNumber {
                    course: s("Kurz"),
                    id: s("whiteout-2"),
                    centre: [-12.25, 40.0],
                    stand_in: false,
                }),
                vec!["Kurz", "whiteout-2", "-12", "40", "Purple Pen"],
            ),
            (
                SheetNote::Mask(MaskNote::WhiteOutByNumber {
                    course: s("Kurz"),
                    id: s("whiteout-2"),
                    centre: [-12.25, 40.0],
                    stand_in: true,
                }),
                vec!["Kurz", "whiteout-2", "[[masks]]", "-12", "40", "Purple Pen"],
            ),
            (
                SheetNote::MapCroppedToCourse {
                    overflow_mm: (12.0, 0.0),
                },
                vec!["12"],
            ),
            (
                SheetNote::CoursePlaceholderNotFilled {
                    element: s("t2"),
                    name: s("length_km"),
                },
                vec!["t2", "{length_km}"],
            ),
            (
                SheetNote::CourseValueUnknown {
                    course: s("Kurz"),
                    id: s("t1"),
                    name: s("climb_m"),
                },
                vec!["Kurz", "t1", "{climb_m}"],
            ),
            (
                SheetNote::Course(CourseNote::UnknownElement(s("Gizmo"))),
                vec!["Gizmo"],
            ),
            (
                SheetNote::Course(CourseNote::Forked {
                    family: s("Staffel"),
                    variants: vec![s("A1"), s("A2")],
                }),
                vec!["Staffel", "A1", "A2"],
            ),
            (
                SheetNote::Course(CourseNote::AlternativeControls(s("Lang"))),
                vec!["Lang"],
            ),
            (SheetNote::Course(CourseNote::NotesTruncated), vec![]),
            (SheetNote::Course(CourseNote::WhiteOutLaterInM4), vec![]),
            (SheetNote::Course(CourseNote::NoDescriptions), vec![]),
            (
                SheetNote::Course(CourseNote::MapIssueAsStart(s("ISSUE1"))),
                vec!["ISSUE1"],
            ),
            (
                SheetNote::Course(CourseNote::Variations(s("Schleife"))),
                vec!["Schleife"],
            ),
            (SheetNote::Fit(FitNote::YUpDetected), vec![]),
            (
                SheetNote::Fit(FitNote::OrientationAssumed),
                vec!["course_y_axis", "[sources]"],
            ),
            (
                SheetNote::Fit(FitNote::AxisAgainstFormat {
                    set: YAxis::Down,
                    format: YAxis::Up,
                }),
                vec!["course_y_axis = \"down\"", "Purple Pen"],
            ),
            (SheetNote::Fit(FitNote::ScaleUnchecked), vec![]),
            (
                SheetNote::Fit(FitNote::GeorefChecked {
                    controls: 4,
                    metres: 3.25,
                }),
                vec!["4", "3"],
            ),
            (
                SheetNote::Fit(FitNote::GeorefSkipped(SkipReason::NotGeoreferenced)),
                vec![],
            ),
            (
                SheetNote::Fit(FitNote::GeorefSkipped(SkipReason::UnsupportedCrs(s(
                    "EPSG:31467",
                )))),
                vec!["EPSG:31467", "UTM"],
            ),
            (
                SheetNote::Fit(FitNote::GeorefSkipped(SkipReason::NoLatLng)),
                vec![],
            ),
            (
                SheetNote::Fit(FitNote::GeorefSkipped(SkipReason::CheckOff)),
                vec![],
            ),
            (
                SheetNote::Fit(FitNote::GeorefCheckOff),
                vec!["course_georef_check"],
            ),
            (
                SheetNote::Fit(FitNote::PlacedByGeoref(vec![s("33")])),
                vec!["33"],
            ),
            (
                SheetNote::Stale(Stale::Assignment { course: s("Alt") }),
                vec!["Alt"],
            ),
            (
                SheetNote::Stale(Stale::Correction {
                    control: s("47"),
                    scope: CorrectionScope::Layout(s("a3")),
                }),
                vec!["47", "a3"],
            ),
            (
                SheetNote::Stale(Stale::Correction {
                    control: s("48"),
                    scope: CorrectionScope::Course(s("Kurz")),
                }),
                vec!["48", "Kurz"],
            ),
            (
                SheetNote::Stale(Stale::CorrectionOverridesChangedBase { control: s("49") }),
                vec!["49"],
            ),
            (
                SheetNote::Stale(Stale::Mask {
                    course: s("Kurz"),
                    mask: s("whiteout-9"),
                }),
                vec!["Kurz", "whiteout-9"],
            ),
            (
                SheetNote::Stale(Stale::VariationRow {
                    table: freemapper_print::courses::RowTable::Assignment,
                    course: s("Gabel A"),
                    base: s("Gabel"),
                }),
                vec!["Gabel A", "[[assignments]]"],
            ),
            (
                SheetNote::Stale(Stale::VariationRow {
                    table: freemapper_print::courses::RowTable::Correction,
                    course: s("Gabel B"),
                    base: s("Gabel"),
                }),
                vec!["Gabel B", "[[numbers]]"],
            ),
            (
                SheetNote::Stale(Stale::VariationRow {
                    table: freemapper_print::courses::RowTable::DescriptionPlacement,
                    course: s("Gabel C"),
                    base: s("Gabel"),
                }),
                vec!["Gabel C", "[[description_placements]]"],
            ),
            (
                SheetNote::Stale(Stale::VariationsOnPlainCourse { course: s("Kurz") }),
                vec!["Kurz", "variations"],
            ),
            (
                SheetNote::NumberConflict(NumberConflict {
                    course: s("Kurz"),
                    control: s("31"),
                    conflicts: vec![
                        Conflict::Symbol(s("32")),
                        Conflict::Leg(s("S1"), s("31")),
                        Conflict::Number(s("33")),
                        Conflict::Element(s("title")),
                        Conflict::OutsideFrame,
                        Conflict::MapSymbol {
                            line: false,
                            code: s("204"),
                            count: 2,
                        },
                        Conflict::MapSymbol {
                            line: true,
                            code: s("506"),
                            count: 1,
                        },
                    ],
                    proposal: freemapper_print::course::NumberPlacement {
                        direction: 112.5,
                        gap_mm: 0.8,
                    },
                    free: true,
                    searched: true,
                }),
                vec![
                    "Kurz", "31", "32", "S1", "33", "title", "112", "5°", "0", "8 mm", "2 ", "204",
                    "506",
                ],
            ),
            (
                SheetNote::NumberConflict(NumberConflict {
                    course: s("Kurz"),
                    control: s("32"),
                    conflicts: vec![Conflict::MapSymbol {
                        line: true,
                        code: s("501.1"),
                        count: 3,
                    }],
                    proposal: freemapper_print::course::NumberPlacement {
                        direction: 45.0,
                        gap_mm: 0.5,
                    },
                    free: false,
                    searched: true,
                }),
                vec!["Kurz", "32", "501", "3 ", "45°"],
            ),
            (
                SheetNote::NumberConflict(NumberConflict {
                    course: s("Kurz"),
                    control: s("33"),
                    conflicts: vec![Conflict::Symbol(s("31"))],
                    proposal: freemapper_print::course::NumberPlacement {
                        direction: 45.0,
                        gap_mm: 0.5,
                    },
                    free: false,
                    searched: false,
                }),
                vec!["Kurz", "33"],
            ),
            (
                SheetNote::NumberSearchLimited { course: s("Kurz") },
                vec!["Kurz"],
            ),
            (
                SheetNote::NumberGapOutOfRange {
                    course: s("Kurz"),
                    control: s("31"),
                    gap_mm: 0.25,
                    min: 0.5,
                    max: 5.0,
                },
                vec!["Kurz", "31", "25 mm", "5 mm"],
            ),
        ];
        // Each kind of masked object, once and several times.
        for kind in [
            MaskedObject::MarkedRoute,
            MaskedObject::CrossingPoint,
            MaskedObject::ForbiddenRoute,
            MaskedObject::Boundary,
            MaskedObject::OutOfBoundsArea,
            MaskedObject::DangerousArea,
            MaskedObject::Text,
        ] {
            for count in [1, 7] {
                let fields = if count == 1 {
                    vec!["Kurz"]
                } else {
                    vec!["Kurz", "7 "]
                };
                notes.push((
                    SheetNote::OverprintInMaskedArea {
                        course: s("Kurz"),
                        kind,
                        count,
                    },
                    fields,
                ));
            }
        }
        for lang in text::available() {
            let texts = Texts::new(&lang);
            let mut seen = std::collections::HashSet::new();
            let (info, note_word) = match lang.code().as_str() {
                "de" => ("Zur Information: ", "Hinweis: "),
                _ => ("Info: ", "Note: "),
            };
            for (note, fields) in &notes {
                let line = sheet_note_line(&texts, note);
                // Notes that do not count toward the exit code say so in their prefix.
                let prefix = if note.is_info() { info } else { note_word };
                assert!(line.starts_with(prefix), "{line}");
                assert!(!line.starts_with("note-"), "{line}");
                assert!(seen.insert(line.clone()), "two notes share {line}");
                for f in fields {
                    assert!(line.contains(f), "{}: {f} missing in {line}", lang.code());
                }
            }
        }
    }

    /// Every note about the variations has its own text in each language, with what it names, and the prefix of
    /// its weight: an error stops the export.
    #[test]
    fn every_variation_note_has_its_own_text() {
        use freemapper_print::course::{Shape, VariationError as V};
        let s = |t: &str| t.to_string();
        let mut notes: Vec<(VariationNote, Vec<&str>)> = vec![
            (
                VariationNote::Unchosen {
                    course: s("Schleife"),
                    count: 6,
                    codes: vec![s("ABC"), s("ACB")],
                },
                vec![
                    "Schleife",
                    "6 ",
                    "ABC, ACB",
                    "--variant",
                    "variations",
                    "[sources] assignments",
                ],
            ),
            (
                VariationNote::Unchosen {
                    course: s("Acht"),
                    count: 40320,
                    codes: Vec::new(),
                },
                vec!["Acht", "40320", "--variant"],
            ),
            (
                VariationNote::Unchosen {
                    course: s("Riesig"),
                    count: u64::MAX,
                    codes: Vec::new(),
                },
                vec!["Riesig", "18"],
            ),
            (
                VariationNote::Unknown {
                    course: s("Gabel"),
                    code: s("abc"),
                    valid: vec![s("A"), s("B")],
                },
                vec!["Gabel", "abc", "A, B"],
            ),
            (
                VariationNote::TooMany {
                    course: s("Gabel"),
                    chosen: 501,
                    max: 500,
                },
                vec!["Gabel", "501", "500"],
            ),
            (
                VariationNote::AssignmentsUnmatched {
                    course: s("Gabel"),
                    codes: vec![s("C"), s("D")],
                },
                vec!["Gabel C", "Gabel D"],
            ),
            (
                VariationNote::FamilyUnknown {
                    families: vec![s("Staffel")],
                    more: 0,
                },
                vec!["Staffel"],
            ),
            (
                VariationNote::FamilyUnknown {
                    families: vec![s("F1"), s("F2")],
                    more: 99_998,
                },
                vec!["F1", "F2", "99998"],
            ),
            (
                VariationNote::TeamRowsUnmatched {
                    rows: 3,
                    courses: vec![s("Gabel"), s("Unbekannt X")],
                },
                vec!["3", "Gabel", "Unbekannt X"],
            ),
            (
                VariationNote::TeamRowsUnmatched {
                    rows: 30,
                    courses: vec![s("Gabel")],
                },
                vec!["30", "Gabel"],
            ),
            (
                VariationNote::TooManyInAll {
                    chosen: 2001,
                    max: 2000,
                },
                vec!["2001", "2000"],
            ),
            (
                VariationNote::NameTaken {
                    course: s("Gabel"),
                    name: s("Gabel A"),
                },
                vec!["Gabel", "Gabel A", "Purple Pen"],
            ),
            (
                VariationNote::ControlNotVisited {
                    course: s("Gabel B"),
                    control: s("34"),
                },
                vec!["Gabel B", "34"],
            ),
        ];
        let reasons = [
            V::UnknownKind {
                id: 7,
                value: s("split"),
            },
            V::MissingEnd { id: 7 },
            V::MissingBranches { id: 7 },
            V::BranchesWithoutVariation { id: 7 },
            V::Undefined { id: 7 },
            V::Mismatch { id: 7 },
            V::Unreachable { id: 7 },
            V::UsedTwice { id: 7 },
            V::TooManyBranches,
            V::TooDeep,
            V::Unverified {
                shape: Shape::LoopInLoopBody,
            },
            V::Unverified {
                shape: Shape::TwoForksInLoopBody,
            },
            V::Unverified {
                shape: Shape::SplitInForkInLoopBody,
            },
            V::Unverified {
                shape: Shape::DeepNesting,
            },
            V::Unverified {
                shape: Shape::LoopAtEnd,
            },
            V::Unverified {
                shape: Shape::LoopAtStart,
            },
            V::Score,
            V::Control { id: 7 },
            V::TooManyStops,
            V::TooLarge,
        ];
        for reason in reasons {
            notes.push((
                VariationNote::Unreadable {
                    course: s("Wirr"),
                    reason,
                },
                vec!["Wirr"],
            ));
        }
        for lang in text::available() {
            let texts = Texts::new(&lang);
            let mut seen = std::collections::HashSet::new();
            let (info, note_word, error) = match lang.code().as_str() {
                "de" => ("Zur Information: ", "Hinweis: ", "Fehler: "),
                _ => ("Info: ", "Note: ", "Error: "),
            };
            for (note, fields) in &notes {
                let line = variation_note_line(&texts, note);
                let prefix = if note.is_info() {
                    info
                } else if note.is_error() {
                    error
                } else {
                    note_word
                };
                assert!(line.starts_with(prefix), "{line}");
                assert!(!line.contains("note-") && !line.contains('{'), "{line}");
                assert!(seen.insert(line.clone()), "two notes share {line}");
                for f in fields {
                    assert!(line.contains(f), "{}: {f} missing in {line}", lang.code());
                }
                // The reason is in the language of the texts, not core's English.
                if let (VariationNote::Unreadable { reason, .. }, "de") =
                    (note, lang.code().as_str())
                {
                    assert!(!line.contains(&reason.to_string()), "{line}");
                }
            }
        }
    }

    /// Every logo reason, with details that name themselves.
    fn all_logo_reasons() -> Vec<LogoSkipReason> {
        use LogoSkipReason::*;
        let detail = |d: &str| d.to_string();
        vec![
            NeedsFileAndWidth,
            NotFound,
            Unreadable {
                error: detail("os-error-text"),
            },
            NotAFile,
            FileTooLarge,
            UnknownFormat,
            TooManyPixels {
                width: 6000,
                height: 5000,
            },
            TooWideOrHigh {
                width: 70000,
                height: 2,
            },
            Undecodable {
                error: detail("decoder-text"),
            },
            DecoderLimit,
            SvgNotUtf8,
            SvgUnreadable {
                error: detail("xml-text"),
            },
            SvgUnsupported {
                what: detail("the element <text>"),
            },
            SvgTooComplex {
                what: detail("more than 20 000 path segments"),
            },
            CannotSize,
            PixelBudget,
            SvgBudget,
        ]
    }

    #[test]
    fn logo_reasons_have_texts_in_every_language() {
        let simplifications = [
            LogoSimplification::Gradient,
            LogoSimplification::Pattern,
            LogoSimplification::Opacity,
            LogoSimplification::Dashes,
            LogoSimplification::Image,
            LogoSimplification::Text,
            LogoSimplification::ClipPath,
        ];
        for lang in text::available() {
            let texts = Texts::new(&lang);
            let mut seen = std::collections::HashSet::new();
            for reason in all_logo_reasons() {
                let note = SheetNote::LogoSkipped {
                    id: "logo1".into(),
                    file: Some(PathBuf::from("logos/x.svg")),
                    reason: reason.clone(),
                };
                let line = sheet_note_line(&texts, &note);
                assert!(!line.contains("logo-reason"), "{line}");
                assert!(seen.insert(line.clone()), "two reasons share {line}");
                if reason != LogoSkipReason::NeedsFileAndWidth {
                    assert!(line.contains("logos/x.svg"), "{line}");
                }
                // Details come through as they are.
                for d in [
                    "os-error-text",
                    "decoder-text",
                    "xml-text",
                    "<text>",
                    "20 000",
                ] {
                    if reason.to_string().contains(d) {
                        assert!(line.contains(d), "{d} missing in {line}");
                    }
                }
                if lang.code() == "de" {
                    // No English remedy reaches a German run.
                    for english in ["export the logo", "save it", "not found", "on this sheet"] {
                        assert!(!line.contains(english), "{line}");
                    }
                }
            }
            for reason in simplifications {
                let line = sheet_note_line(
                    &texts,
                    &SheetNote::LogoSimplified {
                        id: "logo1".into(),
                        reason,
                    },
                );
                assert!(!line.contains("logo-simplified"), "{line}");
                assert!(seen.insert(line.clone()), "two reasons share {line}");
                if lang.code() == "de" {
                    assert!(!line.contains(&reason.to_string()), "{line}");
                }
            }
        }
    }

    #[test]
    fn footer_notes_name_only_what_the_footer_holds() {
        let notes = |content| {
            [
                SheetNote::FooterOverlapsMap { content },
                SheetNote::FooterOutsidePage { content },
                SheetNote::FooterCoversElement {
                    id: "bar".into(),
                    content,
                },
            ]
        };
        for (lang, copyright, credit) in [
            ("en", "copyright lines", "credit line"),
            ("de", "Quellenangaben", "Namensnennung"),
        ] {
            let texts = Texts::new(
                &text::available()
                    .into_iter()
                    .find(|l| l.code() == lang)
                    .unwrap(),
            );
            for n in notes(FooterContent::Copyright) {
                let line = sheet_note_line(&texts, &n);
                assert!(line.contains(copyright) && !line.contains(credit), "{line}");
            }
            for n in notes(FooterContent::Credit) {
                let line = sheet_note_line(&texts, &n);
                assert!(line.contains(credit) && !line.contains(copyright), "{line}");
            }
            for n in notes(FooterContent::CopyrightAndCredit) {
                let line = sheet_note_line(&texts, &n);
                assert!(line.contains(credit), "{line}");
            }
            // The covers-element text holds in every position: no "inside the map frame".
            let line = sheet_note_line(&texts, &notes(FooterContent::Credit)[2]);
            assert!(
                !line.contains("inside the map frame") && !line.contains("im Kartenausschnitt"),
                "{line}"
            );
        }
    }

    #[test]
    fn notes_cannot_inject_escape_sequences() {
        let line = sheet_note_line(
            &Texts::new(&Lang::english()),
            &SheetNote::UnknownPart {
                layout: "a\u{1b}[2J".into(),
                name: "\u{202e}x".into(),
            },
        );
        assert!(
            !line.contains('\u{1b}') && !line.contains('\u{202e}'),
            "{line:?}"
        );
    }

    #[test]
    fn printable_keeps_newline_and_tab_readable() {
        assert_eq!(
            printable("a\nb\tc\u{1b}d\u{202e}"),
            "a\\nb\\tc\\u{1b}d\\u{202e}"
        );
    }

    #[test]
    fn zero_overflow_prints_no_note() {
        let r = PrintReport {
            overflow_mm: Some((0.0, 0.0)),
            ..report()
        };
        assert_eq!(lines(&r, PaperArg::A4).len(), 2);
    }

    #[test]
    fn hint_names_the_next_allowed_scale_only() {
        let r = PrintReport {
            overflow_mm: Some((1.0, 0.0)),
            ..report()
        };
        let l = lines(&r, PaperArg::A4);
        assert!(
            l[1].contains("for example 1:5000 (not standard, for training only)."),
            "{l:?}"
        );
        let r = PrintReport {
            print_scale: 3000,
            symbol_factor: 4.0 / 3.0,
            ..r
        };
        let l = lines(&r, PaperArg::A4);
        assert!(l[1].ends_with("for example 1:4000."), "{l:?}");
        let r = PrintReport {
            print_scale: 5000,
            ..r
        };
        let l = lines(&r, PaperArg::A4);
        assert!(!l[1].contains("for example"), "{l:?}");
        assert!(
            l[1].contains("a print scale with a larger number."),
            "{l:?}"
        );
    }

    #[test]
    fn non_standard_scale_warns() {
        let r = PrintReport {
            print_scale: 5000,
            non_standard_scale: true,
            ..report()
        };
        let l = lines(&r, PaperArg::A4);
        assert_eq!(l.len(), 3, "{l:?}");
        assert_eq!(
            l[1],
            "Warning: 1:5000 is not a standard scale for sprint maps. The map is reduced and the \
             symbols keep their 1:4000 size. Use this print for training only."
        );
    }

    #[test]
    fn a_free_scale_that_enlarges_the_symbols_does_not_claim_a_reduction() {
        let r = PrintReport {
            print_scale: 2000,
            symbol_factor: 2.0,
            non_standard_scale: true,
            ..report()
        };
        let l = lines(&r, PaperArg::A4);
        assert_eq!(l.len(), 3, "{l:?}");
        assert_eq!(
            l[1],
            "Warning: 1:2000 is not a standard scale for sprint maps. The standard gives no symbol \
             size for it, so the symbols grow from their 1:4000 size by the same rule. Use this \
             print for training only."
        );
        // A reduction without a table row keeps the old text.
        let r = PrintReport {
            print_scale: 6000,
            ..r
        };
        assert!(lines(&r, PaperArg::A4)[1].contains("The map is reduced"));
    }

    #[test]
    fn other_orientation_hint_only_after_an_explicit_choice() {
        let r = PrintReport {
            overflow_mm: Some((1.0, 0.0)),
            ..report()
        };
        assert!(!lines(&r, PaperArg::A4)[1].contains("orientation"));
        let explicit = report_lines(
            &Texts::new(&Lang::english()),
            &r,
            PaperArg::A4,
            OrientationArg::Landscape,
            MapKind::Sprint,
            4000,
            Path::new("o.pdf"),
        );
        assert!(
            explicit[1].contains("the other orientation"),
            "{explicit:?}"
        );
    }

    #[test]
    fn single_object_uses_singular() {
        let r = PrintReport {
            skipped_objects: 1,
            truncated_objects: 1,
            ..report()
        };
        let l = lines(&r, PaperArg::A4).join("\n");
        assert!(l.contains("1 object is not drawn"), "{l}");
        assert!(l.contains("1 object was simplified"), "{l}");
    }

    #[test]
    fn single_axis_overflow_names_only_that_axis() {
        let r = PrintReport {
            overflow_mm: Some((0.0, 3.9)),
            ..report()
        };
        let l = lines(&r, PaperArg::A3);
        assert!(l[1].contains("3.9 mm too tall"), "{l:?}");
        assert!(!l[1].contains("too wide"), "{l:?}");
        assert!(!l[1].contains("A3"), "no A3 hint on A3 paper: {l:?}");
        let r = PrintReport {
            overflow_mm: Some((58.0, 0.0)),
            ..report()
        };
        let l = lines(&r, PaperArg::A4);
        assert!(
            l[1].contains("58.0 mm too wide") && !l[1].contains("too tall"),
            "{l:?}"
        );
    }

    #[test]
    fn map_text_cannot_inject_escape_sequences() {
        let r = PrintReport {
            substituted_fonts: vec!["Evil\u{1b}[2J".into()],
            missing_glyphs: vec!['\u{1b}', '\u{7}', '\u{202e}'],
            source_objects: vec![],
            ..report()
        };
        let all = lines(&r, PaperArg::A4).join("\n");
        assert!(
            !all.contains('\u{1b}') && !all.contains('\u{7}') && !all.contains('\u{202e}'),
            "{all:?}"
        );
        assert!(all.contains("Evil\\u{1b}[2J"), "{all:?}");
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn layout_overflow_points_at_centre_and_crop() {
        let texts = Texts::new(&Lang::english());
        let report = PrintReport {
            page_mm: (297.0, 210.0),
            print_scale: 4000,
            geometry_factor: 1.0,
            symbol_factor: 1.0,
            non_standard_scale: false,
            overflow_mm: Some((0.0, 14.0)),
            skipped_objects: 0,
            unknown_type_objects: 0,
            truncated_objects: 0,
            objects_not_drawn_page_limit: 0,
            dropped_pattern_objects: 0,
            substituted_fonts: vec![],
            missing_glyphs: vec![],
            source_objects: vec![],
        };
        let sheet = print_notes(&texts, &report, Paper::A4, false, MapKind::Sprint, true);
        assert!(
            sheet[0].contains("map_frame.centre_map_mm") && sheet[0].contains("map_frame.crop"),
            "{sheet:?}"
        );
        // `render` has neither.
        let render = print_notes(&texts, &report, Paper::A4, false, MapKind::Sprint, false);
        assert!(!render[0].contains("map_frame"), "{render:?}");
    }
}
