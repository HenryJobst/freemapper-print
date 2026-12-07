// SPDX-License-Identifier: AGPL-3.0-or-later

//! Map kinds and the symbol size table live in `freemapper-printrules` (ADR 0056); this module re-exports
//! them and adds what needs the map file: the `freemapper.toml` next to a map and the guess of the kind.

use std::path::Path;

pub use crate::printrules::scale::*;

use crate::omap::MapDocument;

pub use freemapper_contract::SidecarError;
use freemapper_contract::{Sidecar, SidecarKind};

/// The map kind from `freemapper.toml` next to `map_path`: `Ok(None)` without the file, without
/// `map_kind` in it or with a kind this version does not know (a newer freemapper may write one), an
/// error when the file exists but cannot be read or parsed. The reader is the contract's (core ADR 0027).
pub fn read_sidecar(map_path: &Path) -> Result<Option<MapKind>, SidecarError> {
    Ok(Sidecar::next_to(map_path)?.and_then(|s| match s.map_kind {
        SidecarKind::Known(kind) => Some(kind),
        SidecarKind::Absent | SidecarKind::Unknown(_) => None,
    }))
}

/// The map title from `freemapper.toml` next to `map_path`: `Ok(None)` without the file, without `title`
/// in it or with an empty one, an error when the file exists but cannot be read or parsed.
pub fn read_sidecar_title(map_path: &Path) -> Result<Option<String>, SidecarError> {
    Ok(Sidecar::next_to(map_path)?.and_then(|s| s.title().map(str::to_owned)))
}

/// The contour interval in metres from `freemapper.toml` next to `map_path` (its `[contours] interval_m`):
/// `Ok(None)` without the file or the key, which means the standard interval of the kind applies, an
/// error when the file exists but cannot be read or parsed.
pub fn read_sidecar_contour_interval(map_path: &Path) -> Result<Option<f64>, SidecarError> {
    Ok(Sidecar::next_to(map_path)?.and_then(|s| s.contour_interval_m()))
}

/// Whether the file at `path` starts with the OCAD magic (the first two bytes, not the name). An unreadable file
/// is not one; reading the map reports it.
pub fn is_ocad_file(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 2];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && crate::omap::ocd::is_ocd(&head)
}

/// Infers the map kind: `freemapper.toml` next to the map wins; otherwise the symbol set name and
/// scale decide. A `freemapper.toml` that cannot be used counts as missing; [`read_sidecar`] tells
/// why.
pub fn infer_kind(map: &MapDocument, map_path: &Path) -> Option<MapKind> {
    if let Ok(Some(kind)) = read_sidecar(map_path) {
        return Some(kind);
    }
    let name = map.symbol_set.name.to_lowercase();
    let scale = map.georef.scale_denominator;
    let sprint_marker = name.contains("issprom") || name.contains("sprint");
    if sprint_marker {
        // 1:1000 is also a sprint scale now; a set that old maps carry at that scale stays a schoolyard map.
        return match scale {
            1000 => Some(MapKind::Schoolyard),
            _ => MapKind::Sprint
                .scale_range()
                .contains(&scale)
                .then_some(MapKind::Sprint),
        };
    }
    if name.contains("isom") {
        return MapKind::Forest
            .scale_range()
            .contains(&scale)
            .then_some(MapKind::Forest);
    }
    // No marker in the set name: only scales above the sprint range are unambiguous. 1:5000 is both a
    // sprint and a forest scale, so it stays unknown and the caller asks for an explicit kind. 1:7500 is in
    // both ranges too, but forest maps use it as a usual scale, sprint maps only as a free one.
    (7500..=*MapKind::Forest.scale_range().end())
        .contains(&scale)
        .then_some(MapKind::Forest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::omap::read::read_map_file;

    const LUEBECK: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/maps/luebeck.omap"
    );
    const FOREST: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/maps/forest-sample.omap"
    );

    #[test]
    fn infer_from_sidecar() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("freemapper.toml"),
            "title = \"x\"\nmap_kind = \"schoolyard\"\n",
        )
        .unwrap();
        let map = read_map_file(Path::new(LUEBECK)).unwrap();
        assert_eq!(
            infer_kind(&map, &dir.path().join("a.omap")),
            Some(MapKind::Schoolyard)
        );
    }

    #[test]
    fn infer_from_symbol_set() {
        let map = read_map_file(Path::new(LUEBECK)).unwrap();
        assert_eq!(infer_kind(&map, Path::new(LUEBECK)), Some(MapKind::Sprint));
        let map = read_map_file(Path::new(FOREST)).unwrap();
        assert_eq!(infer_kind(&map, Path::new(FOREST)), Some(MapKind::Forest));
    }

    #[test]
    fn infer_forest_by_scale_without_marker() {
        let mut map = read_map_file(Path::new(LUEBECK)).unwrap();
        map.symbol_set.name = String::new();
        map.georef.scale_denominator = 10000;
        assert_eq!(infer_kind(&map, Path::new(LUEBECK)), Some(MapKind::Forest));
        map.symbol_set.name = "Custom".into();
        assert_eq!(infer_kind(&map, Path::new(LUEBECK)), Some(MapKind::Forest));
    }

    #[test]
    fn infer_none_at_5000_without_marker() {
        let mut map = read_map_file(Path::new(LUEBECK)).unwrap();
        map.symbol_set.name = String::new();
        map.georef.scale_denominator = 5000;
        assert_eq!(infer_kind(&map, Path::new(LUEBECK)), None);
    }

    #[test]
    fn broken_sidecar_is_reported_and_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let map_path = dir.path().join("a.omap");
        // A key of the wrong type counts as absent in the contract's reader; only text that is no TOML fails.
        std::fs::write(dir.path().join("freemapper.toml"), "map_kind = 4000\n").unwrap();
        assert_eq!(read_sidecar(&map_path).unwrap(), None);
        std::fs::write(dir.path().join("freemapper.toml"), "map_kind = \n").unwrap();
        let err = read_sidecar(&map_path).unwrap_err();
        assert!(
            err.to_string().contains("freemapper.toml is not valid"),
            "{err}"
        );
        let map = read_map_file(Path::new(LUEBECK)).unwrap();
        assert_eq!(
            infer_kind(&map, &map_path),
            Some(MapKind::Sprint),
            "falls back to the file"
        );
        // Without map_kind, or without the file: no kind, no error.
        std::fs::write(dir.path().join("freemapper.toml"), "title = \"x\"\n").unwrap();
        assert!(read_sidecar(&map_path).unwrap().is_none());
        std::fs::remove_file(dir.path().join("freemapper.toml")).unwrap();
        assert!(read_sidecar(&map_path).unwrap().is_none());
    }

    #[test]
    fn an_unknown_kind_counts_as_absent_and_keeps_the_title() {
        let dir = tempfile::tempdir().unwrap();
        let map_path = dir.path().join("a.omap");
        std::fs::write(
            dir.path().join("freemapper.toml"),
            "map_kind = \"gym\"\ntitle = \"Halle\"\nfuture_key = 1\n",
        )
        .unwrap();
        assert_eq!(read_sidecar(&map_path).unwrap(), None);
        assert_eq!(
            read_sidecar_title(&map_path).unwrap().as_deref(),
            Some("Halle")
        );
        // The kind then comes from the map file.
        let map = read_map_file(Path::new(LUEBECK)).unwrap();
        assert_eq!(infer_kind(&map, &map_path), Some(MapKind::Sprint));
        // Names are matched as written.
        std::fs::write(
            dir.path().join("freemapper.toml"),
            "map_kind = \"Sprint\"\n",
        )
        .unwrap();
        assert_eq!(read_sidecar(&map_path).unwrap(), None);
    }

    #[test]
    fn sidecar_title_is_read_trimmed() {
        let dir = tempfile::tempdir().unwrap();
        let map_path = dir.path().join("x.omap");
        assert_eq!(read_sidecar_title(&map_path).unwrap(), None);
        let toml = dir.path().join("freemapper.toml");
        std::fs::write(&toml, "title = \"  Stadtsprint  \"\n").unwrap();
        assert_eq!(
            read_sidecar_title(&map_path).unwrap().as_deref(),
            Some("Stadtsprint")
        );
        std::fs::write(&toml, "title = \" \"\nmap_kind = \"sprint\"\n").unwrap();
        assert_eq!(read_sidecar_title(&map_path).unwrap(), None);
        assert_eq!(read_sidecar(&map_path).unwrap(), Some(MapKind::Sprint));
    }

    #[test]
    fn issprom_at_1000_is_a_schoolyard_map() {
        let mut map = read_map_file(Path::new(LUEBECK)).unwrap();
        map.georef.scale_denominator = 1000;
        assert_eq!(
            infer_kind(&map, Path::new(LUEBECK)),
            Some(MapKind::Schoolyard)
        );
    }

    #[test]
    fn scale_1000_stays_a_schoolyard_map_with_a_sprint_marker_and_unknown_without() {
        // Regression: 1:1000 is in the sprint range now, but a sprint-marked set at that scale stays a
        // schoolyard map, and without a marker nothing could be told before and nothing is now.
        let mut map = read_map_file(Path::new(LUEBECK)).unwrap();
        map.georef.scale_denominator = 1000;
        for name in ["ISSprOM 2019", "Sprint"] {
            map.symbol_set.name = name.into();
            assert_eq!(
                infer_kind(&map, Path::new(LUEBECK)),
                Some(MapKind::Schoolyard),
                "{name}"
            );
        }
        map.symbol_set.name = String::new();
        assert_eq!(infer_kind(&map, Path::new(LUEBECK)), None);
    }

    #[test]
    fn forest_fallback_boundaries() {
        let mut map = read_map_file(Path::new(LUEBECK)).unwrap();
        map.symbol_set.name = String::new();
        for (scale, kind) in [
            (7499, None),
            (7500, Some(MapKind::Forest)),
            (15000, Some(MapKind::Forest)),
            (15001, Some(MapKind::Forest)),
            (25000, Some(MapKind::Forest)),
            (25001, None),
        ] {
            map.georef.scale_denominator = scale;
            assert_eq!(infer_kind(&map, Path::new(LUEBECK)), kind, "1:{scale}");
        }
        // A sprint marker at a forest scale is no forest map: the caller asks.
        map.symbol_set.name = "ISSprOM 2019".into();
        map.georef.scale_denominator = 10000;
        assert_eq!(infer_kind(&map, Path::new(LUEBECK)), None);
    }

    #[test]
    fn infer_unknown() {
        let mut map = read_map_file(Path::new(LUEBECK)).unwrap();
        map.georef.scale_denominator = 25001;
        assert_eq!(infer_kind(&map, Path::new(LUEBECK)), None);
    }

    #[test]
    fn infer_sprint_at_a_free_scale_from_the_symbol_set() {
        let mut map = read_map_file(Path::new(LUEBECK)).unwrap();
        for (scale, kind) in [
            (499, None),
            (500, Some(MapKind::Sprint)),
            (2000, Some(MapKind::Sprint)),
            (8000, Some(MapKind::Sprint)),
            (8001, None),
        ] {
            map.georef.scale_denominator = scale;
            assert_eq!(infer_kind(&map, Path::new(LUEBECK)), kind, "1:{scale}");
        }
    }

    #[test]
    fn infer_forest_at_a_free_scale() {
        let mut map = read_map_file(Path::new(FOREST)).unwrap();
        for (scale, kind) in [
            (4999, None),
            (5000, Some(MapKind::Forest)),
            (25000, Some(MapKind::Forest)),
            (25001, None),
        ] {
            map.georef.scale_denominator = scale;
            assert_eq!(infer_kind(&map, Path::new(FOREST)), kind, "1:{scale}");
        }
        // Without a marker only the scales above the sprint range are unambiguous.
        map.symbol_set.name = String::new();
        for (scale, kind) in [
            (20000, Some(MapKind::Forest)),
            (25000, Some(MapKind::Forest)),
        ] {
            map.georef.scale_denominator = scale;
            assert_eq!(infer_kind(&map, Path::new(FOREST)), kind, "1:{scale}");
        }
    }
}
