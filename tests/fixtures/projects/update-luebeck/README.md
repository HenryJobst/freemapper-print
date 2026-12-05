# update-luebeck

A project file for the tests of `init --update` and the MCP tool `update_project`.

- Source: `freemapper-print.toml` is the file `freemapper-print init --kind sprint` writes for
  `../../maps/luebeck.omap` and `../../../../crates/freemapper-print/tests/fixtures/courses/luebeck-sheets.ppen`
  (commit e1baa77, 2026-12-05), with the layout `a4-5000` and the assignment of "Lang" removed and both source
  paths set to files in the project's own folder. An update therefore has one layout and one assignment to add.
- The tests copy the map and the course file next to it; neither is stored here. Map data and its attribution:
  see `../../maps/README.md`.
- Licence: the project file is part of freemapper-print, AGPL-3.0-or-later like the repository. It holds no private
  data.
