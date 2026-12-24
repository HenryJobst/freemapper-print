// SPDX-License-Identifier: AGPL-3.0-or-later

//! The command line as clap reads it, with its help texts from the catalogs.

use std::path::PathBuf;

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use freemapper_print::print::{Orientation, Paper};
use freemapper_print::project;
use freemapper_print::scale::MapKind;

use crate::editor;
use crate::text::Texts;

#[derive(Parser)]
// The help texts come from the catalogs (see `localised_command`).
#[command(name = "freemapper-print", version, arg_required_else_help = true)]
pub(crate) struct Cli {
    #[arg(long = "lang", global = true, value_name = "LANG")]
    pub(crate) _lang: Option<String>,
    #[command(subcommand)]
    pub(crate) command: Commands,
}

#[derive(Subcommand)]
pub(crate) enum Commands {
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
    pub(crate) fn update_check(&self) -> bool {
        matches!(
            self,
            Commands::Init(_) | Commands::Check(_) | Commands::Export(_) | Commands::Render(_)
        )
    }
}

#[derive(Args)]
pub(crate) struct UpdateArgs {
    #[arg(long, conflicts_with_all = ["yes", "rollback"])]
    pub(crate) check: bool,
    #[arg(long)]
    pub(crate) yes: bool,
    #[arg(long, value_name = "X.Y.Z")]
    pub(crate) version: Option<freemapper_update::Version>,
    #[arg(long, conflicts_with = "version")]
    pub(crate) rollback: bool,
    #[arg(long, value_enum, conflicts_with_all = ["check", "yes", "version", "rollback"])]
    pub(crate) mode: Option<UpdateModeArg>,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum UpdateModeArg {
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
pub(crate) struct RenderArgs {
    pub(crate) map: PathBuf,
    #[arg(long)]
    pub(crate) out: PathBuf,
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    pub(crate) scale: Option<u32>,
    #[arg(long, value_enum, default_value_t = PaperArg::A4)]
    pub(crate) paper: PaperArg,
    #[arg(long, value_enum, default_value_t = OrientationArg::Auto)]
    pub(crate) orientation: OrientationArg,
    #[arg(long, value_enum)]
    pub(crate) kind: Option<KindArg>,
    #[arg(long)]
    pub(crate) show_sheet_objects: bool,
    #[arg(long = "view", value_name = "VIEW")]
    pub(crate) view: Vec<String>,
}

#[derive(Args)]
pub(crate) struct InitArgs {
    pub(crate) folder: PathBuf,
    #[arg(long, required_unless_present = "update", conflicts_with = "update")]
    pub(crate) map: Option<PathBuf>,
    #[arg(long, conflicts_with = "update")]
    pub(crate) title: Option<String>,
    #[arg(long, value_enum, conflicts_with = "update")]
    pub(crate) kind: Option<KindArg>,
    #[arg(long, value_name = "FILE")]
    pub(crate) courses: Option<PathBuf>,
    /// Add what the course file has new to an existing project.
    #[arg(long)]
    pub(crate) update: bool,
    // Checked in `init`: clap's `requires` counts the false default of the `update` flag as given.
    #[arg(long)]
    pub(crate) dry_run: bool,
}

#[derive(Args)]
pub(crate) struct CheckArgs {
    pub(crate) project: PathBuf,
    #[arg(long)]
    pub(crate) json: bool,
}

#[derive(Args)]
pub(crate) struct FramesArgs {
    pub(crate) project: PathBuf,
    #[arg(long)]
    pub(crate) dry_run: bool,
}

#[derive(Args)]
pub(crate) struct ExportArgs {
    pub(crate) project: PathBuf,
    #[arg(long = "layout", value_name = "ID", conflicts_with_all = ["course", "single_file"])]
    pub(crate) layout: Vec<String>,
    #[arg(long = "course", value_name = "NAME")]
    pub(crate) course: Vec<String>,
    #[arg(long = "variant", value_name = "CODE", requires = "course")]
    pub(crate) variant: Vec<String>,
    #[arg(long)]
    pub(crate) single_file: bool,
    #[arg(long, value_name = "DIR")]
    pub(crate) out_dir: Option<PathBuf>,
    #[arg(long = "view", value_name = "VIEW")]
    pub(crate) view: Vec<String>,
    #[arg(long)]
    pub(crate) json: bool,
}

#[derive(Args)]
pub(crate) struct NumbersArgs {
    #[command(subcommand)]
    pub(crate) command: NumbersCommand,
}

#[derive(Subcommand)]
pub(crate) enum NumbersCommand {
    Accept(AcceptArgs),
}

#[derive(Args)]
#[command(group(clap::ArgGroup::new("scope").required(true).args(["layout_wide", "sheet"])))]
pub(crate) struct AcceptArgs {
    pub(crate) project: PathBuf,
    #[arg(long, value_name = "NAME")]
    pub(crate) course: String,
    #[arg(long, value_name = "CODE")]
    pub(crate) control: String,
    #[arg(long)]
    pub(crate) layout_wide: bool,
    #[arg(long)]
    pub(crate) sheet: bool,
    #[arg(long, requires = "gap", allow_negative_numbers = true)]
    pub(crate) direction: Option<f64>,
    #[arg(long, requires = "direction", allow_negative_numbers = true)]
    pub(crate) gap: Option<f64>,
}

#[derive(Args)]
#[command(
    args_conflicts_with_subcommands = true,
    subcommand_precedence_over_arg = true
)]
pub(crate) struct DescriptionsArgs {
    #[command(subcommand)]
    pub(crate) command: Option<DescriptionsCommand>,
    /// Without a subcommand: the project to list.
    pub(crate) project: Option<PathBuf>,
    #[arg(long, value_name = "NAME")]
    pub(crate) course: Option<String>,
}

#[derive(Subcommand)]
pub(crate) enum DescriptionsCommand {
    List(DescriptionsListArgs),
    Set(DescriptionsSetArgs),
    Accept(DescriptionsAcceptArgs),
}

#[derive(Args)]
pub(crate) struct DescriptionsListArgs {
    pub(crate) project: PathBuf,
    #[arg(long, value_name = "NAME")]
    pub(crate) course: Option<String>,
}

#[derive(Args)]
pub(crate) struct DescriptionsSetArgs {
    pub(crate) project: PathBuf,
    #[arg(long, value_name = "NAME")]
    pub(crate) course: String,
    #[arg(long, value_name = "AT", allow_hyphen_values = true)]
    pub(crate) at: Option<String>,
    #[arg(long, value_enum)]
    pub(crate) fallback: Option<FallbackArg>,
    #[arg(long = "cell-mm", value_name = "MM", allow_negative_numbers = true)]
    pub(crate) cell_mm: Option<f64>,
    #[arg(long, value_name = "N")]
    pub(crate) columns: Option<u8>,
    #[arg(long)]
    pub(crate) dry_run: bool,
}

#[derive(Args)]
pub(crate) struct DescriptionsAcceptArgs {
    pub(crate) project: PathBuf,
    #[arg(long, value_name = "NAME")]
    pub(crate) course: String,
    #[arg(long)]
    pub(crate) dry_run: bool,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum FallbackArg {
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
pub(crate) struct MasksArgs {
    #[command(subcommand)]
    pub(crate) command: MasksCommand,
}

#[derive(Subcommand)]
pub(crate) enum MasksCommand {
    Window(WindowArgs),
    Corridor(CorridorArgs),
}

#[derive(Args)]
pub(crate) struct WindowArgs {
    pub(crate) project: PathBuf,
    #[arg(long, value_name = "NAME")]
    pub(crate) course: String,
    #[arg(long, value_name = "LIST|RANGE")]
    pub(crate) controls: Option<String>,
    #[arg(long, value_name = "MM", allow_negative_numbers = true)]
    pub(crate) radius: Option<f64>,
    #[arg(long = "radius-for", value_name = "CODE=MM")]
    pub(crate) radius_for: Vec<String>,
    #[arg(long, value_name = "MM", allow_negative_numbers = true)]
    pub(crate) gap: Option<f64>,
    #[arg(long)]
    pub(crate) no_start: bool,
    #[arg(long)]
    pub(crate) no_finish: bool,
    #[arg(long, value_name = "ID")]
    pub(crate) id: Option<String>,
    #[arg(long)]
    pub(crate) assign: bool,
}

#[derive(Args)]
pub(crate) struct CorridorArgs {
    pub(crate) project: PathBuf,
    #[arg(long, value_name = "X,Y;X,Y;…", allow_hyphen_values = true)]
    pub(crate) points: String,
    #[arg(long, value_name = "MM", allow_negative_numbers = true)]
    pub(crate) width: Option<f64>,
    #[arg(long, value_name = "ID")]
    pub(crate) id: Option<String>,
    #[arg(long, requires = "course")]
    pub(crate) assign: bool,
    #[arg(long, value_name = "NAME")]
    pub(crate) course: Option<String>,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum PaperArg {
    A6,
    A5,
    A4,
    A3,
    A2,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum OrientationArg {
    Auto,
    Portrait,
    Landscape,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum KindArg {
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

/// The `--lang` value from the raw arguments, found before clap runs because the help texts
/// depend on it. The last occurrence wins, as it does for clap; `--` ends the options.
pub(crate) fn lang_from_args(args: &[std::ffi::OsString]) -> Option<String> {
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
pub(crate) fn localised_command(texts: &Texts) -> clap::Command {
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
                        .mut_arg("columns", |a| {
                            a.help(texts.plain("help-descriptions-columns"))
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
