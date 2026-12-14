---
version: 1
slug: "apper-print-cli-src-editor-web-index-html-52e0e381"
primary_target: "crates/freemapper-print-cli/src/editor/web/index.html"
related_targets: []
---

# Surface brief: freemapper-print editor (editor/web)

Mode: Operate. Audience: course setters at a desktop. Job: check and adjust the print sheet, then export. Scope: whole editor
page plus start page and dialogs; tokens built to move into freemapper-core suite.css later (names stay, values change by core tag).
Constraints: CSP (no inline style/script, no network), 300 KiB per program, Fluent texts DE/EN, stable ids and data-text keys,
light and dark via prefers-color-scheme, the sheet and map stay light in both schemes.

## Direction contract

THESIS: The editor is a wayfinding system for one sheet. It refuses the grey tool-window default (system selects, triangle menus,
text-only tree) and owns one family of drawn symbols plus flat colour zones, as on the 1972 Munich Olympic signs.

OWN-WORLD: Flat enamel-sign colour: cool near-white ground (#f2f5f8), ink blue-black (#14202b), one azure (#1f78c1) for selection and
the single primary action, amber for warnings, silver (#b9c1c9) as the table the sheet lies on. Dark: #10171e ground, azure lifted to
#5aa9e6. Chrome never uses purple or the map's inks. One Helvetica-like grotesk (system stack), tight rem scale. Rounded-square
pictogram tiles on a 22 px grid with 45/90 degree strokes: one symbol per element kind (source, layout, element, mask, assignment)
and per severity (warning, info, error). Group heads carry a 2 px azure rule.

STORY: The person opens the editor, sees the whole sheet fitted to the window, recognises every tree row by its symbol, reads notes by
severity at a glance, drags or edits, sees the change at once, and exports with the primary button.

FIRST VIEWPORT: 40 px ink title bar with product name and menus; left tree 270 px with symbol rows and ruled group heads; centre:
toolbar (course, layout, Check, Export primary), the sheet fitted whole to the silver stage, ranked notes below; right properties 300 px
as label/value rows; 32 px status line. Primary action: Export, top right of the toolbar.

FORM: Olympic signage (assigned), seed:2ad5618d31a2f434, ordered-list position 7. Raise: one hue reserved for the sheet (purple).

FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
