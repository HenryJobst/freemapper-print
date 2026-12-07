# 0088. Free print scales

Date: 2026-12-07
Status: Accepted, supplements [0018](0018-symbols-scale-as-the-iof-standards-set.md)

## Context
freemapper now draws sprint maps at any scale from 1:500 to 1:8000 and forest maps from 1:5000 to 1:25000 and writes
the symbols already enlarged for the scale it draws at (freemapper ADR 0085 option B is replaced there). The core
holds the range and the enlargement formula once (`MapKind::scale_range`, `MapKind::symbol_enlargement`: base scale
divided by scale, clamped to 1.0 to 4.0). The table of the standards (ADR 0018) stays; `standard_enlargement` uses a
row where there is one and the formula elsewhere in the range.

## Decision
- The symbol factor stays the enlargement at the print scale divided by the enlargement at the map scale. A map drawn
  at 1:2000 and printed at 1:2000 has factor 1.0, printed at 1:4000 it has 0.5. Symbols are scaled once: by
  freemapper at drawing time, by print only for the difference.
- A print scale with no row in the table is not standard (`is_standard`). The warning stays, so that nobody mistakes
  the print for one the standards describe. The wording follows the symbols: below the base scale (reduction) the old
  text, where the formula enlarges them (`warning-non-standard-scale-enlarged`) a text that says they grow by the
  same rule. The code `non_standard_scale` of the note does not change.
- `infer_kind` without a `freemapper.toml` takes the range of the kind instead of fixed numbers: a set named ISSprOM
  or sprint is a sprint map at 1:500 to 1:8000 (1:1000 stays a schoolyard map, as before), a set named ISOM a forest
  map at 1:5000 to 1:25000. Without a name 1:7500 to 1:25000 means forest. Only the part above 1:8000 is
  unambiguous: 1:7500 to 1:8000 lies in the sprint range too, but there it is a free sprint scale and 1:7500 a usual
  forest scale, so print takes forest, and a sprint map without a name at those scales needs an explicit kind.
  1:5000 stays unknown.
- No scale list is kept in print: `allowed_scales` still lists the table rows and only feeds the hint "a print scale
  with a larger number, for example ...". The errors name the range through core.

## Consequences
- Maps and projects of older versions print unchanged: every table scale keeps its factor and its flag.
- A free map scale outside the range of the map kind is refused with the range in the message, as a print scale is.
- An `.ocd` that freemapper writes at a free sprint scale prints at the same symbol size as its `.omap`: the
  OCAD reader in core enlarges the ISSprOM set below 1:4000 by the same formula (core ADR 0051). Before that fix
  the set came in at 100 %, and the division above shrank it: 75 % at 1:3000, 50 % at 1:2000. The tests
  `a_sprint_ocd_at_3000_prints_its_symbols_at_133_percent` and `..._at_2000_..._200_percent` pin it. At 1:1000
  the reader does not enlarge (core ADR 0051): schoolyard maps lie there too, and one without a school-set symbol
  reads as ISSprOM, so a sprint `.ocd` at 1:1000 prints at 25 % of the standard size.
- Until freemapper-courseplan takes the new core it keeps the old range.

Source: plan 2026-12-06-free-map-scales (freemapper repository), Task 6; core `freemapper-printrules` scale module.
