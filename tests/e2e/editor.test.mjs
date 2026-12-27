// SPDX-License-Identifier: AGPL-3.0-or-later

// The editor in a real browser: mouse and keyboard in Chrome against a running `freemapper-print edit` (ADR 0082).
// Run with scripts/e2e.sh, which starts the editor on a copy of the Lübeck courses example and names:
//   E2E_URL         the address the editor printed (http://127.0.0.1:<port>/<random part>/)
//   E2E_PROJECT     the project file the editor writes
//   E2E_FIXTURE     the folder of the example, whose project file every test starts from
//   E2E_BIN         the freemapper-print program, which the tests about parts start on a project of their own
//   E2E_EDITOR_PID  the editor's process, which the last test ends with Done
//   E2E_EDITOR_LOG  what the editor printed
//   CHROME          Chrome or Chromium (playwright-core brings no browser)
// Every test puts the example's project file back and opens a new browser context. The tests share one editor, so
// the last one, which clicks Done, ends it.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test, { after, beforeEach } from "node:test";
import { chromium } from "playwright-core";

const env = (name) => process.env[name] ?? "";
// The editor under test: the shared one, or that of `withParts` while it runs.
let URL_ = env("E2E_URL");
let PROJECT = env("E2E_PROJECT");
const FIXTURE = env("E2E_FIXTURE");
const CHROME = env("CHROME");
const BIN = env("E2E_BIN");
const PID = Number(env("E2E_EDITOR_PID"));
const LOG = env("E2E_EDITOR_LOG");
const missing = ["E2E_URL", "E2E_PROJECT", "E2E_FIXTURE", "E2E_BIN", "CHROME"].filter((name) => !env(name));
const skip = missing.length ? `run scripts/e2e.sh (missing ${missing.join(", ")})` : false;

let ORIGINAL = skip ? "" : fs.readFileSync(path.join(FIXTURE, "freemapper-print.toml"), "utf8");
const TIMEOUT = 60000;
let browser;

// Not in `before`: Node runs that even when a name filter leaves out every test of the file, but then never runs
// `after`, and the open browser keeps the run from ending.
beforeEach(async () => {
  if (!skip) browser ??= await chromium.launch({ executablePath: CHROME, headless: true });
});

after(async () => {
  await browser?.close();
});

const projectText = () => fs.readFileSync(PROJECT, "utf8");
const projectBytes = () => fs.readFileSync(PROJECT);

/** Puts the example's project file back, opens the editor in a new context and waits for the first sheet. */
async function open() {
  fs.writeFileSync(PROJECT, ORIGINAL);
  const context = await browser.newContext({ viewport: { width: 1400, height: 900 } });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  await page.goto(URL_, { waitUntil: "domcontentloaded" });
  await said(page, "The sheet is drawn.");
  await page.locator("#sheet svg").waitFor();
  return { page, context, errors };
}

/** Waits until the status bar says exactly `text`. */
const said = (page, text) =>
  page.locator("#status-message").filter({ hasText: new RegExp(`^${text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}$`) }).waitFor({ timeout: TIMEOUT });

/**
 * Runs `action` and waits for the status line `text` it leads to. The line is emptied first, so a second change
 * that ends with the same words is not mistaken for the first.
 */
async function step(page, text, action) {
  await page.evaluate(() => {
    document.getElementById("status-message").textContent = "";
  });
  await action();
  await said(page, text);
}

/** What the course select shows: the name of the sheet, empty for none. */
const shownCourse = (page) => page.locator("#course-select").evaluate((s) => (s.value ? s.selectedOptions[0].textContent : ""));

/** Shows `course` (empty: none) on `layout` through the two selects above the sheet. */
async function show(page, course, layout) {
  if ((await shownCourse(page)) !== course) {
    await step(page, "The sheet is drawn.", () => page.selectOption("#course-select", course ? { label: course } : ""));
  }
  if (layout && (await page.locator("#layout-select").inputValue()) !== layout) {
    await step(page, "The sheet is drawn.", () => page.selectOption("#layout-select", layout));
  }
  assert.equal(await shownCourse(page), course);
  if (layout) assert.equal(await page.locator("#layout-select").inputValue(), layout);
}

/** The preview of a sheet as the server gives it to the page. */
async function preview(query) {
  const answer = await fetch(new URL(`api/preview?${new URLSearchParams(query)}`, URL_));
  assert.equal(answer.status, 200);
  return answer.json();
}

/** The screen position (CSS px) of the page point `[x, y]` (mm) of the sheet. */
const toScreen = (page, at) =>
  page.evaluate(([x, y]) => {
    const m = document.querySelector("#sheet svg").getScreenCTM();
    return { x: m.a * x + m.c * y + m.e, y: m.b * x + m.d * y + m.f };
  }, at);

/** The outline of the selected element on the sheet, [x0, y0, x1, y1] in page mm. */
async function outline(page) {
  const box = page.locator("#sheet svg .pick-rect");
  await box.waitFor();
  const [x, y, w, h] = await Promise.all(["x", "y", "width", "height"].map((a) => box.getAttribute(a)));
  return [Number(x), Number(y), Number(x) + Number(w), Number(y) + Number(h)];
}

const centre = ([x0, y0, x1, y1]) => [(x0 + x1) / 2, (y0 + y1) / 2];

/** Clicks the page point `at` (mm) with the mouse. */
async function click(page, at) {
  const p = await toScreen(page, at);
  await page.mouse.click(Math.round(p.x), Math.round(p.y));
}

/** Drags with the mouse from the page point `from` by `by` (mm), in small steps. */
async function drag(page, from, by) {
  const a = await toScreen(page, from);
  const b = await toScreen(page, [from[0] + by[0], from[1] + by[1]]);
  await page.mouse.move(Math.round(a.x), Math.round(a.y));
  await page.mouse.down();
  await page.mouse.move(Math.round(b.x), Math.round(b.y), { steps: 12 });
  await page.mouse.up();
}

/** Selects the description box of the course on screen with a click on it; returns its rectangle. */
async function selectDescription(page, course, part, code) {
  const key = { course, ...(part && { part }), ...(code && { code }) };
  const description = (await preview({ ...key, layout: await page.locator("#layout-select").inputValue() })).description;
  assert.ok(description?.rect_mm, `course ${course} has a description box`);
  await click(page, centre(description.rect_mm));
  await page.locator("#props h3").filter({ hasText: `Control description of ${part ? `part ${part} of ` : ""}course ${course}` }).waitFor({ timeout: TIMEOUT });
  const shown = await outline(page);
  assertClose(shown, description.rect_mm, "the outline is the box");
  return shown;
}

function assertClose(actual, expected, message, tolerance = 2e-3) {
  assert.equal(actual.length, expected.length, message);
  actual.forEach((value, i) => assert.ok(Math.abs(value - expected[i]) <= tolerance, `${message}: ${actual} != ${expected}`));
}

/** The anchor the editor writes for a box moved to `r` on a page `[w, h]`: the nearest page corner (as `page_anchor`). */
function pageAnchor([x0, y0, x1, y1], [w, h]) {
  const left = (x0 + x1) / 2 < w / 2;
  const top = (y0 + y1) / 2 < h / 2;
  const round = (v) => Math.round(v * 1000) / 1000;
  return {
    to: "page",
    corner: `${top ? "top" : "bottom"}_${left ? "left" : "right"}`,
    offset_mm: [round(left ? x0 : w - x1), round(top ? y0 : h - y1)],
  };
}

/** The `[[description_placements]]` rows of the project file, read with a few patterns (no TOML parser here). */
function placements(text) {
  return text
    .split(/^\[\[description_placements\]\][ \t]*$/m)
    .slice(1)
    .map((part) => {
      // The row ends at the next table header that is not its own `at` sub-table.
      const body = part.split(/^\[(?!description_placements\.at\])/m)[0];
      const string = (key) => body.match(new RegExp(`^\\s*${key}\\s*=\\s*"([^"]*)"`, "m"))?.[1];
      const number = (key) => {
        const found = body.match(new RegExp(`^\\s*${key}\\s*=\\s*([-0-9.]+)`, "m"));
        return found ? Number(found[1]) : undefined;
      };
      const offset = body.match(/offset_mm\s*=\s*\[\s*([-0-9.]+)\s*,\s*([-0-9.]+)\s*\]/);
      const row = { course: string("course"), part: number("part"), fallback: string("fallback"), cell_mm: number("cell_mm") };
      row.at = string("at") ?? (offset ? { to: body.match(/\bto\s*=\s*"([^"]*)"/)[1], corner: body.match(/\bcorner\s*=\s*"([^"]*)"/)[1], offset_mm: offset.slice(1, 3).map(Number) } : undefined);
      return row;
    });
}

/** The anchor offset of the element `id` in the `n`-th block that defines it (layout elements come in file order). */
function elementOffset(text, header, id) {
  const block = text
    .split(/^(?=\[)/m)
    .filter((part) => part.startsWith(header))
    .find((part) => new RegExp(`^id = "${id}"$`, "m").test(part));
  assert.ok(block, `the project file has ${header} ${id}`);
  const offset = block.match(/offset_mm\s*=\s*\[\s*([-0-9.]+)\s*,\s*([-0-9.]+)\s*\]/);
  return offset.slice(1, 3).map(Number);
}

/** The project file without its description rows: what must stay as the example has it. */
const withoutPlacements = (text) => text.split(/^\[\[description_placements\]\]/m)[0].trimEnd();

function assertFixedRow(text, course, rect, pageMm) {
  const rows = placements(text);
  assert.equal(rows.length, 1, "one row for the one course that moved");
  assert.equal(rows[0].course, course);
  const want = pageAnchor(rect, pageMm);
  assert.equal(rows[0].at.to, want.to);
  assert.equal(rows[0].at.corner, want.corner);
  assertClose(rows[0].at.offset_mm, want.offset_mm, "the offset in the file is the box on screen");
}

const isSnapped = (value) => Math.abs(value * 2 - Math.round(value * 2)) < 1e-6;

/**
 * Opens the editor, runs `body` and closes the context. No page error may occur; `refused` names the status of an
 * answer the test expects, whose console line the browser writes as an error.
 */
async function withEditor(body, refused = null) {
  const session = await open();
  try {
    await body(session.page);
    const errors = session.errors.filter((e) => !(refused && e.includes(`status of ${refused}`)));
    assert.deepEqual(errors, [], "no error on the page");
  } finally {
    await session.context.close();
  }
}

test("a course sheet: the description box is selected with a click", { skip, timeout: 120000 }, () =>
  withEditor(async (page) => {
    assert.equal(await shownCourse(page), "A", "the editor opens on the first course");
    await show(page, "B", "a4-4000");
    assert.equal(await page.locator("#status-page").textContent(), "297 × 210 mm");
    await selectDescription(page, "B");
    const form = page.locator("#props");
    await form.getByText("Where the layout's element puts it").waitFor();
    assert.equal(projectText(), ORIGINAL, "selecting writes nothing");
  }));

test("dragging the box writes a fixed row for the course and leaves the layout alone", { skip, timeout: 120000 }, () =>
  withEditor(async (page) => {
    const before = await selectDescription(page, "A");
    await step(page, "Changed.", () => drag(page, centre(before), [-20, 10]));
    const after = await outline(page);
    const dx = after[0] - before[0];
    const dy = after[1] - before[1];
    assert.ok(isSnapped(dx) && isSnapped(dy), `a drag snaps to 0.5 mm: ${dx}, ${dy}`);
    assert.ok(Math.abs(dx + 20) <= 0.6 && Math.abs(dy - 10) <= 0.6, `the box went where the mouse went: ${dx}, ${dy}`);
    assertClose([after[2] - after[0], after[3] - after[1]], [before[2] - before[0], before[3] - before[1]], "the box keeps its size");
    const text = projectText();
    assertFixedRow(text, "A", after, [297, 210]);
    assert.equal(withoutPlacements(text), ORIGINAL.trimEnd(), "the layout's element and everything else stay as they were");
    await page.locator("#props dd", { hasText: /^Fixed$/ }).waitFor();
    assertClose((await preview({ course: "A" })).description.rect_mm, after, "the server draws the box where the page shows it");
    assert.equal((await preview({ course: "B" })).description.row, null, "course B keeps no row");
  }));

test("arrow keys move 0.5 mm, Shift+arrow 5 mm, on a course sheet and on a layout sheet", { skip, timeout: 120000 }, () =>
  withEditor(async (page) => {
    // The course's description box: each key writes the row again at the shifted spot.
    const start = await selectDescription(page, "A");
    let expected = [...start];
    const keys = [
      ["ArrowLeft", [-0.5, 0]],
      ["ArrowLeft", [-0.5, 0]],
      ["Shift+ArrowDown", [0, 5]],
      ["ArrowUp", [0, -0.5]],
      ["Shift+ArrowLeft", [-5, 0]],
    ];
    for (const [key, [dx, dy]] of keys) {
      await step(page, "Changed.", () => page.keyboard.press(key));
      expected = [expected[0] + dx, expected[1] + dy, expected[2] + dx, expected[3] + dy];
      const shown = await outline(page);
      assertClose(shown, expected, `after ${key}`);
      assertFixedRow(projectText(), "A", expected, [297, 210]);
    }
    // In total 6 mm left and 4.5 mm down from where the layout's element put it, at 12 mm from the top right.
    assert.deepEqual(placements(projectText())[0].at.offset_mm, [18, 16.5]);

    // A layout sheet: the layout's own description element moves its anchor (map frame, top right).
    await show(page, "", "a4-4000");
    await page.locator('#pane-tree [role=treeitem][data-key="element:descriptions@a4-4000"]').click();
    await page.locator("#props h3").filter({ hasText: "Element descriptions" }).waitFor();
    assert.deepEqual(elementOffset(projectText(), "[[layouts.elements]]", "descriptions"), [2, 2]);
    await page.locator("#sheet").focus();
    await step(page, "Changed.", () => page.keyboard.press("ArrowLeft"));
    assert.deepEqual(elementOffset(projectText(), "[[layouts.elements]]", "descriptions"), [2.5, 2]);
    await step(page, "Changed.", () => page.keyboard.press("Shift+ArrowDown"));
    assert.deepEqual(elementOffset(projectText(), "[[layouts.elements]]", "descriptions"), [2.5, 7]);
    assert.equal(await page.locator("#props label", { hasText: "Distance across (mm)" }).locator("xpath=following-sibling::input").inputValue(), "2.5");

    // A shared element (title, map frame top left): the page asks once, then the same steps apply.
    await page.locator('#pane-tree [role=treeitem][data-key="element:title"]').click();
    await page.locator("#props h3").filter({ hasText: "Element title" }).waitFor();
    await page.locator("#sheet").focus();
    await page.keyboard.press("Shift+ArrowRight");
    await page.locator("#confirm").getByText("title belongs to every layout").waitFor();
    await step(page, "Changed.", () => page.click("#confirm-yes"));
    assert.deepEqual(elementOffset(projectText(), "[[shared]]", "title"), [7, 2]);
    await page.locator("#sheet").focus();
    await step(page, "Changed.", () => page.keyboard.press("ArrowUp"));
    assert.deepEqual(elementOffset(projectText(), "[[shared]]", "title"), [7, 1.5]);
    assert.equal(await page.locator("#confirm").evaluate((d) => d.open), false, "asked only once");
  }));

test("steps of two elements all arrive while the sheet is still being drawn", { skip, timeout: 120000 }, () =>
  withEditor(async (page) => {
    const select = async (id) => {
      await page.locator(`#pane-tree [role=treeitem][data-key="element:${id}"]`).click();
      await page.locator("#props h3").filter({ hasText: `Element ${id}` }).waitFor();
      await page.locator("#sheet").focus();
    };
    // Both elements are shared: the page asks once for each, before the test proper.
    for (const id of ["title", "scale_check_bar"]) {
      await select(id);
      await page.keyboard.press("ArrowRight");
      await page.locator("#confirm").getByText(`${id} belongs to every layout`).waitFor();
      await step(page, "Changed.", () => page.click("#confirm-yes"));
    }
    const offset = (id) => elementOffset(projectText(), "[[shared]]", id);
    assert.deepEqual([offset("title"), offset("scale_check_bar")], [[2.5, 2], [1.5, 2]]);

    // A large map: no drawing ends before the last key is pressed.
    let draw;
    const drawn = new Promise((resolve) => (draw = resolve));
    await page.route("**/api/preview*", async (route) => {
      await drawn;
      await route.continue();
    });
    await select("title");
    for (let i = 0; i < 3; i += 1) await page.keyboard.press("ArrowRight");
    await select("scale_check_bar");
    await page.keyboard.press("ArrowUp");
    await select("title");
    await page.keyboard.press("ArrowDown");
    draw();

    const want = [[4, 2.5], [1.5, 2.5]];
    const end = Date.now() + TIMEOUT;
    const now = () => [offset("title"), offset("scale_check_bar")];
    while (JSON.stringify(now()) !== JSON.stringify(want) && Date.now() < end) await page.waitForTimeout(100);
    assert.deepEqual(now(), want, "no step is lost");
    await page.unrouteAll({ behavior: "wait" });
  }));

test("the box stops at the page edge", { skip, timeout: 120000 }, () =>
  withEditor(async (page) => {
    // The box of course A sits 12 mm from the right and the top edge; the mouse goes 40 mm past both.
    const before = await selectDescription(page, "A");
    await step(page, "Changed.", () => drag(page, centre(before), [40, -40]));
    const after = await outline(page);
    assertClose([after[1], after[2]], [0, 297], "the box touches the top and the right edge");
    assertClose([after[2] - after[0], after[3] - after[1]], [before[2] - before[0], before[3] - before[1]], "the box keeps its size");
    assertFixedRow(projectText(), "A", after, [297, 210]);
    assert.deepEqual(placements(projectText())[0].at, { to: "page", corner: "top_right", offset_mm: [0, 0] });
    // A key past the edge does not move it further.
    await step(page, "Changed.", () => page.keyboard.press("Shift+ArrowRight"));
    assert.deepEqual(placements(projectText())[0].at.offset_mm, [0, 0]);
    assertClose(await outline(page), after, "the box stays at the edge");
  }));

test("undo and redo restore the bytes of the project file", { skip, timeout: 120000 }, () =>
  withEditor(async (page) => {
    const original = projectBytes();
    await selectDescription(page, "A");
    await step(page, "Changed.", () => page.keyboard.press("ArrowRight"));
    const first = projectBytes();
    await step(page, "Changed.", () => page.keyboard.press("Shift+ArrowDown"));
    const second = projectBytes();
    assert.notDeepEqual(first, original);
    assert.notDeepEqual(second, first);

    // Undo from the Edit menu, then with the keyboard; redo both ways.
    await page.locator("summary", { hasText: "Edit" }).click();
    await step(page, "Undone.", () => page.click("#menu-undo"));
    assert.deepEqual(projectBytes(), first);
    await page.locator("#sheet").focus();
    await step(page, "Undone.", () => page.keyboard.press("Control+z"));
    assert.deepEqual(projectBytes(), original);
    await step(page, "Redone.", () => page.keyboard.press("Control+Shift+z"));
    assert.deepEqual(projectBytes(), first);
    await step(page, "Redone.", () => page.keyboard.press("Control+y"));
    assert.deepEqual(projectBytes(), second);
    assert.equal(await page.locator("#menu-redo").isDisabled(), true, "nothing left to redo");
  }));

test("the form: place automatically, fallback, cell size, fixed and back to automatic", { skip, timeout: 120000 }, () =>
  withEditor(async (page) => {
    await show(page, "B", "a4-4000");
    await selectDescription(page, "B");
    const props = page.locator("#props");
    // No row yet: only "Place automatically"; the keys of a row cannot be set.
    assert.equal(await props.getByRole("button", { name: "Place automatically" }).count(), 1);
    assert.equal(await props.getByRole("button", { name: "Back to automatic" }).count(), 0);
    assert.equal(await props.getByLabel("If no spot is free").isDisabled(), true);
    assert.equal(await props.getByLabel("Starting cell size (mm)").isDisabled(), true);
    assert.equal(await props.getByRole("button", { name: "Apply" }).isDisabled(), true);
    await props.getByText("The layout's element places this box.").waitFor();

    await step(page, "Changed.", () => props.getByRole("button", { name: "Place automatically" }).click());
    assert.deepEqual(placements(projectText()), [{ course: "B", part: undefined, at: "auto", fallback: undefined, cell_mm: undefined }]);
    await props.locator("dd", { hasText: /^Automatic/ }).waitFor();
    assert.equal(await props.getByRole("button", { name: "Place automatically" }).count(), 0);
    assert.equal(await props.getByLabel("If no spot is free").isEnabled(), true);

    // Fallback and starting cell size, with Apply.
    await props.getByLabel("If no spot is free").selectOption("back");
    await props.getByLabel("Starting cell size (mm)").fill("5.5");
    await step(page, "Changed.", () => props.getByRole("button", { name: "Apply" }).click());
    assert.deepEqual(placements(projectText()), [{ course: "B", part: undefined, at: "auto", fallback: "back", cell_mm: 5.5 }]);
    assert.equal(await props.getByLabel("If no spot is free").inputValue(), "back");
    assert.equal(await props.getByLabel("Starting cell size (mm)").inputValue(), "5.5");

    // A move makes it fixed; "Back to automatic" keeps fallback and cell size.
    await page.locator("#sheet").focus();
    await step(page, "Changed.", () => page.keyboard.press("ArrowDown"));
    const fixed = placements(projectText())[0];
    assert.equal(typeof fixed.at, "object", "fixed after a move");
    assert.equal(fixed.fallback, "back");
    assert.equal(fixed.cell_mm, 5.5);
    await props.locator("dd", { hasText: /^Fixed$/ }).waitFor();
    await step(page, "Changed.", () => props.getByRole("button", { name: "Back to automatic" }).click());
    assert.deepEqual(placements(projectText()), [{ course: "B", part: undefined, at: "auto", fallback: "back", cell_mm: 5.5 }]);

    // A value out of range is refused by the server and the file stays.
    const before = projectBytes();
    await props.getByLabel("Starting cell size (mm)").fill("3");
    await step(page, "The change was not made.", () => props.getByRole("button", { name: "Apply" }).click());
    assert.deepEqual(projectBytes(), before);
    await page.locator("#banner").filter({ hasText: /\S/ }).waitFor();
  }, 422));

test("on a layout that is not the course's own, the box cannot be dragged", { skip, timeout: 120000 }, () =>
  withEditor(async (page) => {
    await show(page, "A", "a3-3000");
    assert.equal(await page.locator("#status-page").textContent(), "420 × 297 mm");
    const writes = [];
    page.on("request", (request) => request.url().includes("/api/op/") && writes.push(request.url()));
    const before = await selectDescription(page, "A");
    const hint =
      "This sheet shows the course on another layout. To drag its description, choose the course's own layout " +
      "a4-4000. The buttons and fields here still change the course's placement row, which counts on every layout.";
    await page.locator("#props p.hint", { hasText: hint }).waitFor();
    // A drag selects instead of moving: the page asks the server what lies under the pointer and writes nothing.
    const asked = page.waitForResponse((response) => response.url().includes("/api/hit"));
    await drag(page, centre(before), [-20, 10]);
    await asked;
    assertClose(await outline(page), before, "the box did not move");
    // An arrow key says why in the status bar and writes nothing either.
    await step(page, hint, () => page.keyboard.press("ArrowRight"));
    assertClose(await outline(page), before, "the box did not move");
    assert.deepEqual(writes, [], "no change was sent");
    assert.equal(projectText(), ORIGINAL, "the file is unchanged");
  }));

test("one menu is open at a time; a click elsewhere, an entry and Escape close it", { skip, timeout: 120000 }, () =>
  withEditor(async (page) => {
    const menus = page.locator("details.menu");
    const open = () => page.locator("details.menu[open]").count();
    await menus.nth(0).locator("summary").click();
    assert.equal(await open(), 1);
    await menus.nth(3).locator("summary").click();
    assert.equal(await open(), 1, "opening a second menu closes the first");
    assert.equal(await menus.nth(3).evaluate((m) => m.open), true);
    await page.keyboard.press("Escape");
    assert.equal(await open(), 0, "Escape closes the menu");
    await menus.nth(3).locator("summary").click();
    await page.locator("#pane-props").click({ position: { x: 20, y: 200 } });
    assert.equal(await open(), 0, "a click elsewhere closes the menu");
    await menus.nth(3).locator("summary").click();
    await page.locator("#menu-zoom-out").click();
    assert.equal(await open(), 0, "a click on an entry closes the menu");
    assert.equal(projectText(), ORIGINAL, "menus write nothing");
  }));

test("an element row carries its kind, which picks its pictogram", { skip, timeout: 120000 }, () =>
  withEditor(async (page) => {
    const kinds = await page.$$eval('#pane-tree [data-key^="element:"]', (rows) => rows.map((r) => r.dataset.kind));
    assert.ok(kinds.length > 0, "the tree has element rows");
    assert.ok(kinds.every(Boolean), `every element row has a kind: ${kinds}`);
    const glyph = await page.$eval('#pane-tree [data-key^="element:title"]', (r) => getComputedStyle(r).getPropertyValue("--glyph"));
    assert.match(glyph, /kind-title-block\.svg/, "a title block row uses its own pictogram");
  }));

/** The project of the tests about parts: exchanges, a map flip, and a course `Wechsel-2` beside part 2 of `Wechsel`. */
const PARTS = `format = 1
[event]
title = "Staffel"
[sources]
map = "luebeck.omap"
courses = "courses.ppen"
[map]
kind = "sprint"
[[layouts]]
id = "a4"
[[layouts.elements]]
id = "descriptions"
kind = "control_descriptions"
anchor = { to = "map_frame", corner = "top_right", offset_mm = [2.0, 2.0] }
[[masks]]
id = "m"
polygons = [[[[0.0, 0.0], [5.0, 0.0], [5.0, 5.0]]]]
[[assignments]]
course = "Wechsel"
layout = "a4"
mask = "m"
`;
const PARTS_COURSES = new URL("../../crates/freemapper-print/tests/fixtures/courses/luebeck-parts.ppen", import.meta.url);

/** Both variations of `Gabel`, which has forks and an exchange. */
const FORKS = `[[assignments]]
course = "Gabel"
layout = "a4"
variations = ["A", "B"]
`;

/**
 * `withEditor` against an editor of its own on the project `PARTS`: `rows` go behind it, `courses` changes the text of
 * the course file, `refused` is that of `withEditor`.
 */
async function withParts(body, { rows = "", courses = (text) => text, refused = null } = {}) {
  const shared = [URL_, PROJECT, ORIGINAL];
  const project = PARTS + rows;
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "freemapper-print-e2e-parts."));
  fs.copyFileSync(path.join(FIXTURE, "luebeck.omap"), path.join(dir, "luebeck.omap"));
  fs.writeFileSync(path.join(dir, "courses.ppen"), courses(fs.readFileSync(PARTS_COURSES, "utf8")));
  fs.writeFileSync(path.join(dir, "freemapper-print.toml"), project);
  const program = spawn(BIN, ["--lang", "en", "edit", dir, "--no-browser", "--port", "0"], {
    env: { ...process.env, FREEMAPPER_PRINT_UPDATE: "off" },
    stdio: ["ignore", "pipe", "pipe"],
  });
  const ended = new Promise((resolve) => program.once("exit", resolve));
  try {
    URL_ = await new Promise((resolve, reject) => {
      let seen = "";
      const read = (chunk) => {
        seen += chunk;
        const found = seen.match(/http:\/\/127\.0\.0\.1:\d+\/[A-Za-z0-9_-]+\//);
        if (found) resolve(found[0]);
      };
      program.stdout.on("data", read);
      program.stderr.on("data", read);
      program.once("error", reject);
      program.once("exit", () => reject(new Error(`the editor ended before it printed an address:\n${seen}`)));
    });
    PROJECT = path.join(dir, "freemapper-print.toml");
    ORIGINAL = project;
    await withEditor(body, refused);
  } finally {
    [URL_, PROJECT, ORIGINAL] = shared;
    if (program.exitCode === null) program.kill();
    await ended;
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

test("a part: its box moves alone, and undo restores the file", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    const labels = await page.locator("#course-select option").allTextContents();
    assert.ok(labels.indexOf("Wende-1") > 0 && labels[labels.indexOf("Wende-1") + 1] === "Wende-2", `the parts in order: ${labels}`);
    await show(page, "Wende-2", "a4");
    const front = (await preview({ course: "Wende", part: 1 })).svg;
    const before = await selectDescription(page, "Wende", 2);
    await step(page, "Changed.", () => drag(page, centre(before), [-20, 10]));
    const after = await outline(page);
    assert.ok(after[0] < before[0] && after[1] > before[1], "the box went with the mouse");
    const rows = placements(projectText());
    assert.deepEqual(rows.map((row) => [row.course, row.part]), [["Wende", 2]]);
    assert.equal(withoutPlacements(projectText()), PARTS.trimEnd());
    assert.equal((await preview({ course: "Wende", part: 1 })).svg, front, "part 1 stays as it was");
    await page.locator("#sheet").focus();
    await step(page, "Undone.", () => page.keyboard.press("Control+z"));
    assert.equal(projectText(), PARTS);
    assertClose(await outline(page), before, "the box is back");
  }));

test("a part named like a course: the page shows, edits and exports that part", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    const part = "Wechsel-2 (part 2 of Wechsel)";
    const real = (await preview({ course: "Wechsel-2" })).svg;
    await show(page, "Wechsel-2", "a4");
    await show(page, part, "a4");
    const before = await selectDescription(page, "Wechsel", 2);
    await page.locator("#sheet").focus();
    await step(page, "Changed.", () => page.keyboard.press("Shift+ArrowDown"));
    assert.equal(await shownCourse(page), part, "the page stays on the part");
    assertClose(await outline(page), [before[0], before[1] + 5, before[2], before[3] + 5], "the box moved");
    assert.deepEqual(placements(projectText()).map((row) => [row.course, row.part]), [["Wechsel", 2]]);
    assert.equal((await preview({ course: "Wechsel-2" })).svg, real, "the course of that name stays as it was");

    // The mask: inherited from the course, then none, then the part's own.
    const tree = page.locator("#pane-tree");
    const props = page.locator("#props");
    const row = tree.locator('[role=treeitem][data-key="assignment:Wechsel@2"]');
    await row.filter({ hasText: "Wechsel, part 2 to a4, from the course's row" }).waitFor();
    await tree.locator('[role=treeitem][data-key="mask:m"]').click();
    const hint = props.locator("#mask-part");
    await hint.getByText("This changes part 2 of course Wechsel only. The part has no mask setting of its own and prints with mask m from the course's row.").waitFor();
    await step(page, "Changed.", () => props.getByRole("button", { name: "Print the part without a mask" }).click());
    assert.match(projectText(), /course = "Wechsel"\npart = 2\nlayout = "a4"\nno_mask = true/);
    // The white-out area of the course file covers the part then, so the page does not say that nothing does.
    await hint.getByText("The row of the part switches off the mask of the course. The white-out areas of the course file apply here: whiteout-2.").waitFor();
    await row.filter({ hasText: /^Wechsel, part 2 to a4$/ }).waitFor();
    await step(page, "Changed.", () => props.getByRole("button", { name: "Assign to the part" }).click());
    assert.doesNotMatch(projectText(), /no_mask/);
    await hint.getByText("The row of the part has mask m.").waitFor();

    // The export asks for the part by its key.
    const out = path.join(path.dirname(PROJECT), "pdfs");
    fs.mkdirSync(out);
    await page.click("#tool-export");
    assert.equal(await page.locator("#export-what").textContent(), `This sheet: ${part}`);
    await page.fill("#export-dir", out);
    const asked = page.waitForRequest((request) => request.url().endsWith("/api/export"));
    await step(page, "Export finished.", () => page.click("#export-go"));
    assert.deepEqual((await asked).postDataJSON().sheets, [{ course: "Wechsel", part: 2 }]);
    assert.equal(fs.readdirSync(out).length, 1);
  }));

/** Chooses a sheet the way the select does, also while a dialog covers the page. */
const switchTo = (page, label) =>
  page.evaluate((text) => {
    const select = document.getElementById("course-select");
    select.value = [...select.options].find((o) => o.textContent === text).value;
    select.dispatchEvent(new Event("change", { bubbles: true }));
  }, label);

/** The changes the page asks for from now on: { name, body }. */
function writesOf(page) {
  const writes = [];
  page.on("request", (request) => {
    const name = request.url().match(/\/api\/op\/(\w+)$/)?.[1];
    if (name) writes.push({ name, body: request.postDataJSON() });
  });
  return writes;
}

/** A control number of the sheet that no sheet element covers, as the preview has it. */
async function freeNumber(query) {
  const { numbers, elements } = await preview(query);
  const covered = ([x, y]) => elements.some(({ rect_mm: [x0, y0, x1, y1] }) => x > x0 - 3 && x < x1 + 3 && y > y0 - 3 && y < y1 + 3);
  const lonely = (n) => numbers.every((o) => o === n || Math.hypot(o.centre_mm[0] - n.centre_mm[0], o.centre_mm[1] - n.centre_mm[1]) > 6);
  const found = numbers.find((n) => !covered(n.centre_mm) && lonely(n));
  assert.ok(found, "a number to click");
  return found;
}

const PART_1 = { course: "Wechsel", part: 1 };
const SECOND = "Wechsel-2 (part 2 of Wechsel)";

test("a number form and an open scope question go with the sheet they were for", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    const props = page.locator("#props");
    const number = await freeNumber(PART_1);
    const heading = props.locator("h3").filter({ hasText: `Number of control ${number.control}` });
    const writes = writesOf(page);
    await show(page, "Wechsel-1", "a4");
    await click(page, number.centre_mm);
    await heading.waitFor();
    await show(page, SECOND, "a4");
    assert.equal(await props.locator("form").count(), 0, "the form of part 1 is gone");

    // The keyboard route opens the form of the part on screen, and it writes that part.
    await page.locator("#sheet").focus();
    await page.keyboard.press("m");
    await props.getByText("on the sheet Wechsel-2 (part 2 of Wechsel).").waitFor();
    await props.getByText("This changes part 2 of course Wechsel only.").waitFor();
    await props.getByLabel(/^Direction/).fill("90");
    await props.getByLabel(/^Gap/).fill("1");
    await step(page, "Changed.", () => props.getByRole("button", { name: "Set the position" }).click());
    assert.deepEqual(writes.map((w) => [w.name, w.body.course, w.body.part]), [["numbers_accept", "Wechsel", 2]]);

    // A number dropped on part 1, and another sheet before the question is answered.
    await show(page, "Wechsel-1", "a4");
    await drag(page, number.centre_mm, [4, 0]);
    const scope = page.locator("#scope");
    await scope.getByText("on the sheet Wechsel-1.").waitFor();
    await step(page, "The sheet is drawn.", () => switchTo(page, SECOND));
    assert.equal(await scope.evaluate((d) => d.open), false, "the question is closed");
    assert.equal(writes.length, 1, "and nothing was written");

    // A click whose answer comes after the next sheet.
    await show(page, "Wechsel-1", "a4");
    let release;
    const held = new Promise((resolve) => (release = resolve));
    await page.route("**/api/hit", async (route) => {
      await held;
      await route.continue();
    });
    await click(page, number.centre_mm);
    await show(page, SECOND, "a4");
    const late = page.waitForResponse((response) => response.url().endsWith("/api/hit"));
    release();
    await (await late).finished();
    await page.waitForTimeout(200);
    assert.equal(await heading.count(), 0, "the late answer opens no form");
    await page.unrouteAll({ behavior: "wait" });
  }));

test("the description form follows the sheet", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    const writes = writesOf(page);
    await show(page, "Wechsel-1", "a4");
    await selectDescription(page, "Wechsel", 1);
    await show(page, SECOND, "a4");
    const props = page.locator("#props");
    await props.locator("h3").filter({ hasText: "Control description of part 2 of course Wechsel" }).waitFor();
    assertClose(await outline(page), (await preview({ course: "Wechsel", part: 2 })).description.rect_mm, "the outline is the box of part 2");
    await props.getByText("This changes part 2 of course Wechsel only.").waitFor();
    await step(page, "Changed.", () => props.getByRole("button", { name: "Place automatically" }).click());
    assert.deepEqual(writes.map((w) => [w.name, w.body.course, w.body.part]), [["set_description_placement", "Wechsel", 2]]);
    // On a layout sheet the box is the layout's element, and its form says so.
    await show(page, "", "a4");
    await props.locator("h3").filter({ hasText: "Element descriptions" }).waitFor();
  }));

test("a mask form ends with its sheet, and the mask pane follows it", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    const props = page.locator("#props");
    const writes = writesOf(page);
    await show(page, "Wechsel-1", "a4");
    for (const [entry, work] of [
      ["#menu-mask-corridor", () => click(page, [60, 100])],
      ["#menu-mask-window", () => props.getByLabel("Controls", { exact: true }).fill("1")],
    ]) {
      await page.locator("summary", { hasText: "Masks" }).click();
      await page.click(entry);
      await work();
      await switchTo(page, "Wende-2");
      // The page asks first; the person may stay.
      await page.locator("#leave").getByText("Throw away your work?").waitFor();
      await page.click("#leave-no");
      await page.waitForFunction(() => document.getElementById("course-select").selectedOptions[0].textContent === "Wechsel-1");
      assert.equal(await props.locator("#mask-stop").count(), 1, "the form is still there");
      await switchTo(page, "Wende-2");
      await step(page, "The sheet is drawn.", () => page.click("#leave-yes"));
      assert.equal(await props.locator("form").count(), 0, "the form is gone");
      await show(page, "Wechsel-1", "a4");
    }
    await page.locator('#pane-tree [role=treeitem][data-key="mask:m"]').click();
    await show(page, "Wende-2", "a4");
    await props.locator("#mask-part").getByText("This changes part 2 of course Wende only.").waitFor();
    await step(page, "Changed.", () => props.getByRole("button", { name: "Assign to the part" }).click());
    assert.deepEqual(writes.map((w) => [w.name, w.body.course, w.body.part]), [["assign_mask", "Wende", 2]]);
    // Undo: the pane says again what holds.
    const hint = props.locator("#mask-part");
    await hint.getByText("The row of the part has mask m.").waitFor();
    await page.locator("#sheet").focus();
    await step(page, "Undone.", () => page.keyboard.press("Control+z"));
    await hint.getByText("Neither the part nor its course has a mask.").waitFor();
    await step(page, "Redone.", () => page.keyboard.press("Control+y"));
    await hint.getByText("The row of the part has mask m.").waitFor();
  }));

test("a corridor for another course lies where it was drawn", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    const props = page.locator("#props");
    await show(page, "Wende-1", "a4");
    const points = [];
    for (const target of ["Wende-1", "Wechsel-2", "No course"]) {
      await page.locator("summary", { hasText: "Masks" }).click();
      await page.click("#menu-mask-corridor");
      await props.getByLabel("Course").selectOption({ label: target });
      await click(page, [60, 100]);
      await click(page, [90, 120]);
      await props.locator("#corridor-status").getByText("2 points drawn.").waitFor();
      const answered = page.waitForResponse((response) => response.url().endsWith("/api/op/mask_corridor"));
      await step(page, "Changed.", () => props.getByRole("button", { name: "Add the corridor mask" }).click());
      points.push((await (await answered).json()).result.points);
      assert.equal(await props.locator("form").count(), 0, "the mode ends");
    }
    assert.deepEqual(points[1], points[0]);
    assert.deepEqual(points[2], points[0]);
  }));

test("a course file saved under the page: the edit is refused and the sheet drawn again", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    await show(page, "Wende-1", "a4");
    await selectDescription(page, "Wende", 1);
    // The poll sees no change, as in the two seconds between two polls.
    const seen = await (await fetch(new URL("api/revision", URL_))).text();
    await page.route("**/api/revision", (route) => route.fulfill({ contentType: "application/json", body: seen }));
    const file = path.join(path.dirname(PROJECT), "courses.ppen");
    fs.writeFileSync(file, fs.readFileSync(file, "utf8").replace("<name>Wechsel</name>", "<name>Wende</name>"));
    await page.locator("#sheet").focus();
    await step(page, "The change was not made.", () => page.keyboard.press("ArrowDown"));
    await page.locator("#banner").getByText("Nothing was written.").waitFor();
    assert.equal(projectText(), PARTS);
    // Two courses of one name now, told apart by their place in the course file.
    const labels = await page.locator("#course-select option").allTextContents();
    for (const label of ["Wende-1 (no. 1 of this name)", "Wende-1 (no. 2 of this name)"]) {
      assert.equal(labels.filter((l) => l === label).length, 1, `${label}: ${labels}`);
    }
    await page.locator("#props").getByText("This changes part 1 of course Wende. The course file has several courses with this name, and the change applies to all of them.").waitFor();
    await step(page, "Changed.", () => page.keyboard.press("ArrowDown"));
    await page.click("#tool-check");
    await page.locator("#notices li").filter({ hasText: "Wende-1 (no. 2 of this name): " }).first().waitFor({ timeout: TIMEOUT });
    await page.unrouteAll({ behavior: "wait" });
  }, { refused: 409 }));

test("an edit on a printed variation says that it changes every variation", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    const applies = "This changes part 2 in every printed variation of course Gabel.";
    const props = page.locator("#props");
    await show(page, "Gabel A-2", "a4");
    await selectDescription(page, "Gabel", 2, "A");
    await props.getByText(applies).waitFor();
    const number = await freeNumber({ course: "Gabel", code: "A", part: 2 });
    await click(page, number.centre_mm);
    await props.getByText("on the sheet Gabel A-2.").waitFor();
    await props.getByText(applies).waitFor();
    // For the whole layout the sentence would be wrong.
    await props.getByLabel("Applies to").selectOption({ label: "All sheets of layout a4" });
    assert.equal(await props.getByText(applies).isVisible(), false);
    // Away from the circle, which lies to the right: a drop on it is refused.
    await drag(page, number.centre_mm, [-1, 0]);
    const scope = page.locator("#scope");
    await scope.getByText("on the sheet Gabel A-2.").waitFor();
    assert.equal(await page.locator("#scope-layout").textContent(), "All sheets of layout a4");
    assert.equal(await page.locator("#scope-sheet").textContent(), "Part 2 of every printed variation of Gabel");
    await step(page, "Changed.", () => page.click("#scope-sheet"));
    assert.match(projectText(), /\[\[numbers\]\][^[]*course = "Gabel"\npart = 2/);
  }, { rows: FORKS }));

test("on a variation that prints whole, the page says the same of every variation", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    const props = page.locator("#props");
    await show(page, "Gabel A", "a4");
    await page.locator("#sheet").focus();
    await page.keyboard.press("m");
    await props.getByText("on the sheet Gabel A.").waitFor();
    await props.getByText("This changes every printed variation of course Gabel.").waitFor();
    const answers = await props.getByLabel("Applies to").locator("option").allTextContents();
    assert.deepEqual(answers, ["All sheets of layout a4", "Every printed variation of Gabel"]);
  }, { rows: `${FORKS}split = false\n` }));

test("a plain course with the name of a course with forks shares its row, and both sheets say so", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    const props = page.locator("#props");
    for (const sheet of ["Gabel", "Gabel A"]) {
      await show(page, sheet, "a4");
      await page.locator("#sheet").focus();
      await page.keyboard.press("m");
      await props.getByText(`on the sheet ${sheet}.`).waitFor();
      await props.getByText("The course file has several courses with this name, and the change applies to all of them.").waitFor();
      const answers = await props.getByLabel("Applies to").locator("option").allTextContents();
      assert.deepEqual(answers, ["All sheets of layout a4", "Every course named Gabel"]);
    }
  }, { rows: `${FORKS}split = false\n`, courses: (text) => text.replace("<name>Wechsel-2</name>", "<name>Gabel</name>") }));

test("the row of a part does not reach a course of its name that prints whole", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    await show(page, "Gabel A-2", "a4");
    await page.locator("#sheet").focus();
    await page.keyboard.press("m");
    await page.locator("#props").getByText("on the sheet Gabel A-2.").waitFor();
    const answers = await page.locator("#props").getByLabel("Applies to").locator("option").allTextContents();
    assert.deepEqual(answers, ["All sheets of layout a4", "Part 2 of every printed variation of Gabel"]);
  }, { rows: FORKS, courses: (text) => text.replace("<name>Wechsel-2</name>", "<name>Gabel</name>") }));

test("two courses of one name in parts share the row of a part", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    await show(page, "Gabel A-2", "a4");
    await page.locator("#sheet").focus();
    await page.keyboard.press("m");
    await page.locator("#props").getByText("on the sheet Gabel A-2.").waitFor();
    const answers = await page.locator("#props").getByLabel("Applies to").locator("option").allTextContents();
    assert.deepEqual(answers, ["All sheets of layout a4", "Part 2 of every course named Gabel"]);
  }, { rows: FORKS, courses: (text) => text.replace("<name>Wechsel</name>", "<name>Gabel</name>") }));

test("a sheet on a layout without elements is drawn while a description is selected", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    await show(page, "Gabel A-2", "a4");
    await selectDescription(page, "Gabel", 2, "A");
    await step(page, "The sheet is drawn.", () => switchTo(page, "Wende-1"));
    assert.equal(await page.locator("#layout-select").inputValue(), "bare");
    assert.equal(await page.locator("#status-page").textContent(), "297 × 420 mm");
    await page.locator("#notices li").filter({ hasText: "layout bare" }).first().waitFor();
    assert.equal(await page.locator("#props").getByText("Gabel").count(), 0, "nothing is left of the form of Gabel");
  }, { rows: `${FORKS}[[layouts]]\nid = "bare"\npaper = "A3"\norientation = "portrait"\n[[assignments]]\ncourse = "Wende"\nlayout = "bare"\n` }));

test("the check list names a sheet as printed when no other has the name", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    await page.click("#tool-check");
    const lines = page.locator("#notices li");
    for (const name of ["Gabel A-1", "Gabel B-1", "Gabel A-2", "Gabel B-2"]) {
      await lines.filter({ hasText: `${name}: ` }).first().waitFor({ timeout: TIMEOUT });
    }
    assert.equal(await lines.filter({ hasText: "of this name" }).count(), 0);
    assert.ok(await lines.filter({ hasText: `${SECOND}: ` }).count(), "a shared name still says more");
  }, { rows: FORKS }));

test("the row of a course does not show the mask of one of its parts", { skip, timeout: 120000 }, () =>
  withParts(async (page) => {
    const props = page.locator("#props");
    const row = (key) => page.locator(`#pane-tree [role=treeitem][data-key="assignment:${key}"]`);
    await row("Dreifach").click();
    await props.getByText("Dreifach", { exact: true }).waitFor();
    assert.equal(await props.locator("dt", { hasText: "Masks" }).count(), 0, "the course has no mask");
    await row("Dreifach@2").click();
    await props.locator("dt", { hasText: "Masks" }).waitFor();
    assert.equal(await props.locator("dt", { hasText: "Masks" }).locator("xpath=following-sibling::dd[1]").textContent(), "m");
  }, { rows: '[[assignments]]\ncourse = "Dreifach"\nlayout = "a4"\n[[assignments]]\ncourse = "Dreifach"\npart = 2\nlayout = "a4"\nmask = "m"\n' }));

test("Done ends the editor", { skip, timeout: 120000 }, () =>
  withEditor(async (page) => {
    await page.locator("summary", { hasText: "File" }).click();
    await step(page, "The editor has ended. You can close this window.", () => page.click("#menu-done"));
    // The editor is replaced by a page that says so, not left looking alive.
    assert.equal(await page.locator("#start-view h1").innerText(), "The editor has ended");
    assert.equal(await page.locator("#pane-tree").isVisible(), false, "the editor panes are gone");
    assert.equal(await page.locator(".menubar").isVisible(), false, "the menu bar is gone");
    // The process ends by itself; Node waits for it, not the browser.
    if (PID) {
      const gone = () => {
        try {
          process.kill(PID, 0);
          return false;
        } catch {
          return true;
        }
      };
      const until = Date.now() + 15000;
      while (!gone() && Date.now() < until) await new Promise((r) => setTimeout(r, 100));
      assert.ok(gone(), "the editor process ended after Done");
    }
    if (LOG) assert.match(fs.readFileSync(LOG, "utf8"), /The editor has ended\. The project file is /);
    await assert.rejects(fetch(new URL("api/revision", URL_)), "the server no longer answers");
    assert.equal(projectText(), ORIGINAL, "Done writes nothing");
  }));
