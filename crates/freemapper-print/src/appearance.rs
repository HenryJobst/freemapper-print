// SPDX-License-Identifier: AGPL-3.0-or-later

//! The appearance settings of a Purple Pen file on the course sheets (ADR 0096). Purple Pen keeps the sizes as
//! factors on the sizes of the standard, so a sheet draws standard size times the file's factor times the course
//! factor of its print scale.

use crate::course::extras::Appearance as FileSettings;
use crate::overprint::{CourseLook, number_size_styled};
use crate::rules::{CourseSymbolSizes, RuleSet};
use crate::scale::MapKind;

/// Smallest and largest factor of a course file that applies.
pub const RATIO_RANGE: (f64, f64) = (0.25, 4.0);
/// Largest number outline and centre dot of a course file that applies, in mm at the base scale.
pub const MAX_LOOK_MM: f64 = 5.0;
/// Differences below this do not count as a setting of their own.
const SAME: f64 = 1e-6;

/// One setting of the course file that differs from the standard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Difference {
    /// Factor on the control circle and the other point symbols.
    Circle(f64),
    /// Factor on the course lines.
    Line(f64),
    /// Factor on the height of the control numbers.
    Number(f64),
    BoldNumbers,
    /// White outline of the control numbers, mm.
    Outline(f64),
    /// Dot in the control circles, mm across.
    CentreDot(f64),
    /// Course colour, CMYK from 0 to 1.
    Purple([f64; 4]),
}

/// A setting that can lie outside its limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Circle,
    Line,
    Number,
    Outline,
    CentreDot,
    Purple,
}

/// What the appearance settings of the course file do to the sheets.
#[derive(Debug, Clone, PartialEq)]
pub enum AppearanceNote {
    /// The sheets differ from the standard in this, as the course file says.
    Applied(Vec<Difference>),
    /// The course file has these settings, and the project file asks for the standard.
    Unused(Vec<Difference>),
    /// The value is outside its limits and does not apply.
    OutOfRange { setting: Setting, value: f64 },
    /// The settings could not be read; the sheets follow the standard.
    NotRead(String),
}

impl AppearanceNote {
    /// Whether the user should look at it; the others only inform.
    pub fn is_warning(&self) -> bool {
        matches!(self, Self::OutOfRange { .. } | Self::NotRead(_))
    }
}

/// The appearance settings of a course file as read.
#[derive(Debug, Clone, PartialEq)]
pub enum FileAppearance {
    /// `None`: the file has none, as every IOF XML file.
    Read(Option<FileSettings>),
    /// A setting has no usable value; the text says which.
    NotRead(String),
}

impl Default for FileAppearance {
    fn default() -> Self {
        Self::Read(None)
    }
}

/// How the course sheets of an event look compared with the standard. The default is the standard.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Appearance {
    differences: Vec<Difference>,
}

/// The course symbols as a sheet draws them, at the base scale: the sizes and the look they cannot say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnSizes {
    pub symbols: CourseSymbolSizes,
    pub look: CourseLook,
}

impl From<CourseSymbolSizes> for DrawnSizes {
    fn from(symbols: CourseSymbolSizes) -> Self {
        DrawnSizes {
            symbols,
            look: CourseLook::default(),
        }
    }
}

impl DrawnSizes {
    /// The box of the control number `text` at the course factor `factor`, its outline included.
    pub fn number_size(&self, text: &str, factor: f64) -> (f64, f64) {
        number_size_styled(
            text,
            self.symbols.number_height_mm * factor,
            &self.look,
            factor,
        )
    }
}

impl Appearance {
    /// The look the settings of the course file `read` give, and the notes about it. `rules` holds the standard;
    /// with `use_file` unset the sheets follow it.
    pub fn new(
        read: &FileAppearance,
        use_file: bool,
        rules: &RuleSet,
    ) -> (Self, Vec<AppearanceNote>) {
        let settings = match read {
            FileAppearance::Read(Some(settings)) => settings,
            FileAppearance::Read(None) => return Default::default(),
            FileAppearance::NotRead(reason) if use_file => {
                return (
                    Self::default(),
                    vec![AppearanceNote::NotRead(reason.clone())],
                );
            }
            FileAppearance::NotRead(_) => return Default::default(),
        };
        let (differences, mut notes) = differences(settings, rules.purple_cmyk());
        if !use_file {
            let unused = (!differences.is_empty()).then_some(AppearanceNote::Unused(differences));
            return (Self::default(), unused.into_iter().collect());
        }
        if !differences.is_empty() {
            notes.insert(0, AppearanceNote::Applied(differences.clone()));
        }
        (Appearance { differences }, notes)
    }

    /// The course symbols of a map of `kind` under `rules` with the file's settings, at the base scale.
    pub fn sizes(&self, rules: &RuleSet, kind: MapKind) -> DrawnSizes {
        let mut drawn = DrawnSizes::from(rules.course_symbol(kind));
        let (s, look) = (&mut drawn.symbols, &mut drawn.look);
        for d in &self.differences {
            match *d {
                Difference::Circle(ratio) => {
                    for size in [
                        &mut s.circle_diameter_mm,
                        &mut s.start_side_mm,
                        &mut s.finish_inner_mm,
                        &mut s.finish_outer_mm,
                        &mut s.crossing_point_mm,
                        &mut s.first_aid_mm,
                        &mut s.first_aid_bar_mm,
                        &mut s.refreshment_mm,
                        &mut look.circle_ratio,
                    ] {
                        *size *= ratio;
                    }
                }
                Difference::Line(ratio) => {
                    s.line_width_mm *= ratio;
                    look.line_ratio *= ratio;
                    s.out_of_bounds_line_mm *= ratio;
                }
                Difference::Number(ratio) => s.number_height_mm *= ratio,
                Difference::BoldNumbers => look.number_bold = true,
                Difference::Outline(mm) => look.number_outline_mm = mm,
                Difference::CentreDot(mm) => look.center_dot_mm = mm,
                Difference::Purple(_) => {}
            }
        }
        drawn
    }

    /// The course colour as CMYK fractions from 0 to 1.
    pub fn purple_cmyk(&self, rules: &RuleSet) -> [f64; 4] {
        self.differences
            .iter()
            .find_map(|d| match d {
                Difference::Purple(cmyk) => Some(*cmyk),
                _ => None,
            })
            .unwrap_or_else(|| rules.purple_cmyk())
    }
}

/// The settings that differ from the standard, and a note for each one outside its limits. `purple` is the course
/// colour of the standard.
fn differences(s: &FileSettings, purple: [f64; 4]) -> (Vec<Difference>, Vec<AppearanceNote>) {
    let mut notes = Vec::new();
    // `value` when it lies in the limits and is not the standard's.
    let mut own = |setting, value: Option<f64>, standard: f64, (min, max): (f64, f64)| {
        let value = value.filter(|v| (v - standard).abs() > SAME || v.is_nan())?;
        if (min..=max).contains(&value) {
            return Some(value);
        }
        notes.push(AppearanceNote::OutOfRange { setting, value });
        None
    };
    let look = (0.0, MAX_LOOK_MM);
    let circle = own(Setting::Circle, s.circle_size_ratio, 1.0, RATIO_RANGE);
    let line = own(Setting::Line, s.line_width_ratio, 1.0, RATIO_RANGE);
    let number = own(Setting::Number, s.number_size_ratio, 1.0, RATIO_RANGE);
    let outline = own(Setting::Outline, s.number_outline_mm, 0.0, look);
    let dot = own(Setting::CentreDot, s.center_dot_mm, 0.0, look);
    // Purple Pen takes its own purple when a part is negative, so such a file asks for the standard.
    let cmyk = s
        .purple_cmyk
        .filter(|own| own.iter().all(|v| v.is_nan() || *v >= 0.0));
    let cmyk = cmyk.filter(|own| {
        own.iter()
            .zip(purple)
            .any(|(a, b)| (a - b).abs() > SAME || a.is_nan())
    });
    let cmyk = match cmyk.and_then(|c| c.into_iter().find(|v| !(0.0..=1.0).contains(v))) {
        Some(value) => {
            notes.push(AppearanceNote::OutOfRange {
                setting: Setting::Purple,
                value,
            });
            None
        }
        None => cmyk,
    };
    let differences = [
        circle.map(Difference::Circle),
        line.map(Difference::Line),
        number.map(Difference::Number),
        (s.number_bold == Some(true)).then_some(Difference::BoldNumbers),
        outline.map(Difference::Outline),
        dot.map(Difference::CentreDot),
        cmyk.map(Difference::Purple),
    ]
    .into_iter()
    .flatten()
    .collect();
    (differences, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::base;

    fn file(settings: FileSettings) -> FileAppearance {
        FileAppearance::Read(Some(settings))
    }

    fn full() -> FileSettings {
        FileSettings {
            circle_size_ratio: Some(1.5),
            line_width_ratio: Some(0.5),
            number_size_ratio: Some(1.25),
            number_bold: Some(true),
            number_outline_mm: Some(0.3),
            center_dot_mm: Some(0.4),
            purple_cmyk: Some([0.1, 0.9, 0.2, 0.0]),
            ..FileSettings::default()
        }
    }

    #[test]
    fn each_factor_changes_its_own_sizes_and_no_other() {
        let (a, notes) = Appearance::new(&file(full()), true, base());
        for kind in [MapKind::Sprint, MapKind::Forest, MapKind::Schoolyard] {
            let std = base().course_symbol(kind);
            let drawn = a.sizes(base(), kind);
            let expected = CourseSymbolSizes {
                circle_diameter_mm: std.circle_diameter_mm * 1.5,
                start_side_mm: std.start_side_mm * 1.5,
                finish_inner_mm: std.finish_inner_mm * 1.5,
                finish_outer_mm: std.finish_outer_mm * 1.5,
                crossing_point_mm: std.crossing_point_mm * 1.5,
                first_aid_mm: std.first_aid_mm * 1.5,
                first_aid_bar_mm: std.first_aid_bar_mm * 1.5,
                refreshment_mm: std.refreshment_mm * 1.5,
                line_width_mm: std.line_width_mm * 0.5,
                out_of_bounds_line_mm: std.out_of_bounds_line_mm * 0.5,
                number_height_mm: std.number_height_mm * 1.25,
                ..std
            };
            assert_eq!(drawn.symbols, expected);
            let look = drawn.look;
            assert_eq!((look.circle_ratio, look.line_ratio), (1.5, 0.5));
            assert!(look.number_bold);
            assert_eq!((look.number_outline_mm, look.center_dot_mm), (0.3, 0.4));
        }
        assert_eq!(a.purple_cmyk(base()), [0.1, 0.9, 0.2, 0.0]);
        let [AppearanceNote::Applied(d)] = &notes[..] else {
            panic!("{notes:?}");
        };
        assert_eq!(d.len(), 7);
    }

    #[test]
    fn defaults_written_out_are_no_difference() {
        let settings = FileSettings {
            circle_size_ratio: Some(1.0),
            line_width_ratio: Some(1.0),
            number_size_ratio: Some(1.0),
            number_bold: Some(false),
            number_outline_mm: Some(0.0),
            center_dot_mm: Some(0.0),
            purple_cmyk: Some(base().purple_cmyk()),
            ..FileSettings::default()
        };
        for read in [
            file(settings),
            file(FileSettings::default()),
            FileAppearance::default(),
        ] {
            assert_eq!(
                Appearance::new(&read, true, base()),
                (Appearance::default(), vec![])
            );
        }
        let plain = Appearance::default();
        let kind = MapKind::Sprint;
        assert_eq!(plain.sizes(base(), kind), base().course_symbol(kind).into());
        assert_eq!(plain.purple_cmyk(base()), base().purple_cmyk());
    }

    #[test]
    fn a_value_outside_its_limits_does_not_apply_and_warns() {
        let ratio = |v| FileSettings {
            circle_size_ratio: Some(v),
            ..FileSettings::default()
        };
        let outline = |v| FileSettings {
            number_outline_mm: Some(v),
            ..FileSettings::default()
        };
        let purple = |v| FileSettings {
            purple_cmyk: Some([0.0, v, 0.0, 0.0]),
            ..FileSettings::default()
        };
        for good in [
            ratio(0.25),
            ratio(4.0),
            outline(5.0),
            purple(0.0),
            purple(1.0),
        ] {
            let (_, notes) = Appearance::new(&file(good), true, base());
            assert!(matches!(notes[..], [AppearanceNote::Applied(_)]));
        }
        for (bad, setting) in [
            (ratio(0.0), Setting::Circle),
            (ratio(-1.0), Setting::Circle),
            (ratio(0.249), Setting::Circle),
            (ratio(4.01), Setting::Circle),
            (ratio(1e9), Setting::Circle),
            (ratio(f64::NAN), Setting::Circle),
            (ratio(f64::INFINITY), Setting::Circle),
            (outline(-0.1), Setting::Outline),
            (outline(5.1), Setting::Outline),
            (purple(1.1), Setting::Purple),
            (purple(f64::NAN), Setting::Purple),
        ] {
            let (a, notes) = Appearance::new(&file(bad), true, base());
            assert_eq!(a, Appearance::default());
            assert!(
                matches!(&notes[..], [n @ AppearanceNote::OutOfRange { setting: s, .. }]
                    if *s == setting && n.is_warning()),
                "{notes:?}"
            );
        }
    }

    #[test]
    fn a_negative_purple_asks_for_the_standard_without_a_note() {
        for cmyk in [[-1.0; 4], [0.1, 0.9, -1.0, 0.0]] {
            let settings = FileSettings {
                purple_cmyk: Some(cmyk),
                ..FileSettings::default()
            };
            assert_eq!(
                Appearance::new(&file(settings), true, base()),
                Default::default()
            );
        }
    }

    #[test]
    fn the_standard_leaves_the_settings_out_and_says_so() {
        let mut settings = full();
        settings.line_width_ratio = Some(100.0);
        let (a, notes) = Appearance::new(&file(settings), false, base());
        assert_eq!(a, Appearance::default());
        // A value that does not apply anyway needs no warning about its limits.
        let [n @ AppearanceNote::Unused(d)] = &notes[..] else {
            panic!("{notes:?}");
        };
        assert!(d.len() == 6 && !n.is_warning());
    }

    #[test]
    fn settings_that_could_not_be_read_warn_unless_the_standard_is_asked_for() {
        let (a, notes) = Appearance::new(&FileAppearance::NotRead("why".into()), true, base());
        assert_eq!(
            (a, notes),
            (
                Appearance::default(),
                vec![AppearanceNote::NotRead("why".into())]
            )
        );
        let (_, notes) = Appearance::new(&FileAppearance::NotRead("why".into()), false, base());
        assert!(notes.is_empty());
    }

    #[test]
    fn a_number_box_grows_with_its_factor_and_outline() {
        let (a, _) = Appearance::new(&file(full()), true, base());
        let drawn = a.sizes(base(), MapKind::Sprint);
        let (_, h) = drawn.number_size("12", 2.0);
        // 4 mm times 1.25, and 0.3 mm on both sides, all at factor 2.
        assert!((h - (4.0 * 1.25 + 0.6) * 2.0).abs() < 1e-9, "{h}");
    }
}
