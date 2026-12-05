// SPDX-License-Identifier: AGPL-3.0-or-later

//! The hand-made variation fixtures read the way their README rows say (course variations, Task 6).

use freemapper_print::course::{read_ppen_with_variations, read_team_assignments};

fn file(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/fixtures/courses/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn variations_fixture_has_a_plain_course_a_fork_and_a_loop() {
    let (event, variations) = read_ppen_with_variations(&file("luebeck-variations.ppen")).unwrap();
    assert!(variations.refused.is_empty(), "{:?}", variations.refused);
    let plain: Vec<&str> = event.courses.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(plain, ["Kurz"]);
    let names: Vec<&str> = variations.courses.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Gabel", "Schleife"]);
    // A fork of 2 and a loop of 3 bodies (3! orders).
    assert_eq!(variations.courses[0].count(), 2);
    assert_eq!(variations.courses[0].codes().unwrap(), ["A", "B"]);
    assert_eq!(variations.courses[1].count(), 6);
}

#[test]
fn the_path_fixture_is_the_a_path_of_gabel() {
    let (_, variations) = read_ppen_with_variations(&file("luebeck-variations.ppen")).unwrap();
    let gabel_a = variations.courses[0].expand("A").unwrap();
    let (event, _) = read_ppen_with_variations(&file("luebeck-variations-path.ppen")).unwrap();
    let plain = event.courses.iter().find(|c| c.name == "Gabel A").unwrap();
    assert_eq!(gabel_a.name, plain.name);
    let controls = |c: &freemapper_print::course::model::Course<_>| {
        c.stops
            .iter()
            .map(|s| s.control.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(controls(&gabel_a), controls(plain));
    assert_eq!(controls(&gabel_a).len(), 5);
}

#[test]
fn path_and_clash_fixtures_have_a_plain_gabel_a() {
    for name in [
        "luebeck-variations-path.ppen",
        "luebeck-variations-clash.ppen",
    ] {
        let (event, _) = read_ppen_with_variations(&file(name)).unwrap();
        assert!(event.courses.iter().any(|c| c.name == "Gabel A"), "{name}");
    }
}

#[test]
fn teams_fixture_lists_known_and_unknown_codes() {
    let t = read_team_assignments(&file("luebeck-teams.xml")).unwrap();
    assert_eq!(
        t.codes_by_family(),
        [
            (
                "Gabel".to_string(),
                vec!["A".to_string(), "B".to_string(), "C".to_string()]
            ),
            ("Schleife".to_string(), vec!["ABC".to_string()]),
            ("Staffel".to_string(), vec!["A".to_string()]),
        ]
    );
}
