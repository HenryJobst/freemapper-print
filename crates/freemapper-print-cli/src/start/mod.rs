// SPDX-License-Identifier: AGPL-3.0-or-later

//! The start page for a start without arguments (a double click on Windows).

pub mod browse;
pub mod recent;

use crate::ops::OpError;
use crate::text::Texts;

/// Whether the program was started by a double click: Windows, no argument besides the program
/// name, and both input and output are terminals.
pub fn opened_by_double_click(
    windows: bool,
    arg_count: usize,
    stdin_tty: bool,
    stdout_tty: bool,
) -> bool {
    windows && arg_count == 1 && stdin_tty && stdout_tty
}

/// The bare start: a double click, or any start with only the program name when the test switch
/// `FREEMAPPER_PRINT_FORCE_START=1` forces it.
pub fn is_bare_start(
    windows: bool,
    arg_count: usize,
    stdin_tty: bool,
    stdout_tty: bool,
    forced: bool,
) -> bool {
    (forced && arg_count == 1) || opened_by_double_click(windows, arg_count, stdin_tty, stdout_tty)
}

/// Runs the start page. Filled in later; for now it prints the console line.
pub fn run(texts: &Texts, _lang: Option<String>) -> Result<(), OpError> {
    println!("{}", texts.get("start-console-line", None));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_start_on_a_windows_console_counts_as_a_double_click() {
        assert!(opened_by_double_click(true, 1, true, true));
    }

    #[test]
    fn other_starts_do_not() {
        assert!(!opened_by_double_click(false, 1, true, true));
        assert!(!opened_by_double_click(true, 2, true, true));
        assert!(!opened_by_double_click(true, 1, false, true));
        assert!(!opened_by_double_click(true, 1, true, false));
    }

    #[test]
    fn the_force_switch_makes_a_bare_start_on_any_system() {
        assert!(is_bare_start(false, 1, false, false, true));
        assert!(!is_bare_start(false, 2, false, false, true));
        assert!(!is_bare_start(false, 1, true, true, false));
        assert!(is_bare_start(true, 1, true, true, false));
    }
}
