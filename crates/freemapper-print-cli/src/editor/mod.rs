// SPDX-License-Identifier: AGPL-3.0-or-later

//! The editor: `freemapper-print edit`, a local server and a browser page (ADR 0005, ADR 0059).
//!
//! A third adapter beside the CLI and the MCP server. It follows the suite page rules of freemapper-core
//! ADR 0030. Everything that changes the project file goes through the `ops` functions; no logic of the
//! editor lives in `main.rs`.

mod api;
mod edits;
mod preview;
mod server;
mod start_api;
mod state;

#[cfg(test)]
mod page_tests;

use std::io::Write;
use std::path::PathBuf;

use clap::Args;
use fluent_bundle::FluentArgs;

use crate::ops::{self, OpError};
use crate::text::Texts;

/// The arguments of `freemapper-print edit`.
#[derive(Args, Debug, Clone)]
pub struct EditArgs {
    /// `freemapper-print.toml` or the folder that holds it.
    pub project: PathBuf,
    /// Port on 127.0.0.1; 0 lets the system choose a free one.
    #[arg(long, default_value_t = 0)]
    pub port: u16,
    /// Print the address and open no browser.
    #[arg(long)]
    pub no_browser: bool,
    /// The language the person set (`--lang`, `FREEMAPPER_LANG`); `main` fills it, see [`fixed_language`].
    #[arg(skip)]
    pub lang: Option<String>,
}

/// The language the person set for the page: `--lang`, else `FREEMAPPER_LANG`. Without either the page follows
/// the browser's `Accept-Language`, then English (core ADR 0030). `LANG` and `LC_*` do not count here.
pub fn fixed_language(arg: Option<&str>, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    arg.map(str::to_owned)
        .or_else(|| env("FREEMAPPER_LANG"))
        .filter(|code| !code.trim().is_empty())
}

/// `freemapper-print edit`: serves the editor until the page sends `done` or the person presses Ctrl+C.
pub fn run(args: &EditArgs, texts: &Texts) -> Result<(), OpError> {
    run_with(
        args,
        texts,
        &mut std::io::stdout(),
        &freemapper_print::web::open_browser,
    )
}

/// [`run`] with the output and the browser opener given, so tests can watch both.
pub(crate) fn run_with(
    args: &EditArgs,
    texts: &Texts,
    out: &mut dyn Write,
    open: &dyn Fn(&str) -> std::io::Result<()>,
) -> Result<(), OpError> {
    let path = ops::project_file(&args.project);
    if let Err(source) = std::fs::metadata(&path) {
        return Err(OpError::LoadProject {
            path,
            source: anyhow::Error::new(source),
        });
    }
    server::serve_until_done(
        args.port,
        Some(path.clone()),
        args.lang.clone(),
        None,
        |url| {
            let line = texts.get("edit-listening", Some(&args!("url" => url.to_string())));
            // A closed stdout must not stop the editor.
            let _ = writeln!(out, "{line}");
            let _ = out.flush();
            if !args.no_browser {
                // Without a browser the person still has the printed address.
                let _ = open(url);
            }
        },
    )?;
    // The project file is the one the person gave, not anything the page sent.
    let line = texts.get(
        "edit-ended",
        Some(&args!("path" => path.display().to_string())),
    );
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
    Ok(())
}

/// The start page: the editor server without a project, until `POST api/done` or Ctrl+C. It prints the address in
/// `start-console-line` and opens the browser with `open`. Creating or opening a project fills the server's
/// slot; the recent list is kept in the config folder.
pub fn run_start(
    texts: &Texts,
    lang: Option<String>,
    out: &mut dyn Write,
    open: &dyn Fn(&str) -> std::io::Result<()>,
) -> Result<(), OpError> {
    run_start_with(texts, lang, crate::start::recent::recent_dir(), out, open)
}

/// [`run_start`] with the folder of `recent.json` given, so tests never touch the real one.
pub(crate) fn run_start_with(
    texts: &Texts,
    lang: Option<String>,
    recent_dir: Option<PathBuf>,
    out: &mut dyn Write,
    open: &dyn Fn(&str) -> std::io::Result<()>,
) -> Result<(), OpError> {
    server::serve_until_done(0, None, lang, recent_dir, |url| {
        let line = texts.get("start-console-line", Some(&args!("url" => url.to_string())));
        // A closed stdout must not stop the server.
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
        // Without a browser the person still has the printed address.
        let _ = open(url);
    })
}
