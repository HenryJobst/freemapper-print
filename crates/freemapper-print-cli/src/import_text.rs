// SPDX-License-Identifier: AGPL-3.0-or-later

//! The words for what the import of an OCAD file left out (ADR 0087): the notes of `check` and `export`, and the
//! refusals of freemapper-core's reader. Core hands over stable codes, symbol numbers and counts; the texts are
//! ours, German and English.

use fluent_bundle::FluentArgs;
use freemapper_print::omap::OmapError;
use freemapper_print::omap::ocd::{
    OCD_HIDDEN_IGNORED, OCD_MOSTLY_UNMAPPED, OCD_OBJECT_UNSUPPORTED, OCD_OBJECTS_CUT,
    OCD_SHEET_OBJECTS_IGNORED, OCD_SYMBOL_UNMAPPED, OCD_TEMPLATE_IGNORED,
};

use crate::text::Texts;

/// How many symbol numbers a note lists before it says "and N more".
const MAX_LISTED_NUMBERS: usize = 20;

/// One OCAD symbol number as OCAD shows it, with three decimals. OCAD also has 0 and negative numbers for
/// objects without a symbol: -2 is a graphic object and -3 an image.
fn number_text(texts: &Texts, n: i32) -> String {
    match n {
        -2 => texts.plain("ocd-number-graphic"),
        -3 => texts.plain("ocd-number-image"),
        n if n <= 0 => n.to_string(),
        n => format!("{}.{:03}", n / 1000, n % 1000),
    }
}

/// The symbol numbers as one list, the first 20 and then the rest as a count.
fn number_list(texts: &Texts, symbols: &[i32]) -> String {
    let shown = symbols
        .iter()
        .take(MAX_LISTED_NUMBERS)
        .map(|&n| number_text(texts, n))
        .collect::<Vec<_>>()
        .join(", ");
    match symbols.len().checked_sub(MAX_LISTED_NUMBERS) {
        Some(more) if more > 0 => more_text(texts, &shown, more),
        _ => shown,
    }
}

fn more_text(texts: &Texts, list: &str, more: usize) -> String {
    let mut a = FluentArgs::new();
    a.set("list", list.to_string());
    a.set("more", more);
    texts.get("ocd-numbers-more", Some(&a))
}

/// The message of one import note. `mapped_percent` is the share of printable objects that mapped, which only
/// `ocd_mostly_unmapped` uses. A code this program does not know gets a generic line with its count, headed
/// "Note:" or, when `info` is set, "Info:", so a newer core never hides a note and the text agrees with the
/// severity of the note.
pub(crate) fn import_message(
    texts: &Texts,
    code: &str,
    symbols: &[i32],
    count: usize,
    mapped_percent: Option<u32>,
    info: bool,
) -> String {
    let mut a = FluentArgs::new();
    a.set("count", count);
    let id = match code {
        OCD_SYMBOL_UNMAPPED => {
            a.set("symbols", number_list(texts, symbols));
            "note-ocd-symbol-unmapped"
        }
        OCD_MOSTLY_UNMAPPED => {
            a.set("percent", mapped_percent.unwrap_or(0));
            "note-ocd-mostly-unmapped"
        }
        OCD_OBJECT_UNSUPPORTED => "note-ocd-object-unsupported",
        OCD_OBJECTS_CUT => "note-ocd-objects-cut",
        OCD_TEMPLATE_IGNORED => "note-ocd-template-ignored",
        OCD_HIDDEN_IGNORED => "note-ocd-hidden-ignored",
        OCD_SHEET_OBJECTS_IGNORED => "note-ocd-sheet-objects-ignored",
        other => {
            a.set("code", other.to_string());
            a.set("symbols", number_list(texts, symbols));
            if info {
                "note-ocd-other-info"
            } else {
                "note-ocd-other"
            }
        }
    };
    texts.get(id, Some(&a))
}

/// The warning for a forest map read from an OCAD file: core matches the numbers against the sprint and school
/// sets only (core ADR 0051), so the map prints with sprint symbols and forest symbols are missing.
pub(crate) fn forest_message(texts: &Texts) -> String {
    texts.plain("note-ocd-forest-symbols")
}

/// The text of a refusal of the OCAD reader in the program language. Core words these in English only; the
/// messages are matched by their fixed parts, and a text that matches none stays as core wrote it. A core test
/// of ours pins each message, so a changed wording shows up as a failing test and not as a silent English line.
pub(crate) fn read_error_text(texts: &Texts, error: &OmapError) -> Option<String> {
    let OmapError::Unsupported(text) = error else {
        return None;
    };
    let mut a = FluentArgs::new();
    if let Some(rest) = text.strip_prefix("OCAD file format version ")
        && let Some((version, tail)) = rest.split_once(' ')
        && tail.starts_with("is not supported")
        && version.chars().all(|c| c.is_ascii_digit())
    {
        a.set("version", version.to_string());
        return Some(texts.get("error-ocd-old-version", Some(&a)));
    }
    if let Some(rest) = text.strip_prefix("None of the symbols in this OCAD file (")
        && let Some((list, _)) = rest.split_once(") is in the ISSprOM 2019")
    {
        let list = match list.rsplit_once(" and ") {
            Some((head, tail)) if tail.ends_with(" more") => {
                let more = tail.trim_end_matches(" more");
                match more.parse::<usize>() {
                    Ok(more) => more_text(texts, head, more),
                    Err(_) => list.to_string(),
                }
            }
            _ => list.to_string(),
        };
        a.set("list", list);
        return Some(texts.get("error-ocd-nothing-maps", Some(&a)));
    }
    match text.as_str() {
        "The OCAD file holds only graphics, images, line texts or course-setting objects, and this program prints none of these." =>
        {
            return Some(texts.plain("error-ocd-only-unsupported"));
        }
        "The OCAD file has no map objects to print." => {
            return Some(texts.plain("error-ocd-empty"));
        }
        "The OCAD file has no usable scale parameter." => {
            return Some(texts.plain("error-ocd-no-scale"));
        }
        _ => {}
    }
    let detail = text.strip_prefix("The OCAD file is damaged: ")?;
    a.set("detail", detail.trim_end_matches('.').to_string());
    Some(texts.get("error-ocd-damaged", Some(&a)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{Lang, available};

    fn en() -> Texts {
        Texts::new(&Lang::english())
    }

    fn de() -> Texts {
        let lang = available()
            .into_iter()
            .find(|l| l.code() == "de")
            .expect("German is embedded");
        Texts::new(&lang)
    }

    #[test]
    fn every_code_has_a_text_in_both_languages() {
        // code, symbols, count, percent, expected English, expected German
        type Case<'a> = (&'a str, &'a [i32], usize, Option<u32>, &'a str, &'a str);
        let cases: [Case; 7] = [
            (
                OCD_SYMBOL_UNMAPPED,
                &[-2, 0, 704001, 999000],
                3,
                None,
                "graphics, 0, 704.001, 999.000",
                "Grafiken, 0, 704.001, 999.000",
            ),
            (OCD_MOSTLY_UNMAPPED, &[], 40, Some(37), "37 %", "37 %"),
            (
                OCD_OBJECT_UNSUPPORTED,
                &[],
                5,
                None,
                "5 objects",
                "5 Objekte",
            ),
            (
                OCD_OBJECTS_CUT,
                &[],
                120,
                None,
                "after 120 objects",
                "nach 120 Objekten",
            ),
            (
                OCD_TEMPLATE_IGNORED,
                &[],
                1,
                None,
                "1 background map",
                "1 Hintergrundkarte",
            ),
            (
                OCD_HIDDEN_IGNORED,
                &[],
                2,
                None,
                "2 hidden objects",
                "2 ausgeblendete Objekte",
            ),
            (
                OCD_SHEET_OBJECTS_IGNORED,
                &[],
                14,
                None,
                "14 objects",
                "14 Objekte",
            ),
        ];
        for (code, symbols, count, percent, want_en, want_de) in cases {
            let e = import_message(&en(), code, symbols, count, percent, false);
            let d = import_message(&de(), code, symbols, count, percent, false);
            assert!(e.contains(want_en), "{code} en: {e}");
            assert!(d.contains(want_de), "{code} de: {d}");
            assert!(!e.contains("note-ocd"), "{code}: no message id in {e}");
            assert!(!d.contains("note-ocd"), "{code}: no message id in {d}");
            assert_ne!(e, d, "{code}");
        }
    }

    #[test]
    fn an_unknown_code_gets_a_generic_line() {
        let text = import_message(&en(), "ocd_future_thing", &[501001], 4, None, false);
        assert!(
            text.contains("ocd_future_thing") && text.contains("501.001"),
            "{text}"
        );
    }

    #[test]
    fn an_unknown_info_code_says_info_and_counts() {
        for (texts, head, one, many) in [
            (en(), "Info:", "1 object", "3 objects"),
            (de(), "Zur Information:", "1 Objekt ", "3 Objekte"),
        ] {
            let single = import_message(&texts, "ocd_future_thing", &[], 1, None, true);
            let plural = import_message(&texts, "ocd_future_thing", &[], 3, None, true);
            assert!(single.starts_with(head) && single.contains(one), "{single}");
            assert!(
                plural.starts_with(head) && plural.contains(many),
                "{plural}"
            );
            let warning = import_message(&texts, "ocd_future_thing", &[], 3, None, false);
            assert!(!warning.starts_with(head), "{warning}");
        }
    }

    /// One object and many objects read right in both languages, for every code that counts objects.
    #[test]
    fn the_verb_agrees_with_the_count() {
        for code in [
            OCD_SYMBOL_UNMAPPED,
            OCD_OBJECT_UNSUPPORTED,
            OCD_HIDDEN_IGNORED,
            OCD_SHEET_OBJECTS_IGNORED,
        ] {
            let one = import_message(&en(), code, &[1000], 1, None, false);
            let many = import_message(&en(), code, &[1000], 2, None, false);
            assert!(
                one.contains(" is ") && !one.contains(" are "),
                "{code}: {one}"
            );
            assert!(
                many.contains(" are ") && !many.contains(" is "),
                "{code}: {many}"
            );
            let one = import_message(&de(), code, &[1000], 1, None, false);
            let many = import_message(&de(), code, &[1000], 2, None, false);
            assert!(
                one.contains(" wird ") && !one.contains(" werden "),
                "{code}: {one}"
            );
            assert!(
                many.contains(" werden ") && !many.contains(" wird "),
                "{code}: {many}"
            );
        }
        let hidden = import_message(&en(), OCD_HIDDEN_IGNORED, &[], 2, None, false);
        assert!(hidden.contains("leaves them out"), "{hidden}");
        let hidden = import_message(&en(), OCD_HIDDEN_IGNORED, &[], 1, None, false);
        assert!(hidden.contains("leaves it out"), "{hidden}");
    }

    #[test]
    fn the_forest_warning_names_the_sprint_sets_in_both_languages() {
        let en = forest_message(&en());
        assert!(
            en.starts_with("Note:") && en.contains("ISSprOM 2019") && en.contains("sprint symbols"),
            "{en}"
        );
        let de = forest_message(&de());
        assert!(
            de.starts_with("Hinweis:")
                && de.contains("ISSprOM 2019")
                && de.contains("Sprintsymbolen"),
            "{de}"
        );
    }

    #[test]
    fn long_number_lists_are_cut_after_twenty() {
        let symbols: Vec<i32> = (1..=25).map(|n| n * 1000).collect();
        let text = import_message(&en(), OCD_SYMBOL_UNMAPPED, &symbols, 30, None, false);
        assert!(
            text.contains("20.000") && !text.contains("21.000"),
            "{text}"
        );
        assert!(text.contains("and 5 more"), "{text}");
    }

    #[test]
    fn the_core_refusals_are_translated() {
        let err = |text: &str| OmapError::Unsupported(text.to_string());
        let texts = de();
        for (core, want) in [
            (
                "OCAD file format version 11 is not supported; save the map in OCAD 12 or later, or as .omap.",
                "Version 11",
            ),
            (
                "None of the symbols in this OCAD file (888.000, 999.123 and 4 more) is in the ISSprOM 2019 or school map 2019 set, so save the map as .omap in OpenOrienteering Mapper and print that.",
                "888.000, 999.123 und 4 weitere",
            ),
            (
                "The OCAD file holds only graphics, images, line texts or course-setting objects, and this program prints none of these.",
                "nur Grafiken",
            ),
            (
                "The OCAD file has no map objects to print.",
                "keine Kartenobjekte",
            ),
            (
                "The OCAD file has no usable scale parameter.",
                "Maßstabsparameter",
            ),
            (
                "The OCAD file is damaged: the header is cut off.",
                "beschädigt: the header is cut off.",
            ),
        ] {
            let got = read_error_text(&texts, &err(core)).unwrap_or_else(|| panic!("{core}"));
            assert!(got.contains(want), "{core} -> {got}");
        }
        assert!(read_error_text(&texts, &err("This is not an OCAD file.")).is_none());
        assert!(read_error_text(&texts, &OmapError::Xml("x".into())).is_none());
    }

    /// The bytes of the shapes fixture with every live object changed by `edit(record_start, bytes)`.
    fn shapes_with_objects(edit: impl Fn(usize, &mut Vec<u8>)) -> Vec<u8> {
        let mut bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/ocd/shapes.ocd"
        ))
        .unwrap();
        let u32_at = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        // One object block of 256 entries of 40 bytes after its 4-byte link, as the fixture has.
        let block = u32_at(&bytes, 12) as usize;
        for n in 0..256 {
            let entry = block + 4 + n * 40;
            if u32_at(&bytes, entry + 16) != 0 || u32_at(&bytes, entry + 20) != 0 {
                edit(entry, &mut bytes);
            }
        }
        bytes
    }

    /// The refusal core writes for `bytes`, read from a file.
    fn core_refusal(bytes: &[u8]) -> OmapError {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("crafted.ocd");
        std::fs::write(&file, bytes).unwrap();
        freemapper_print::omap::read::read_map_file(&file).unwrap_err()
    }

    /// The six refusals core really writes, from crafted files, not our copies of them: a reworded core text
    /// leaves the user with English, so each one must reach its German text here.
    #[test]
    fn the_matched_texts_are_the_ones_core_writes() {
        let set_sym = |sym: i32| {
            move |entry: usize, b: &mut Vec<u8>| {
                let pos =
                    u32::from_le_bytes(b[entry + 16..entry + 20].try_into().unwrap()) as usize;
                b[pos..pos + 4].copy_from_slice(&sym.to_le_bytes());
            }
        };
        let version_11 = {
            let mut b = vec![0xAD, 0x0C, 0, 0, 11, 0];
            b.resize(64, 0);
            b
        };
        let cut = {
            let mut b = vec![0xAD, 0x0C, 0, 0, 12, 0];
            b.resize(20, 0);
            b
        };
        // Every object with a number no set knows.
        let nothing_maps = shapes_with_objects(set_sym(888_000));
        // Every object of a kind the reader leaves out (line text, object type 6).
        let only_unsupported = shapes_with_objects(|entry, b| {
            let pos = u32::from_le_bytes(b[entry + 16..entry + 20].try_into().unwrap()) as usize;
            b[pos + 4] = 6;
        });
        // Every index entry marked deleted.
        let empty = shapes_with_objects(|entry, b| b[entry + 30] = 0);
        // The scale field `m` of the parameter string renamed.
        let no_scale = {
            let mut b = std::fs::read(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fixtures/ocd/shapes.ocd"
            ))
            .unwrap();
            let at = b
                .windows(2)
                .position(|w| w == b"\tm")
                .expect("a scale field");
            b[at + 1] = b'q';
            b
        };
        for (name, bytes, want_core, want_de, want_en) in [
            (
                "version",
                version_11,
                "OCAD file format version 11 is not supported",
                "Version 11",
                "version 11",
            ),
            (
                "nothing maps",
                nothing_maps,
                "None of the symbols in this OCAD file (888.000",
                "888.000",
                "888.000",
            ),
            (
                "only unsupported",
                only_unsupported,
                "holds only graphics",
                "nur Grafiken",
                "only graphics",
            ),
            (
                "empty",
                empty,
                "has no map objects to print",
                "keine Kartenobjekte",
                "no map objects",
            ),
            (
                "no scale",
                no_scale,
                "has no usable scale parameter",
                "Maßstabsparameter",
                "scale parameter",
            ),
            (
                "damaged",
                cut,
                "The OCAD file is damaged:",
                "beschädigt",
                "damaged",
            ),
        ] {
            let err = core_refusal(&bytes);
            assert!(
                err.to_string().contains(want_core),
                "{name}: core now says {err}"
            );
            let de = read_error_text(&de(), &err)
                .unwrap_or_else(|| panic!("{name}: no German for {err}"));
            let en = read_error_text(&en(), &err)
                .unwrap_or_else(|| panic!("{name}: no English for {err}"));
            assert!(de.contains(want_de), "{name}: {de}");
            assert!(en.contains(want_en), "{name}: {en}");
            assert_ne!(
                de,
                err.to_string(),
                "{name}: the German text is core's English one"
            );
        }
    }
}
