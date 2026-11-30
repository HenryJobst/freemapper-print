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
fn a_forced_bare_start_prints_the_console_line_with_the_address_and_serves() {
    use std::io::{BufRead, BufReader};
    let mut child = bare()
        .env("FREEMAPPER_PRINT_FORCE_START", "1")
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("run binary");
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    // The server keeps running until the page says done or Ctrl+C.
    let still_running = child.try_wait().unwrap().is_none();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(
        line.contains("The start page is opening in your browser at http://127.0.0.1:"),
        "{line}"
    );
    assert!(still_running);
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
