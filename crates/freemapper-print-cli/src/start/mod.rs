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

/// Whether the console must stay open after the program ended: a double click that ended with an error. The
/// window of a double click closes with the program, so the message would vanish unread.
pub fn holds_console(double_click: bool, failed: bool) -> bool {
    double_click && failed
}

/// When [`holds_console`] says so, prints `prompt` and waits for Enter. Returns whether it waited.
pub fn hold_console(
    double_click: bool,
    failed: bool,
    prompt: &str,
    input: &mut dyn std::io::BufRead,
    out: &mut dyn std::io::Write,
) -> bool {
    if !holds_console(double_click, failed) {
        return false;
    }
    let _ = writeln!(out, "{prompt}");
    let _ = out.flush();
    let mut line = String::new();
    let _ = input.read_line(&mut line);
    true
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

/// Whether the test switch `FREEMAPPER_PRINT_FORCE_START` (its value) forces a bare start: only the value `1` does.
pub fn forced(value: Option<&str>) -> bool {
    value == Some("1")
}

/// Whether the start opens the browser: a forced start (tests, scripts) prints the address and opens none.
pub fn opens_browser(forced: bool) -> bool {
    !forced
}

/// Today's date for the default folder name. The CLI crate has no local-time facility and takes no new
/// dependency for one, so this is the date in UTC: it differs from the local date only in the hours around
/// midnight.
pub fn today() -> Date {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    date_at(seconds)
}

/// The UTC date of the instant `seconds` after 1970-01-01 00:00:00 UTC.
pub fn date_at(seconds: u64) -> Date {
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
    fn only_a_double_click_that_failed_holds_the_console() {
        assert!(holds_console(true, true));
        assert!(!holds_console(true, false));
        assert!(!holds_console(false, true));
        assert!(!holds_console(false, false));
    }

    #[test]
    fn holding_the_console_prints_the_prompt_and_waits_for_enter() {
        let mut out = Vec::new();
        let mut input = std::io::Cursor::new(b"\n".to_vec());
        assert!(hold_console(
            true,
            true,
            "Press Enter.",
            &mut input,
            &mut out
        ));
        assert_eq!(String::from_utf8(out).unwrap(), "Press Enter.\n");
        assert_eq!(input.position(), 1, "the line was read");
        let mut out = Vec::new();
        let mut input = std::io::Cursor::new(b"\n".to_vec());
        assert!(!hold_console(
            false,
            true,
            "Press Enter.",
            &mut input,
            &mut out
        ));
        assert!(out.is_empty());
        assert_eq!(input.position(), 0, "nothing was read");
    }

    #[test]
    fn only_the_value_one_forces_a_start() {
        assert!(forced(Some("1")));
        assert!(!forced(Some("0")));
        assert!(!forced(Some("")));
        assert!(!forced(Some("true")));
        assert!(!forced(None));
    }

    #[test]
    fn a_forced_start_opens_no_browser() {
        assert!(!opens_browser(true));
        assert!(opens_browser(false));
    }

    #[test]
    fn the_date_follows_the_utc_day() {
        let date = |y, m, d| Date {
            year: y,
            month: m,
            day: d,
        };
        for (seconds, expected) in [
            (0, date(1970, 1, 1)),
            (86_399, date(1970, 1, 1)),
            (86_400, date(1970, 1, 2)),
            (172_800 + 5, date(1970, 1, 3)),
            (1_700_000_000, date(2023, 11, 14)),
            // 2024-02-29 00:00:00 and 23:59:59 UTC, a leap day.
            (1_709_164_800, date(2024, 2, 29)),
            (1_709_251_199, date(2024, 2, 29)),
            (1_709_251_200, date(2024, 3, 1)),
            // 2026-12-01 00:00:00 UTC.
            (1_796_083_200, date(2026, 12, 1)),
            (1_796_083_199, date(2026, 11, 30)),
        ] {
            assert_eq!(date_at(seconds), expected, "{seconds}");
        }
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
