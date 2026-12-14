# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users
Course setters and event organisers for orienteering, working alone at a desktop (Mac, Windows, Linux) with mouse,
keyboard and a large screen. They have a finished map (`.omap`/`.ocd`) and courses from Purple Pen, and prepare the
printed sheets for one event: title block, logos, scale check bar, mask variants (window and corridor orienteering),
a course per layout. The editor is a local tool they open a few times per event, not daily. (Confirmed: desktop use
by course setters and organisers.)

## Product Purpose
`freemapper-print edit` is the browser editor of freemapper-print. It shows the sheet exactly as the PDF will show it
(1 mm on paper is the exact map distance at the print scale) and lets the person drag elements, draw masks, correct
control numbers and adjust layouts. Every change goes straight into `freemapper-print.toml`, the same file the CLI and
MCP write. Success: the person sees before printing that the sheet is right and exports with confidence.

## Positioning
The preview is the output: the editor shows the renderer's own result, not a second rendering. A tool that only draws
maps or only plans courses has no tie to the exact print scale.

## Operating Context
A local page on 127.0.0.1 with an access token, served by the program itself and opened in the system browser. Started
from the CLI or by double click (a start page picks the project). Writes are immediate, undo and redo use snapshots,
there is no Save button. German and English through Fluent texts (`editor-*`, `GET api/texts`). Part of the
freemapper suite (freemapper, freemapper-courseplan, freemapper-print), which shares frame and token rules (ADR 0059,
core ADR 0030).

## Capabilities and Constraints
- Three columns: project tree left, sheet preview centre (with notes below), properties right; menu bar, status line, dialogs.
- Actions: drag elements, draw window and corridor masks, move control numbers, zoom, check, export (sheet, all, single file).
- The CSP is strict: no inline styles, no inline scripts, no external resources; fonts and images must come from the program itself.
- Existing element ids and `data-text` keys are used by `tests/e2e` and the Fluent texts and stay stable.
- The suite base (`suite/suite.css`) comes from freemapper-core. Decision: the redesign starts in print and is carried over to all suite programs afterwards; ask the core owner before changing core.

## Brand Commitments
Name freemapper-print, suite name freemapper (https://freemapper.de/). Every output names freemapper-print and its GitHub
link. User-facing text goes through the `unslop` and `humanizer` skills. The other suite programs still carry the
current look.

## Evidence on Hand
Editor screenshots in `docs/manual/img/` (`editor-window-mask.webp`, `editor-element.webp`), example projects under
`examples/`, brainstorm mockups in `.superpowers/brainstorm/`. No user quotes, no measurements; none to invent.

## Product Principles
1. The sheet is the centre; everything else steps back.
2. What the preview shows is what lands on paper; the interface never blurs that.
3. Changes are immediate, visible and reversible.
4. Check notes are decision aids and sit where they act.
5. One look for the whole suite, without one program overriding another.

## Accessibility & Inclusion
Keyboard operation (the sheet takes focus), visible focus rings, ARIA live regions for notes and status, German and
English interface, contrast at least WCAG AA. (Inferred from the existing code; no formal standard confirmed.)
