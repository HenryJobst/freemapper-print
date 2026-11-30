# 0082. Browser tests of the editor

Date: 2026-11-30
Status: Accepted

## Context
The editor page is plain JavaScript (ADR 0059). The Rust tests read the page as text and talk to the server over
HTTP, but no test ran the page in a browser: a drag, an arrow key, the snap to 0.5 mm, the page-edge stop on the
screen and the forms of the description placement (ADR 0081) were only tried by hand. freemapper-courseplan has
browser tests of its editor since its ADR 0105, and the person asked for the same setup here, with the same tool
and the same pin.

## Decision
- `tests/e2e/` holds `package.json`, `package-lock.json` and the test files (`*.test.mjs`). Node's own runner
  (`node:test`) runs them; there is no other test framework.
- The only dependency is `playwright-core`, pinned exactly to 1.65.1 (published 2026-11-13). The lock file is
  made with `npm install --before=2026-11-16 --ignore-scripts`, so the package is at least two weeks old (ADR
  0006), and `npm ci --ignore-scripts` installs it. `tests/e2e/node_modules/` is not committed.
- `playwright-core` downloads no browser. The tests start the Chrome named by `CHROME`; without it the script
  tries `/Applications/Google Chrome.app` on macOS, then `google-chrome`, `chromium` and `chromium-browser`.
- `scripts/e2e.sh` is the way in. It checks for Node 22.12 or newer, npm and Chrome and stops with a sentence if
  one is missing. It runs `npm ci` when `node_modules` is missing and builds the debug binary. Then it copies the
  example `tests/fixtures/examples/luebeck-competition-courses` into a temporary folder and starts
  `freemapper-print --lang en edit <copy> --no-browser --port 0`. It reads the address from the line the editor
  prints and runs `node --test`, with the address, the project file, the example folder, the editor's process
  and its output passed in environment variables. A trap ends the editor and deletes the folder.
- The tests share that one editor. Each test writes the example's project file back and opens a new browser
  context. The server's undo history outlives a test, so the undo test compares the file after each of its own
  steps and does not count the steps left. The test of Done runs last because it ends the editor.
- The tests use the mouse and the keyboard through Playwright and wait with locators. They do not poll with
  `waitForFunction`, which stops polling in a tab in the background. A test waits for the line in the status
  bar that ends a change ("Changed.", "Undone.", "The sheet is drawn."), after clearing that line first.
- They cover the description box on a course sheet: select it with a click, drag it (the course's row gets a
  fixed `at` at the nearest page corner, the layout stays as it was), arrow keys with 0.5 mm and Shift with 5 mm,
  the same steps for a layout element and a shared element on a layout sheet, the stop at the page edge, undo
  and redo back to the same bytes, the form (Place automatically, fallback, cell size, Apply, Back to automatic,
  a refused value), the refusal to drag on a layout that is not the course's own, and Done. Every test checks the
  project file on disk and what the page shows.
- They are not part of `cargo test`, because they need Node and a Chrome besides the Rust toolchain. They are not
  part of CI for now; adding them there is a later decision. `scripts/check.sh` does not run them.
- freemapper-courseplan uses the same layout, tool, pin and runner. Shared helpers move to freemapper-core only
  when both projects need the same code.

## Consequences
- A change to the editor page or to the line `edit` prints with the address shows up here before a person finds
  it. Run `scripts/e2e.sh` before a release that changes the editor.
- Cost if wrong: an npm package in the repository, pinned and outside the Rust build, and tests nobody runs
  until CI does.
