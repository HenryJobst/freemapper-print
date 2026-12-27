// SPDX-License-Identifier: AGPL-3.0-or-later

//! Numbers, names and lists as the messages write them.

use fluent_bundle::FluentArgs;
use freemapper_print::courses::StopName;
use freemapper_print::print::Paper;
use freemapper_print::project::SheetLang;
use freemapper_print::scale::MapKind;
use freemapper_print::sheet::FooterContent;

use crate::ops;
use crate::text::Texts;

/// The sheet language that goes with the program language: German for `de`, else English.
pub(crate) fn sheet_lang(texts: &Texts) -> SheetLang {
    if texts.lang().code() == "de" {
        SheetLang::De
    } else {
        SheetLang::En
    }
}

/// Metres with the decimal separator of the language and no needless `.0`: `2.5`, `5`.
pub(crate) fn metres(texts: &Texts, value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        texts.decimal(&format!("{value}"))
    }
}

/// `name` as one argument of a command that the user copies into a shell: in double quotes, or in single quotes when a
/// shell would read something in it. The names come from the course file, which may be anyone's.
pub(crate) fn shell_argument(name: &str) -> String {
    let name = printable(name);
    if name.contains(['"', '$', '`', '\\', '!', '%']) {
        format!("'{}'", name.replace('\'', r"'\''"))
    } else {
        format!("\"{name}\"")
    }
}

/// An option with a value from the course file, as a text shows it in a command to copy.
pub(crate) struct CommandOption {
    /// `--course "X"`.
    pub(crate) text: String,
    /// What to add at the end of the text when a placeholder stands for the value, with a space in front; else empty.
    pub(crate) hint: String,
}

/// `flag` with `value` and then `suffix`, in double quotes. The course file may be anyone's, and no quoting holds in
/// cmd.exe, PowerShell and POSIX shells alike, so a value with other characters than letters, digits, spaces and
/// `-_.+` stays out of the command: `placeholder` takes its place.
fn command_option(
    texts: &Texts,
    flag: &str,
    value: &str,
    placeholder: &str,
    suffix: &str,
) -> CommandOption {
    let safe = |c: char| c.is_alphanumeric() || " -_.+".contains(c);
    let plain = !value.is_empty() && value.chars().all(safe);
    let shown = if plain { value } else { placeholder };
    // A value with a dash in front would count as an option.
    let joint = if shown.starts_with('-') { '=' } else { ' ' };
    let hint = || {
        let args = args!("placeholder" => placeholder.to_string(), "value" => printable(value));
        format!(" {}", texts.get("note-command-placeholder", Some(&args)))
    };
    CommandOption {
        text: format!("{flag}{joint}\"{shown}{suffix}\""),
        hint: if plain { String::new() } else { hint() },
    }
}

/// `--course "X"`.
pub(crate) fn course_option(texts: &Texts, course: &str) -> CommandOption {
    command_option(texts, "--course", course, "NAME", "")
}

/// `--course "X CODE"`, for one variation of the course, whose code the user fills in.
pub(crate) fn variation_option(texts: &Texts, course: &str) -> CommandOption {
    command_option(texts, "--course", course, "NAME", " CODE")
}

/// `--control 31`; a code of other characters than letters and digits gets quotes as a course does.
pub(crate) fn control_option(texts: &Texts, control: &str) -> CommandOption {
    if !control.is_empty() && control.chars().all(char::is_alphanumeric) {
        return CommandOption {
            text: format!("--control {control}"),
            hint: String::new(),
        };
    }
    command_option(texts, "--control", control, "CONTROL", "")
}

/// "for course "A"", "for layout a4": the scope of a number correction.
pub(crate) fn scope_text(texts: &Texts, scope: &ops::numbers::Scope) -> String {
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

/// The words of a serde-named value: `top_left`, `map_frame`, `omit`.
pub(crate) fn token(value: &impl serde::Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => s,
        _ => String::new(),
    }
}

/// `start`, `finish` or `control`: a selector for the messages that name a stop by kind.
pub(crate) fn stop_kind(stop: &StopName) -> &'static str {
    match stop {
        StopName::Start(_) => "start",
        StopName::Control(_) => "control",
        StopName::Finish(_) => "finish",
    }
}

/// `stops` (course order) as a phrase in the user's language (ruling R13): the start and the finish by kind, the
/// controls between them by code, those next to each other in one group ("controls 31, 32 and 33"). `accusative`
/// picks the German article for an object ("um den Start").
pub(crate) fn stops_phrase(texts: &Texts, stops: &[StopName], accusative: bool) -> String {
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
pub(crate) fn stops_with_codes(texts: &Texts, stops: &[StopName]) -> String {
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

/// Map text for the terminal. Control characters get Rust's readable escapes (`\n`, `\t`,
/// `\u{1b}`) and format characters such as bidi overrides get `\u{..}`, so a map cannot drive
/// the terminal.
pub(crate) fn printable(text: &str) -> String {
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
pub(crate) fn mm(texts: &Texts, value: f64) -> String {
    texts.decimal(&format!("{:.1}", value.max(0.1)))
}

/// The page named by its size: "A4" for a standard paper, else "148 × 210 mm" (a free page, ADR 0058, such as
/// the sheet of a paper frame).
pub(crate) fn page_word((w, h): (f64, f64)) -> String {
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

pub(crate) fn paper_name(paper: Paper) -> &'static str {
    match paper {
        Paper::A6 => "A6",
        Paper::A5 => "A5",
        Paper::A4 => "A4",
        Paper::A3 => "A3",
        Paper::A2 => "A2",
    }
}

/// The message id of the plural kind word: "sprint" in "sprint maps", "Sprintkarten".
pub(crate) fn kind_word_id(kind: MapKind) -> &'static str {
    match kind {
        MapKind::Sprint => "word-kind-sprint",
        MapKind::Schoolyard => "word-kind-schoolyard",
        MapKind::Forest => "word-kind-forest",
    }
}

/// `items` as "a, b and c" in the language of `texts`.
pub(crate) fn join_and(texts: &Texts, mut items: Vec<String>) -> String {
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

/// The number of variations as the texts take it: the digits, and `yes` in `saturated` when the count reached
/// `u64::MAX` and so stands for "more than can be counted".
pub(crate) fn variation_count(count: u64) -> (String, &'static str) {
    (
        count.to_string(),
        if count == u64::MAX { "yes" } else { "no" },
    )
}

/// Variation codes, each made printable, joined by commas.
pub(crate) fn code_list(codes: &[String]) -> String {
    codes
        .iter()
        .map(|c| printable(c))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A shape of forks and loops whose letters no Purple Pen sample confirms. `Shape` is `#[non_exhaustive]`, so a
/// new one shows core's English text until it gets one here.
pub(crate) fn shape_text(texts: &Texts, shape: freemapper_print::course::Shape) -> String {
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

/// `value` with at most `places` decimals, trailing zeros dropped, in the decimal style of the language.
pub(crate) fn short_decimal(texts: &Texts, value: f64, places: usize) -> String {
    let s = format!("{value:.places$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        &s
    };
    texts.decimal(s)
}

/// Course names, each in the quotes of the language, joined by commas.
pub(crate) fn quoted_list(texts: &Texts, names: &[String]) -> String {
    names
        .iter()
        .map(|n| texts.get("quoted", Some(&args!("text" => printable(n)))))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The selector the footer messages take for what the footer holds.
pub(crate) fn footer_content(content: FooterContent) -> &'static str {
    match content {
        FooterContent::CopyrightAndCredit => "both",
        FooterContent::Copyright => "copyright",
        FooterContent::Credit => "credit",
    }
}

/// "12.3 mm too wide and 0.1 mm too tall": how far the map reaches past the frame in `x` and `y`
/// (mm), naming only the axes it does.
pub(crate) fn cut_text(texts: &Texts, x: f64, y: f64) -> String {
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
