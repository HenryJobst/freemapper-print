# OCAD fixtures

`sprint.ocd`, `school.ocd` and `shapes.ocd` are OCAD 12 files written by freemapper's own `.ocd` writer.
`sprint.omap`, `school.omap` and `shapes.omap` are the maps they were written from, in the same run. All six are
our own synthetic maps; no real OCAD map and no downloaded map data is in this folder.

- `sprint` (1:4000) and `school` (schoolyard, 1:1000) are the test project "Clara-Zetkin-Schule" of freemapper's
  offline tests, with test data.
- `shapes` is a small hand-made map: an area with one hole, a line with a Bezier curve, a point rotated by 40
  degrees and three texts of different alignment. Its `.omap` carries only the four symbols the objects use.

Source: copied unchanged from freemapper-core tag `v0.38.0`
(`crates/freemapper-omap/tests/fixtures/ocd/`, where its README has the generator code), which took them from
freemapper commit `1f03531b46dd6bc09e4733516ee95050ec46b420` (2026-12-04, `main`). Copied here 2026-12-06.

Licence of the fixtures: AGPL-3.0-or-later. The embedded symbol set is ISSprOM 2019 or the school map 2019 from
OpenOrienteering Mapper (GPL-3.0); those parts keep their licence.

What the files hold, as the reader sees them (core ADR 0051): the writer's own sheet objects (walkable-area fill,
title, scale bar, credit lines) are left out of the `.ocd` import and give `ocd_sheet_objects_ignored`; the files
list background maps that the reader does not print (`ocd_template_ignored`). The `shapes` file has two texts of
a second and third alignment that the reader cannot map back (`ocd_symbol_unmapped`).
