// SPDX-License-Identifier: AGPL-3.0-or-later

//! Runs the `freemapper-print` binary without arguments.

use std::process::{Command, Output};

fn bare() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_freemapper-print"));
    cmd.env("FREEMAPPER_LANG", "en")
        .env("LANG", "C")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES");
    cmd
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn a_forced_bare_start_prints_the_console_line_and_succeeds() {
    let out = bare()
        .env("FREEMAPPER_PRINT_FORCE_START", "1")
        .output()
        .expect("run binary");
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("The start page is opening"));
}

#[test]
fn a_bare_start_without_the_switch_prints_help() {
    let out = bare()
        .env_remove("FREEMAPPER_PRINT_FORCE_START")
        .output()
        .expect("run binary");
    assert!(!out.status.success());
    assert!(text(&out).contains("Usage: freemapper-print"));
}
