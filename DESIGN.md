---
name: freemapper-print editor
description: A wayfinding system for one print sheet, in flat enamel-sign colour with one family of pictograms.
colors:
  ground: "#f2f5f8"
  surface: "#ffffff"
  ink: "#14202b"
  rule: "#d5dbe1"
  bar: "#e4e9ee"
  azure: "#1f78c1"
  on-azure: "#ffffff"
  silver-table: "#b9c1c9"
  slate-label: "#51606d"
  field-edge: "#7a8896"
  amber-ink: "#9a5b00"
  amber-tile: "#e08a00"
  amber-wash: "#fff1d6"
  amber-wash-text: "#3a2600"
  signal-red: "#b3261e"
  signal-red-tile: "#c8372d"
  info-blue: "#1a62a6"
  night-ground: "#10171e"
  night-surface: "#161f28"
  night-head: "#0a0f14"
  night-ink: "#e8eef3"
  night-rule: "#2a3744"
  night-bar: "#1c2733"
  night-azure: "#5aa9e6"
  night-table: "#222d38"
  night-label: "#9aa8b5"
  night-field-edge: "#6d7e8e"
  night-amber: "#ffb454"
  night-amber-wash: "#3d2f0c"
  night-amber-wash-text: "#ffe7b0"
  night-red: "#ff8a80"
  night-info: "#8ab4ff"
typography:
  body:
    fontFamily: "Helvetica Neue, Helvetica, Arial, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.45
  headline:
    fontFamily: "Helvetica Neue, Helvetica, Arial, system-ui, sans-serif"
    fontSize: "1.35rem"
    fontWeight: 700
  title:
    fontFamily: "Helvetica Neue, Helvetica, Arial, system-ui, sans-serif"
    fontSize: "1rem"
    fontWeight: 700
    letterSpacing: "0.01em"
  label:
    fontFamily: "Helvetica Neue, Helvetica, Arial, system-ui, sans-serif"
    fontSize: "0.9rem"
    fontWeight: 600
  mono:
    fontFamily: "ui-monospace, Menlo, Consolas, monospace"
    fontSize: "0.8rem"
    fontWeight: 500
rounded:
  token: "3px"
  base: "4px"
  menu: "6px"
  dialog: "8px"
spacing:
  xs: "0.25rem"
  sm: "0.5rem"
  md: "0.75rem"
  lg: "1rem"
components:
  button-primary:
    backgroundColor: "{colors.azure}"
    textColor: "{colors.on-azure}"
    rounded: "{rounded.base}"
    padding: "0.35rem 0.85rem"
  button-default:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.base}"
    padding: "0.35rem 0.85rem"
  button-default-hover:
    backgroundColor: "{colors.bar}"
  input:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.base}"
    padding: "0.3rem 0.5rem"
  title-bar:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.on-azure}"
    height: "2.5rem"
  tree-item-selected:
    backgroundColor: "{colors.azure}"
    textColor: "{colors.on-azure}"
    rounded: "{rounded.base}"
    padding: "0.3rem 0.5rem"
  dialog:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.dialog}"
    padding: "1.1rem 1.25rem"
  status-line:
    backgroundColor: "{colors.bar}"
    textColor: "{colors.ink}"
---

# Design System: freemapper-print editor

Scope: `crates/freemapper-print-cli/src/editor/web/` (`app.css`, `index.html`, `app.js`, `icons/*.svg`). `app.css` sets new values for the suite frame's token names (`suite.css` in freemapper-core) and adds app tokens. The token values and the app tokens are meant to move into freemapper-core's `suite.css` later, so the names stay stable and only values change by core tag (see PRODUCT.md). Frontmatter names are descriptive slugs; the CSS names behind them are `--bg` (ground), `--surface`, `--fg` (ink), `--line` (rule), `--bar`, `--accent` and `--sel` (azure), `--map-bg` (silver-table), `--pool` (slate-label), `--field` (field-edge), `--head`, `--warn-*`, `--sev-*`, `--tile-*`. The night-* colours are the values the same CSS names take under `prefers-color-scheme: dark`.

## Overview

**Creative North Star: "The Wayfinding Board"**

The editor reads as a signage system for one sheet of paper. Cool near-white ground, an ink blue-black title bar and text, one azure for selection and the single primary action, amber and red kept for severity, and a silver table on which the sheet lies. Zones are flat colour; separation comes from ruled lines and tonal steps. The tree and the notes carry one family of rounded-square pictograms (source, layout, element, mask, assignment; warning, info, error), each a single-colour cut-out glyph on a 24 px grid with 90 degree and rounded-corner geometry, drawn after the 1972 Munich Olympic signs.

The type is one Helvetica-style grotesk from the system stack. There is no display face and no second family except a monospace for tokens and paths. The chrome never uses purple or the map's inks: the course overprint on the sheet is the only purple on screen.

The sheet and the map stay light in both colour schemes. The sheet is a white SVG on the silver table (`#b9c1c9`, `#222d38` in the dark scheme), because the preview is the print and must not be tinted by the chrome.

**Key Characteristics:**
- Flat enamel colour zones, no gradients, one soft shadow only on the sheet and on floating layers.
- One pictogram family, tinted by role, masked from SVG so one file serves light and dark.
- 2 px azure rules under group heads and dialog titles act as the sign's header band.
- Light and dark both shipped; the sheet stays light.
- Tokens built for later transfer into freemapper-core's `suite.css`.

## Colors

A cool grey-blue ground with ink text, one azure, amber and red held for status.

### Primary
- **Enamel Azure** (#1f78c1; dark #5aa9e6): selection, the tree's selected row, the primary button, group-head rules, dialog title rules, focus and draw marks on the sheet. The only accent.

### Neutral
- **Cool Ground** (#f2f5f8; dark #10171e): page background and sheet pane.
- **Panel White** (#ffffff; dark #161f28): panes, inputs, dialogs, menus.
- **Sign Ink** (#14202b; dark #e8eef3): text, button outlines, and the title bar fill (dark scheme title bar #0a0f14).
- **Hairline Grey** (#d5dbe1; dark #2a3744): pane borders and dividers.
- **Bar Grey** (#e4e9ee; dark #1c2733): status line, hover fill, token chips.
- **Slate Label** (#51606d; dark #9aa8b5): labels, `dt` terms, secondary text.
- **Field Edge** (#7a8896; dark #6d7e8e): input borders at rest.
- **Silver Table** (#b9c1c9; dark #222d38): the stage behind the sheet.

### Status
- **Amber** (ink #9a5b00, tile #e08a00, wash #fff1d6 with text #3a2600; dark #ffc266/#ffb454): warnings and the banner rule.
- **Signal Red** (text #b3261e, tile #c8372d; dark #ff8a80): errors.
- **Info Blue** (#1a62a6; dark #8ab4ff): hint text; the info tile uses azure.

### Named Rules
**The One Azure Rule.** Azure marks selection and the one primary action per view. Nothing else is azure-filled.

**The Sheet Purple Rule.** Purple belongs to the course overprint in the preview. No chrome token is purple, magenta or any of the map's inks.

**The Light Sheet Rule.** The sheet (`#fff` SVG) and the map render light in both schemes; dark mode changes the frame, never the print preview.

## Typography

**Body, Title and Label Font:** Helvetica Neue, Helvetica, Arial, system-ui, sans-serif. Neutral, signage-like, always the system's own face (the CSP forbids external fonts). **Mono:** ui-monospace, Menlo, Consolas, only for key tokens and the folder path in the picker.

### Hierarchy
- **Headline** (700, 1.35rem): start page title with a 2 px azure rule.
- **Title** (700, 1rem, 0.01em tracking): pane headings; dialog titles 1.1rem; tree group heads 0.95rem; product name in the title bar 700 with 0.04em tracking.
- **Label** (600, 0.9rem to 1rem): form labels, props `dt` and `h3` in Slate Label, buttons at 600.
- **Body** (400, 14px, line-height 1.45): rows, notes, values; values use tabular numerals.
- **Mono** (500, 0.8rem): `.token` chips.

## Layout

Three-column grid under a 40 px title bar and above a status line: tree 15rem, sheet 1fr, properties 17rem. The sheet pane stacks a toolbar, the silver stage and a notes pane (max 30% of height, scrolling). Below 60rem the properties pane is hidden and the tree narrows to 13rem. Rhythm is 0.25rem steps: 0.5rem to 0.75rem pane padding, 0.6rem to 0.65rem between form rows, 1rem between sections. The properties list is a two-column grid (`max-content 1fr`, gap 0.4rem 0.9rem). The start view is a single column capped at 48rem.

## Elevation & Depth

Flat, with tonal steps (Cool Ground, Panel White, Bar Grey) and 1 px hairlines. Shadows only lift things that float above or lie on the stage.

**Shadow Vocabulary**
- Sheet on the table: `0 2px 12px rgba(0,0,0,0.28)`.
- Menu drop-down: `0 6px 20px rgba(0,0,0,0.28)`.
- Dialog: `0 16px 48px rgba(0,0,0,0.4)` over a `rgba(10,15,20,0.55)` backdrop.

**The Flat Zone Rule.** Panes, rows and buttons carry no shadow. A selected row is flat azure, not raised.

## Shapes

Small, quiet radii: 4px on buttons, inputs, rows and picker lists; 3px on token chips; 6px on menu drop-downs; 8px on dialogs. Pictograms are rounded squares (3 units radius on the 24 grid) with cut-out glyphs. Buttons use a 1.5px ink outline; inputs a 1.5px Field Edge outline that turns ink on hover and azure on focus. The tree and notes are rules and rows, not cards.

## Components

### Buttons
Outlined in ink (1.5px, 600 weight), transparent fill, Bar Grey on hover. The primary button is solid azure with white text (dark scheme: azure `#5aa9e6` with ink text), brightens 8% on hover; one per view (Export in the toolbar, the confirming button in each dialog). Disabled buttons lose the pointer cursor.

### Inputs and selects
White fields with a 1.5px Field Edge border, 0.3rem 0.5rem padding. Selects are custom: `appearance: none` with a chevron image from `icons/chevron.svg` (`chevron-light.svg` in the dark scheme) at the right edge. Checkboxes and radios take azure through `accent-color`; a checkbox row is reversed so the box leads.

### Title bar and menus
Ink bar, 2.5rem high, product name set by `::before`, summaries lighten with a 14% white wash on hover or open. Menu lists are white panels with a 6px radius.

### Tree (signature)
Group heads carry a chevron (masked, rotates -90 degrees when collapsed, 0.15s ease-out) and a 2 px azure bottom rule. Each row begins with a 1.35rem pictogram per kind (`source`, `layout`, `element`, `mask`, `assign`), tinted by `--tile-*`. The selected row is solid azure with the glyph turned white. Focus shows a 3px azure outline with 1px offset.

### Notes and banners
Each note starts with a severity pictogram (`warning`, `info`, `error`) in `--tile-warning`, `--tile-info`, `--tile-error`, with the severity word in 700 weight in the matching ink. Banners and start messages sit on the amber wash; the banner carries a 2 px amber bottom rule.

### Sheet stage
White SVG sheet, crosshair cursor, centered on the silver table. Drawing marks, pick rectangles and selection use azure; the course overprint multiplies with the map via `mix-blend-mode: multiply`.

### Dialogs and status line
Dialogs are white, 8px radius, with a 2 px azure rule under the title and right-aligned buttons. The status line is Bar Grey with a top hairline; field names in Slate Label, values in tabular numerals.

## Do's and Don'ts

### Do:
- **Do** use azure `#1f78c1` (dark `#5aa9e6`) for selection and the single primary action, and nothing else.
- **Do** give every tree row kind and every severity its pictogram, drawn on the 24 px grid as a single-path cut-out in a rounded square, and tint it through `--tile-*` with `mask`.
- **Do** keep the sheet and map light (`#fff` SVG on the silver table) in the dark scheme.
- **Do** change colour through the suite token names (`--bg`, `--fg`, `--line`, `--bar`, `--accent`, `--sel`, `--map-bg`, `--pool`, `--warn-*`, `--sev-*`) first, so values can later move to freemapper-core.
- **Do** rule group heads and dialog titles with 2 px azure.

### Don't:
- **Don't** use purple, magenta or any map ink in the chrome; the overprint owns purple.
- **Don't** add shadows to panes, rows or buttons; shadows are for the sheet, menus and dialogs only.
- **Don't** use a second type family, a display face or text-only status markers where a pictogram exists.
- **Don't** add inline styles, inline scripts, external fonts or images (strict CSP).
- **Don't** rename ids or `data-text` keys; tests and Fluent texts depend on them.

## Not canonized

Defects and drift the build carries, left out of the rules above: all five tile kinds share one azure (`--tile-source`..`--tile-assign` are identical, so kind is carried by glyph only); warning tile amber `#e08a00` differs from warning text amber `#9a5b00`; `#fff` sheet background, the chevron fill `#14202b` and the shadow colours are literals rather than tokens; the direction contract named a 22 px pictogram grid, the build uses 24.
