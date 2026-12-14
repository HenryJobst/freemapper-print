# 0090. The editor gets its own look: pictograms and flat colour

Date: 2026-12-14
Status: Accepted, supplements [0059](0059-editor-follows-the-suite-pages.md)

## Context

The editor looked like the suite's neutral frame with browser defaults on top: grey bars, plain select lists,
text-only tree rows, notes that began with a bare word. Course setters found it unfinished. The user asked for a
professional look, first for the editor and then for freemapper and freemapper-courseplan.

## Decision

- Direction "Olympic signage" (wayfinding of Munich 1972): flat colour zones, one control-flag orange for the selection and
  the one main action (ink text on it, because white is too faint), yellow for warnings, a silver table under the
  sheet, one grotesk and one family of pictograms.
- Pictograms are SVG files in `web/icons/`, 24 px grid, 45 and 90 degree strokes, drawn as a tile with the symbol
  cut out. CSS masks them with the token colour, so one file serves light and dark. Tree rows take their symbol
  from the row's `data-key` prefix (source, layout, element, mask, assignment), notes from their severity. An
  element row takes it from the element kind instead: `app.js` sets `data-kind` on the row after the tree is
  built, because the tree component (core) knows only keys and labels. Title block, logo, scale check bar, the
  credit, copyright and footer lines and the control descriptions each have a pictogram; a plain text element
  keeps the "T". No JavaScript draws a pictogram, and the CSP stays as it is.
- The token names of core ADR 0030 stay. `app.css` sets new values for them and adds app tokens (`--surface`,
  `--head`, `--tile-*`). For now print overrides the values. Moving them into core's `suite.css` would give
  freemapper and courseplan the same look; that needs core's owner and is not decided.
- The sheet and the map stay light in both schemes, and the chrome never uses purple, so the course overprint is the
  only purple on screen. The accent was azure first; the user asked for the orange of the control flag. Marks drawn on
  the sheet (pick rectangle, mask drawing) stay blue (`--pick`), because orange disappears on the map's orange and
  yellow areas.
- The page fits the sheet again when the room for it changes (`ResizeObserver`), so the sheet is no longer cut off
  when notes appear.
- Element ids, `data-text` keys and the Fluent texts do not change; `tests/e2e` keeps working unchanged.

## Consequences

- The editor looks different from the other two suite pages until core carries the new values.
- The icons and the new CSS add a few KiB, far below the 300 KiB budget of core ADR 0030.
- The look lives in `app.css` and `icons/`; going back means restoring those two.

Source: Impeccable direction round 2026-12-14 (`PRODUCT.md`, `.impeccable/surfaces/`).
