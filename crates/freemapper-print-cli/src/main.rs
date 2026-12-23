// SPDX-License-Identifier: AGPL-3.0-or-later

//! The `freemapper-print` binary. Commands come with the milestones in the design
//! (`docs/superpowers/specs/2026-11-08-freemapper-print-design.md`).

mod ops;
mod start;
mod text;

use std::io::IsTerminal;

use clap::FromArgMatches;
use fluent_bundle::FluentArgs;

use crate::args::{Cli, Commands, MasksCommand, NumbersCommand, lang_from_args, localised_command};
use crate::commands::descriptions::{descriptions, numbers_accept};
use crate::commands::init::init;
use crate::commands::masks::{masks_corridor, masks_window};
use crate::commands::sheets::{check, export, frames, render};
use crate::errors::{UsageError, op_error};
use crate::text::{Lang, Texts, detect_lang};
use crate::words::printable;

/// Message arguments: `args!("name" => value, ...)`.
macro_rules! args {
    ($($name:literal => $value:expr),* $(,)?) => {{
        let mut a = FluentArgs::new();
        $(a.set($name, $value);)*
        a
    }};
}

// After `args!`, which they use.
mod args;
mod commands;
mod editor;
mod errors;
mod import_text;
mod mcp;
mod notes;
mod report;
// The self-update (ADR 0060).
mod update;
mod words;

/// Whether the command writes a JSON document to stdout. Then nothing else may go there, the update report
/// included.
fn owns_stdout(command: &Commands) -> bool {
    matches!(command, Commands::Check(a) if a.json)
        || matches!(command, Commands::Export(a) if a.json)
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
mod tests;
