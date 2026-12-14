# 0090. The editor gets its own look: pictograms and flat colour

Date: 2026-12-14
Status: Accepted, supplements [0059](0059-editor-follows-the-suite-pages.md)

## Context

The editor looked like the suite's neutral frame with browser defaults on top: grey bars, plain select lists,
text-only tree rows, notes that began with a bare word. People who set courses read it as unfinished. The user asked
for a professional look and, after the editor, the same look for freemapper and freemapper-courseplan.

## Decision

- Direction "Olympic signage" (wayfinding of Munich 1972): flat colour zones, one control-flag orange for selection and
  the one main action (ink text on it, white would be too faint), yellow for warnings, a silver table under the sheet, one grotesk, and one family of pictograms.
- Pictograms are SVG files in `web/icons/`, 24 px grid, 45 and 90 degree strokes, drawn as a tile with the symbol
  cut out. CSS masks them with the token colour, so one file serves light and dark. Tree rows take their symbol
  from the row's `data-key` prefix (source, layout, element, mask, assignment), notes from their severity. No
  JavaScript builds them, and the CSP stays as it is.
- The token names of core ADR 0030 stay. `app.css` sets new values for them and adds app tokens (`--surface`,
  `--head`, `--tile-*`). Until freemapper-core ships a new `suite.css`, print overrides; the values then move to
  core by a new tag, and freemapper and courseplan take them with it. Core's owner is asked before that.
- The sheet and the map stay light in both schemes, and the chrome never uses purple, so the course overprint is the
  only purple on screen. The accent is the orange of the control flag; it was azure first, and the user asked for
  the flag's orange. Marks drawn on the sheet (pick rectangle, mask drawing) stay blue (`--pick`), because orange
  would vanish on the map's orange and yellow areas.
- The page fits the sheet again when the room for it changes (`ResizeObserver`), so notes appearing do not cut
  the sheet off.
- Element ids, `data-text` keys and the Fluent texts do not change; `tests/e2e` keeps working unchanged.

## Consequences

- The editor looks different from the other two suite pages until core carries the new values.
- About 3 KiB of icons and the new CSS stay far below the 300 KiB budget of core ADR 0030.
- Cost if wrong: the look lives in `app.css` and `icons/`; going back means restoring those two.

Source: Impeccable direction round 2026-12-14 (`PRODUCT.md`, `.impeccable/surfaces/`).
