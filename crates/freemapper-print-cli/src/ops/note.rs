// SPDX-License-Identifier: AGPL-3.0-or-later

//! Notes as typed values. [`Notice`] holds the note of the library as it came, with the course it is about;
//! `Notice::describe` (in `notes.rs`, next to the formatting functions) turns it into a [`Note`] with the message
//! the CLI prints. Serialised on its own, a notice gives its kind, severity and course.

use freemapper_print::appearance::AppearanceNote;
use freemapper_print::course::{CourseNote, FitNote};
use freemapper_print::courses::{CorrectionScope, MaskNote, Stale};
use freemapper_print::export::ExportError;
use freemapper_print::omap::ocd::{OCD_MOSTLY_UNMAPPED, OCD_SYMBOL_UNMAPPED};
use freemapper_print::omap::{ImportNote, ImportSeverity, MapDocument};
use freemapper_print::parts::PartNote;
use freemapper_print::print::{Paper, PrintReport};
use freemapper_print::scale::MapKind;
use freemapper_print::sheet::{PlaceholderProblem, SheetNote};
use freemapper_print::variations::VariationNote;
use serde::Serialize;
use serde::ser::SerializeStruct;

/// How much a note asks of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Informs only; does not count toward `check`'s exit code.
    Info,
    /// Asks the user to look; `check` fails on it.
    Warning,
    /// The sheet could not be drawn.
    Error,
}

/// A note in words: what the MCP server returns and what the CLI prints (`message`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Note {
    /// A stable snake_case name of the kind of note, such as `number_conflict`.
    pub kind: &'static str,
    pub severity: Severity,
    /// The course the note is about, if any.
    pub course: Option<String>,
    /// The message in the program language, as the CLI prints it.
    pub message: String,
}

/// A note of the library with the course it is about.
#[derive(Debug)]
pub struct Notice {
    /// The course of the sheet, else the course the note names, else `None`.
    pub course: Option<String>,
    pub value: NoteValue,
}

/// The kinds of notes a sheet gets.
#[derive(Debug)]
pub enum NoteValue {
    /// A note about a sheet or the course file.
    Sheet(SheetNote),
    /// A note of the print report: the map on the page.
    Print(PrintNote),
    /// The sheet could not be drawn.
    SheetFailed(ExportError),
    /// A forest map read from an OCAD file: core matches its numbers against the sprint and school sets only, so
    /// forest symbols are missing and the rest prints with sprint symbols (code `ocd_forest_symbols`, a warning).
    OcdForestSymbols,
    /// What the import of the map file left out (an OCAD file, ADR 0087). `mapped_percent` is the share of the
    /// printable objects that mapped, for the code `ocd_mostly_unmapped` only.
    Import {
        note: ImportNote,
        mapped_percent: Option<u32>,
    },
}

impl Notice {
    /// A note of the print report of the sheet of `course`.
    pub fn print(course: Option<&str>, note: PrintNote) -> Self {
        Notice {
            course: course.map(str::to_string),
            value: NoteValue::Print(note),
        }
    }

    /// A sheet note; on a sheet without a course, the course the note itself names.
    pub fn sheet(course: Option<&str>, note: SheetNote) -> Self {
        let course = course
            .or_else(|| sheet_note_kind(&note).1)
            .map(str::to_string);
        Notice {
            course,
            value: NoteValue::Sheet(note),
        }
    }

    /// The sheet of `course` (or a layout sheet) could not be drawn.
    pub fn failed(course: Option<&str>, error: ExportError) -> Self {
        Notice {
            course: course.map(str::to_string),
            value: NoteValue::SheetFailed(error),
        }
    }

    /// The notes about the map file of a project or a `render`: what the import of an OCAD file left out, in the
    /// order the reader gave them, and the warning for a forest map read from an OCAD file (found by the magic of
    /// the file at `path`, with `kind` the map kind in use). Empty for an `.omap`.
    pub fn map_file(map: &MapDocument, path: &std::path::Path, kind: MapKind) -> Vec<Notice> {
        let mut notes = Notice::imports(map);
        notes.extend(Notice::forest_symbols(path, kind));
        notes
    }

    /// The warning for a forest map read from an OCAD file, if `kind` is `forest` and the file at `path` has the
    /// OCAD magic.
    pub fn forest_symbols(path: &std::path::Path, kind: MapKind) -> Option<Notice> {
        (kind == MapKind::Forest && freemapper_print::scale::is_ocad_file(path)).then_some(Notice {
            course: None,
            value: NoteValue::OcdForestSymbols,
        })
    }

    /// The notes of the import of `map`, in the order the reader gave them. Empty for an `.omap`.
    pub fn imports(map: &MapDocument) -> Vec<Notice> {
        let unmapped = map
            .import_notes
            .iter()
            .find(|n| n.code == OCD_SYMBOL_UNMAPPED)
            .map_or(0, |n| n.count);
        map.import_notes
            .iter()
            .map(|note| {
                // `count` of `ocd_mostly_unmapped` is mapped plus unmapped objects (core ADR 0051), so the
                // share needs the count of the unmapped note too.
                let mapped_percent =
                    (note.code == OCD_MOSTLY_UNMAPPED && note.count > 0).then(|| {
                        let mapped = note.count.saturating_sub(unmapped);
                        u32::try_from(mapped * 100 / note.count).unwrap_or(100)
                    });
                Notice {
                    course: None,
                    value: NoteValue::Import {
                        note: note.clone(),
                        mapped_percent,
                    },
                }
            })
            .collect()
    }

    /// A stable snake_case name of the kind of note.
    pub fn kind(&self) -> &'static str {
        match &self.value {
            NoteValue::Import { note, .. } => note.code,
            NoteValue::OcdForestSymbols => "ocd_forest_symbols",
            NoteValue::Sheet(note) => sheet_note_kind(note).0,
            NoteValue::Print(note) => note.kind(),
            NoteValue::SheetFailed(_) => "sheet_failed",
        }
    }

    pub fn severity(&self) -> Severity {
        match &self.value {
            NoteValue::Sheet(note) if note.is_info() => Severity::Info,
            NoteValue::Sheet(note) if note.is_error() => Severity::Error,
            NoteValue::Sheet(_) | NoteValue::Print(_) => Severity::Warning,
            NoteValue::SheetFailed(_) => Severity::Error,
            NoteValue::OcdForestSymbols => Severity::Warning,
            NoteValue::Import { note, .. } => match note.severity {
                ImportSeverity::Info => Severity::Info,
                // A severity of a later core version asks to look until this program knows it.
                _ => Severity::Warning,
            },
        }
    }
}

impl Serialize for Notice {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("Notice", 3)?;
        s.serialize_field("kind", self.kind())?;
        s.serialize_field("severity", &self.severity())?;
        s.serialize_field("course", &self.course)?;
        s.end()
    }
}

/// A note of the print report, with what its text needs to know about the page.
#[derive(Debug, Clone, PartialEq)]
pub enum PrintNote {
    /// The standard does not foresee the print scale for the map kind.
    NonStandardScale { print_scale: u32, kind: MapKind },
    /// The map reaches `x_mm` and `y_mm` past the frame. The rest says which hints the text gives.
    Overflow {
        x_mm: f64,
        y_mm: f64,
        paper: Paper,
        /// The orientation was chosen, so trying the other one is worth a hint.
        explicit_orientation: bool,
        kind: MapKind,
        print_scale: u32,
        /// The page is a layout's sheet, so the text also points at `centre_map_mm` and `crop`.
        in_layout: bool,
    },
    /// Objects not drawn because their symbol is unknown or hidden.
    Skipped(usize),
    /// Objects of a type the reader does not know.
    UnknownType(usize),
    /// Objects whose drawing a limit cut short.
    Truncated(usize),
    /// Objects not drawn because the page budget was spent.
    PageLimit(usize),
    /// Objects whose symbol lost an area pattern when read.
    DroppedPattern(usize),
    /// Font families that Arimo stands in for.
    SubstitutedFonts(Vec<String>),
    /// Characters the embedded font has no glyph for.
    MissingGlyphs(Vec<char>),
}

impl PrintNote {
    fn kind(&self) -> &'static str {
        match self {
            PrintNote::NonStandardScale { .. } => "non_standard_scale",
            PrintNote::Overflow { .. } => "overflow",
            PrintNote::Skipped(_) => "skipped_objects",
            PrintNote::UnknownType(_) => "unknown_type_objects",
            PrintNote::Truncated(_) => "truncated_objects",
            PrintNote::PageLimit(_) => "page_limit",
            PrintNote::DroppedPattern(_) => "dropped_pattern_objects",
            PrintNote::SubstitutedFonts(_) => "substituted_fonts",
            PrintNote::MissingGlyphs(_) => "missing_glyphs",
        }
    }
}

/// The notes of a print report, in the order the CLI prints them. `explicit_orientation`: the orientation was
/// chosen. `in_layout`: the page is a layout's sheet.
pub fn print_notes(
    report: &PrintReport,
    paper: Paper,
    explicit_orientation: bool,
    kind: MapKind,
    in_layout: bool,
) -> Vec<PrintNote> {
    let mut notes = Vec::new();
    if report.non_standard_scale {
        notes.push(PrintNote::NonStandardScale {
            print_scale: report.print_scale,
            kind,
        });
    }
    if let Some((x, y)) = report.overflow_mm
        && (x > 0.0 || y > 0.0)
    {
        notes.push(PrintNote::Overflow {
            x_mm: x,
            y_mm: y,
            paper,
            explicit_orientation,
            kind,
            print_scale: report.print_scale,
            in_layout,
        });
    }
    let counted = [
        (
            PrintNote::Skipped as fn(usize) -> PrintNote,
            report.skipped_objects,
        ),
        (PrintNote::UnknownType, report.unknown_type_objects),
        (PrintNote::Truncated, report.truncated_objects),
        (PrintNote::PageLimit, report.objects_not_drawn_page_limit),
        (PrintNote::DroppedPattern, report.dropped_pattern_objects),
    ];
    for (note, count) in counted {
        if count > 0 {
            notes.push(note(count));
        }
    }
    if !report.substituted_fonts.is_empty() {
        notes.push(PrintNote::SubstitutedFonts(
            report.substituted_fonts.clone(),
        ));
    }
    if !report.missing_glyphs.is_empty() {
        notes.push(PrintNote::MissingGlyphs(report.missing_glyphs.clone()));
    }
    notes
}

/// The kind name of a sheet note and the course it names, if any. No wildcard arm: a new kind of note does not
/// compile until it has a name.
fn sheet_note_kind(note: &SheetNote) -> (&'static str, Option<&str>) {
    use SheetNote as N;
    match note {
        N::ElementOutsidePage { .. } => ("element_outside_page", None),
        N::ElementOverlapsMap { .. } => ("element_overlaps_map", None),
        N::LargerThanA3 => ("larger_than_a3", None),
        N::MissingScaleOrContour { .. } => ("missing_scale_or_contour", None),
        N::FooterOverlapsMap { .. } => ("footer_overlaps_map", None),
        N::FooterOutsidePage { .. } => ("footer_outside_page", None),
        N::FooterCoversElement { .. } => ("footer_covers_element", None),
        N::MissingScaleCheckBar { .. } => ("missing_scale_check_bar", None),
        N::MapCropped { .. } => ("map_cropped", None),
        N::MapCroppedToCourse { .. } => ("map_cropped_to_course", None),
        N::NorthLinesAdded { .. } => ("north_lines_added", None),
        N::NorthLinesWithoutSymbol { .. } => ("north_lines_without_symbol", None),
        N::CopyrightTruncated { .. } => ("copyright_truncated", None),
        N::CopyrightLineCut { .. } => ("copyright_line_cut", None),
        N::LogoSkipped { .. } => ("logo_skipped", None),
        N::LogoSimplified { .. } => ("logo_simplified", None),
        N::UnknownPlaceholder { .. } => ("unknown_placeholder", None),
        N::UnknownPart { .. } => ("unknown_part", None),
        N::CreditLineMoved { .. } => ("credit_line_moved", None),
        N::CourseOutsideFrame { course, .. } => ("course_outside_frame", Some(course)),
        N::DefaultLayout { course, .. } => ("default_layout", Some(course)),
        N::ElementCoversCourse { .. } => ("element_covers_course", None),
        N::NoDescriptionBox { course, .. } => ("no_description_box", Some(course)),
        N::DescriptionBelowStandard { course, .. } => ("description_below_standard", Some(course)),
        N::DescriptionBelowMinimum { course, .. } => ("description_below_minimum", Some(course)),
        N::DescriptionOmitted { course } => ("description_omitted", Some(course)),
        N::DescriptionOnBackPage { course } => ("description_on_back_page", Some(course)),
        N::PartBackTaken { course } => ("part_back_taken", Some(course)),
        N::DescriptionCoversElement { course, .. } => ("description_covers_element", Some(course)),
        N::DescriptionCoversNumber { course, .. } => ("description_covers_number", Some(course)),
        N::UnknownDescriptionSymbol { course, .. } => ("unknown_description_symbol", Some(course)),
        N::DescriptionTextLanguage { course, .. } => ("description_text_language", Some(course)),
        N::CourseTextPlaceholder {
            course, problem, ..
        } => (
            match problem {
                PlaceholderProblem::Unknown => "course_text_placeholder_unknown",
                PlaceholderProblem::NoValue => "course_text_value_unknown",
                PlaceholderProblem::Relay => "course_text_relay",
            },
            Some(course),
        ),
        N::DescriptionTextsNotRead(_) => ("description_texts_unread", None),
        N::OverprintCut { course } => ("overprint_cut", Some(course)),
        N::MasksCapped { course, .. } => ("masks_capped", Some(course)),
        N::OverprintInMaskedArea { course, .. } => ("overprint_in_masked_area", Some(course)),
        N::ControlInMaskedArea { course, .. } => ("control_in_masked_area", Some(course)),
        N::MaskCoversNothing { course, .. } => ("mask_covers_nothing", Some(course)),
        N::WhiteOutsCoverNothing { course, .. } => ("white_outs_cover_nothing", Some(course)),
        N::ElementCoversWindow { course, .. } => ("element_covers_window", Some(course)),
        N::MaskLeavesNoWindow { course, .. } => ("mask_leaves_no_window", Some(course)),
        N::PartMaskUncovers { course, .. } => ("part_mask_uncovers", Some(course)),
        N::MaskCheckLimited { course } => ("mask_check_limited", Some(course)),
        N::CourseValueUnknown { course, .. } => ("course_value_unknown", Some(course)),
        N::CoursePlaceholderNotFilled { .. } => ("course_placeholder_not_filled", None),
        N::NumberConflict(c) => ("number_conflict", Some(&c.course)),
        N::NumberGapOutOfRange { course, .. } => ("number_gap_out_of_range", Some(course)),
        N::NumberSearchLimited { course } => ("number_search_limited", Some(course)),
        N::Course(note) => course_note_kind(note),
        N::Fit(note) => (fit_note_kind(note), None),
        N::Stale(stale) => stale_kind(stale),
        N::Mask(note) => mask_note_kind(note),
        N::Variation(note) => variation_note_kind(note),
        N::Part(note) => (part_note_kind(note), Some(note.course())),
        N::Appearance(note) => (appearance_note_kind(note), None),
    }
}

fn part_note_kind(note: &PartNote) -> &'static str {
    match note {
        PartNote::Parts { .. } => "course_parts",
        PartNote::TooMany { .. } => "parts_too_many",
        PartNote::FlipPageDiffers { .. } => "part_flip_page_differs",
        PartNote::FlipThirdSide { .. } => "part_flip_third_side",
        PartNote::StaleRow { .. } => "stale_part_row",
    }
}

fn appearance_note_kind(note: &AppearanceNote) -> &'static str {
    match note {
        AppearanceNote::Applied(_) => "course_appearance",
        AppearanceNote::Unused(_) => "course_appearance_unused",
        AppearanceNote::OutOfRange { .. } => "course_appearance_range",
        AppearanceNote::NotRead(_) => "course_appearance_unread",
    }
}

fn variation_note_kind(note: &VariationNote) -> (&'static str, Option<&str>) {
    let kind = match note {
        VariationNote::Unchosen { .. } => "course_variations",
        VariationNote::Unreadable { .. } => "course_variations_unreadable",
        VariationNote::Unknown { .. } => "variation_unknown",
        VariationNote::TooMany { .. } => "variation_too_many",
        VariationNote::AssignmentsUnmatched { .. } => "variation_assignments_unmatched",
        VariationNote::FamilyUnknown { .. } => "variation_family_unknown",
        VariationNote::TeamRowsUnmatched { .. } => "variation_team_rows_unmatched",
        VariationNote::TooManyInAll { .. } => "variation_too_many_in_all",
        VariationNote::NameTaken { .. } => "variation_name_taken",
        VariationNote::ControlNotVisited { .. } => "variation_control_not_visited",
    };
    (kind, note.course())
}

fn course_note_kind(note: &CourseNote) -> (&'static str, Option<&str>) {
    match note {
        CourseNote::UnknownElement(_) => ("course_unknown_element", None),
        CourseNote::Forked { .. } => ("course_forked", None),
        CourseNote::AlternativeControls(course) => ("course_alternative_controls", Some(course)),
        CourseNote::NotesTruncated => ("course_notes_truncated", None),
        CourseNote::WhiteOutLaterInM4 => ("course_white_out", None),
        CourseNote::NoDescriptions => ("course_no_descriptions", None),
        CourseNote::MapIssueAsStart(_) => ("course_map_issue_as_start", None),
        CourseNote::Variations(course) => ("course_variations", Some(course)),
    }
}

fn fit_note_kind(note: &FitNote) -> &'static str {
    match note {
        FitNote::YUpDetected => "fit_y_up_detected",
        FitNote::OrientationAssumed => "fit_orientation_assumed",
        FitNote::AxisAgainstFormat { .. } => "fit_axis_against_format",
        FitNote::ScaleUnchecked => "fit_scale_unchecked",
        FitNote::GeorefChecked { .. } => "fit_georef_checked",
        FitNote::GeorefSkipped(_) => "fit_georef_skipped",
        FitNote::GeorefCheckOff => "fit_georef_check_off",
        FitNote::PlacedByGeoref(_) => "fit_placed_by_georef",
    }
}

fn stale_kind(stale: &Stale) -> (&'static str, Option<&str>) {
    match stale {
        Stale::Assignment { course } => ("stale_assignment", Some(course)),
        Stale::Correction { scope, .. } => (
            "stale_correction",
            match scope {
                CorrectionScope::Course(course) | CorrectionScope::Part { course, .. } => {
                    Some(course)
                }
                CorrectionScope::Layout(_) => None,
            },
        ),
        Stale::CorrectionOverridesChangedBase { .. } => ("stale_changed_base", None),
        Stale::Mask { course, .. } => ("stale_mask", Some(course)),
        Stale::VariationRow { course, .. } => ("stale_variation_row", Some(course)),
        Stale::VariationsOnPlainCourse { course } => ("stale_variations", Some(course)),
    }
}

fn mask_note_kind(note: &MaskNote) -> (&'static str, Option<&str>) {
    match note {
        MaskNote::MaskUnused { .. } => ("mask_unused", None),
        MaskNote::WhiteOutByNumber { course, .. } => ("white_out_by_number", Some(course)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_notes_have_their_kind_and_severity() {
        use freemapper_print::appearance::{Difference, Setting};
        let differences = vec![Difference::BoldNumbers];
        let range = AppearanceNote::OutOfRange {
            setting: Setting::Circle,
            value: 9.0,
        };
        for (note, kind, severity) in [
            (
                AppearanceNote::Applied(differences.clone()),
                "course_appearance",
                Severity::Info,
            ),
            (
                AppearanceNote::Unused(differences),
                "course_appearance_unused",
                Severity::Info,
            ),
            (range, "course_appearance_range", Severity::Warning),
            (
                AppearanceNote::NotRead(String::new()),
                "course_appearance_unread",
                Severity::Warning,
            ),
        ] {
            let notice = Notice::sheet(None, SheetNote::Appearance(note));
            assert_eq!((notice.kind(), notice.severity()), (kind, severity));
            assert_eq!(notice.course, None);
        }
    }

    #[test]
    fn variation_notes_have_their_kind_course_and_severity() {
        use freemapper_print::course::VariationError;
        let c = || "Gabel".to_string();
        let cases = [
            (
                VariationNote::Unchosen {
                    course: c(),
                    count: 2,
                    codes: vec!["A".into(), "B".into()],
                },
                "course_variations",
                Some("Gabel"),
                Severity::Warning,
            ),
            (
                VariationNote::Unreadable {
                    course: c(),
                    reason: VariationError::Score,
                },
                "course_variations_unreadable",
                Some("Gabel"),
                Severity::Warning,
            ),
            (
                VariationNote::Unknown {
                    course: c(),
                    code: "C".into(),
                    valid: vec!["A".into()],
                },
                "variation_unknown",
                Some("Gabel"),
                Severity::Error,
            ),
            (
                VariationNote::TooMany {
                    course: c(),
                    chosen: 501,
                    max: 500,
                },
                "variation_too_many",
                Some("Gabel"),
                Severity::Error,
            ),
            (
                VariationNote::AssignmentsUnmatched {
                    course: c(),
                    codes: vec!["C".into()],
                },
                "variation_assignments_unmatched",
                Some("Gabel"),
                Severity::Warning,
            ),
            (
                VariationNote::FamilyUnknown {
                    families: vec!["Staffel".into()],
                    more: 0,
                },
                "variation_family_unknown",
                None,
                Severity::Info,
            ),
            (
                VariationNote::TeamRowsUnmatched {
                    rows: 2,
                    courses: vec!["Gabel".into()],
                },
                "variation_team_rows_unmatched",
                None,
                Severity::Warning,
            ),
            (
                VariationNote::TooManyInAll {
                    chosen: 2001,
                    max: 2000,
                },
                "variation_too_many_in_all",
                None,
                Severity::Error,
            ),
            (
                VariationNote::NameTaken {
                    course: c(),
                    name: "Gabel A".into(),
                },
                "variation_name_taken",
                Some("Gabel"),
                Severity::Error,
            ),
            (
                VariationNote::ControlNotVisited {
                    course: "Gabel B".into(),
                    control: "32".into(),
                },
                "variation_control_not_visited",
                Some("Gabel B"),
                Severity::Info,
            ),
        ];
        for (note, kind, course, severity) in cases {
            let notice = Notice::sheet(None, SheetNote::Variation(note));
            assert_eq!(notice.kind(), kind);
            assert_eq!(notice.course.as_deref(), course, "{kind}");
            assert_eq!(notice.severity(), severity, "{kind}");
            let json = serde_json::to_value(&notice).unwrap();
            assert_eq!(json["kind"], kind);
            assert_eq!(json["severity"], serde_json::to_value(severity).unwrap());
        }
    }

    #[test]
    fn part_notes_have_their_kind_course_and_severity() {
        let c = || "X".to_string();
        let cases = [
            (
                PartNote::Parts {
                    course: c(),
                    settings: c(),
                    parts: 2,
                    files: vec!["X.pdf".into()],
                },
                "course_parts",
                Severity::Info,
            ),
            (
                PartNote::TooMany {
                    course: c(),
                    parts: 51,
                },
                "parts_too_many",
                Severity::Warning,
            ),
            (
                PartNote::FlipPageDiffers {
                    course: c(),
                    front: 1,
                    back: 2,
                },
                "part_flip_page_differs",
                Severity::Warning,
            ),
            (
                PartNote::FlipThirdSide {
                    course: c(),
                    part: 3,
                },
                "part_flip_third_side",
                Severity::Warning,
            ),
            (
                PartNote::StaleRow {
                    table: freemapper_print::courses::RowTable::Assignment,
                    course: c(),
                    part: 3,
                    last: Some(2),
                    control: None,
                },
                "stale_part_row",
                Severity::Warning,
            ),
        ];
        for (note, kind, severity) in cases {
            let notice = Notice::sheet(None, SheetNote::Part(note));
            assert_eq!(notice.kind(), kind);
            assert_eq!(notice.course.as_deref(), Some("X"));
            assert_eq!(notice.severity(), severity, "{kind}");
        }
    }

    #[test]
    fn stale_variation_rows_have_their_kind_course_and_severity() {
        use freemapper_print::courses::RowTable;
        let cases = [
            (
                Stale::VariationRow {
                    table: RowTable::Correction,
                    course: "Gabel A".into(),
                    base: "Gabel".into(),
                },
                "stale_variation_row",
                "Gabel A",
            ),
            (
                Stale::VariationsOnPlainCourse {
                    course: "Kurz".into(),
                },
                "stale_variations",
                "Kurz",
            ),
        ];
        for (stale, kind, course) in cases {
            let notice = Notice::sheet(None, SheetNote::Stale(stale));
            assert_eq!(notice.kind(), kind);
            assert_eq!(notice.course.as_deref(), Some(course));
            assert_eq!(notice.severity(), Severity::Warning);
        }
    }

    #[test]
    fn course_sheet_notes_have_their_kind_course_and_severity() {
        let c = || "Kurz".to_string();
        let placeholder = |problem| SheetNote::CourseTextPlaceholder {
            course: c(),
            problem,
            names: vec!["$(Foo)".into()],
        };
        let cases = [
            (
                SheetNote::DescriptionBelowStandard {
                    course: c(),
                    cell_mm: 4.5,
                },
                "description_below_standard",
                Severity::Warning,
            ),
            (
                SheetNote::DescriptionBelowMinimum {
                    course: c(),
                    cell_mm: 4.5,
                    min_mm: 5.0,
                },
                "description_below_minimum",
                Severity::Warning,
            ),
            (
                SheetNote::DescriptionOmitted { course: c() },
                "description_omitted",
                Severity::Info,
            ),
            (
                SheetNote::DescriptionOnBackPage { course: c() },
                "description_on_back_page",
                Severity::Info,
            ),
            (
                SheetNote::PartBackTaken { course: c() },
                "part_back_taken",
                Severity::Warning,
            ),
            (
                SheetNote::DescriptionCoversElement {
                    course: c(),
                    id: "logo".into(),
                },
                "description_covers_element",
                Severity::Warning,
            ),
            (
                SheetNote::DescriptionCoversNumber {
                    course: c(),
                    controls: vec!["31".into()],
                    back_taken: false,
                },
                "description_covers_number",
                Severity::Warning,
            ),
            (
                SheetNote::PartMaskUncovers {
                    course: c(),
                    controls: vec![freemapper_print::courses::StopName::Control("31".into())],
                    remedy: freemapper_print::sheet::PartMaskRemedy {
                        rows: freemapper_print::courses::SheetRows {
                            course: c(),
                            part: Some(1),
                            by_name: true,
                            taken: false,
                            shared: false,
                        },
                        own_mask: false,
                    },
                },
                "part_mask_uncovers",
                Severity::Warning,
            ),
            (
                placeholder(PlaceholderProblem::Unknown),
                "course_text_placeholder_unknown",
                Severity::Warning,
            ),
            (
                placeholder(PlaceholderProblem::NoValue),
                "course_text_value_unknown",
                Severity::Info,
            ),
            (
                placeholder(PlaceholderProblem::Relay),
                "course_text_relay",
                Severity::Info,
            ),
        ];
        for (note, kind, severity) in cases {
            // A layout sheet takes the course the note names.
            let notice = Notice::sheet(None, note);
            assert_eq!(notice.kind(), kind);
            assert_eq!(notice.course.as_deref(), Some("Kurz"), "{kind}");
            assert_eq!(notice.severity(), severity, "{kind}");
            let json = serde_json::to_value(&notice).unwrap();
            assert_eq!(json["kind"], kind);
            assert_eq!(json["course"], "Kurz");
        }
    }
}
