// SPDX-License-Identifier: AGPL-3.0-or-later

//! The start page for a start without arguments (a double click on Windows).

pub mod browse;
pub mod recent;

use freemapper_print::project::Date;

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

/// Runs the start page: prints the address on the console and serves until the page says `done` or Ctrl+C.
/// `open_browser` is false for a start forced by `FREEMAPPER_PRINT_FORCE_START` (tests and scripts open no
/// browser; the address is still printed).
pub fn run(texts: &Texts, lang: Option<String>, open_browser: bool) -> Result<(), OpError> {
    let open = |url: &str| {
        if open_browser {
            freemapper_print::web::open_browser(url)
        } else {
            Ok(())
        }
    };
    crate::editor::run_start(texts, lang, &mut std::io::stdout(), &open)
}

/// Today's date for the default folder name. The CLI crate has no local-time facility and takes no new
/// dependency for one, so this is the date in UTC: it differs from the local date only in the hours around
/// midnight.
pub fn today() -> Date {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    civil_date(i64::try_from(seconds / 86_400).unwrap_or(0))
}

/// The date `days` after 1970-01-01 (proleptic Gregorian calendar).
fn civil_date(days: i64) -> Date {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    Date {
        year: u16::try_from(year).unwrap_or(1970),
        month: u8::try_from(month).unwrap_or(1),
        day: u8::try_from(day).unwrap_or(1),
    }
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
    fn civil_dates_are_right_on_known_days() {
        let date = |days| {
            let d = civil_date(days);
            (d.year, d.month, d.day)
        };
        assert_eq!(date(0), (1970, 1, 1));
        assert_eq!(date(59), (1970, 3, 1));
        assert_eq!(date(11_016), (2000, 2, 29));
        assert_eq!(date(20_391), (2025, 10, 30));
        assert_eq!(date(20_453), (2025, 12, 31));
    }

    #[test]
    fn the_force_switch_makes_a_bare_start_on_any_system() {
        assert!(is_bare_start(false, 1, false, false, true));
        assert!(!is_bare_start(false, 2, false, false, true));
        assert!(!is_bare_start(false, 1, true, true, false));
        assert!(is_bare_start(true, 1, true, true, false));
    }
}
