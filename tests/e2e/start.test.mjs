// SPDX-License-Identifier: AGPL-3.0-or-later

// The start page in a real browser (issue #23, ADR 0083): the program is started without arguments, which the
// switch FREEMAPPER_PRINT_FORCE_START=1 stands in for, so no Windows and no terminal are needed. Run with
// scripts/e2e.sh, which names:
//   E2E_BIN      the freemapper-print program
//   E2E_FIXTURE  the folder of the Lübeck example; its map and freemapper.toml are the map the test picks
//   CHROME       Chrome or Chromium
// The programs run in one temporary home folder, so the tests read and write neither the person's recent.json nor
// their documents. On Linux `dirs` finds the documents folder in `$XDG_CONFIG_HOME/user-dirs.dirs`, so the test
// writes that file; on macOS it is `$HOME/Documents`. The file name sorts after editor.test.mjs, whose last test ends its own editor.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test, { after, before } from "node:test";
import { chromium } from "playwright-core";

const env = (name) => process.env[name] ?? "";
const BIN = env("E2E_BIN");
const FIXTURE = env("E2E_FIXTURE");
const CHROME = env("CHROME");
const missing = ["E2E_BIN", "E2E_FIXTURE", "CHROME"].filter((name) => !env(name));
const skip = missing.length ? `run scripts/e2e.sh (missing ${missing.join(", ")})` : false;
const TIMEOUT = 60000;

let browser;
let home;
let documents;
const programs = [];

before(async () => {
  if (skip) return;
  browser = await chromium.launch({ executablePath: CHROME, headless: true });
  home = fs.mkdtempSync(path.join(os.tmpdir(), "freemapper-print-e2e-start."));
  documents = path.join(home, "Documents");
  fs.mkdirSync(documents);
  fs.mkdirSync(path.join(home, "config"));
  fs.writeFileSync(path.join(home, "config", "user-dirs.dirs"), `XDG_DOCUMENTS_DIR="${documents}"\n`);
  // A map without freemapper.toml next to it: the program cannot tell its kind and the page asks.
  fs.mkdirSync(path.join(documents, "nokind"));
  fs.copyFileSync(path.join(FIXTURE, "luebeck.omap"), path.join(documents, "nokind", "plain.omap"));
  for (const file of ["luebeck.omap", "freemapper.toml"]) fs.copyFileSync(path.join(FIXTURE, file), path.join(documents, file));
});

after(async () => {
  await browser?.close();
  for (const program of programs) if (program.exitCode === null) program.kill();
  if (home) fs.rmSync(home, { recursive: true, force: true });
});

/** Starts the program as a bare start in the temporary home and resolves with it and the address it printed. */
function begin() {
  const program = spawn(BIN, [], {
    env: {
      ...process.env,
      HOME: home,
      USERPROFILE: home,
      XDG_CONFIG_HOME: path.join(home, "config"),
      FREEMAPPER_PRINT_FORCE_START: "1",
      FREEMAPPER_PRINT_UPDATE: "off",
      FREEMAPPER_LANG: "en",
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
  programs.push(program);
  const ended = new Promise((resolve) => program.once("exit", resolve));
  const url = new Promise((resolve, reject) => {
    let seen = "";
    const timer = setTimeout(() => reject(new Error(`no address printed:\n${seen}`)), TIMEOUT);
    program.stdout.on("data", (chunk) => {
      seen += chunk;
      const found = seen.match(/http:\/\/127\.0\.0\.1:\d+\/[A-Za-z0-9_-]+\//);
      if (found) {
        clearTimeout(timer);
        resolve(found[0]);
      }
    });
    program.once("exit", () => reject(new Error(`the program ended before it printed an address:\n${seen}`)));
  });
  return url.then((address) => ({ program, ended, url: address }));
}

async function openPage(url) {
  const context = await browser.newContext({ viewport: { width: 1200, height: 900 } });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto(url, { waitUntil: "domcontentloaded" });
  return { page, errors };
}

/** The picker is open: goes to the Documents place and clicks the entry `name`. */
async function pickFromDocuments(page, name) {
  const picker = page.locator("#picker");
  await picker.waitFor();
  await picker.locator("#picker-places button", { hasText: "Documents" }).click();
  await picker.locator("#picker-list button", { hasText: name }).click();
  await picker.waitFor({ state: "hidden" });
}

const editorShows = async (page) => {
  await page.locator("#sheet svg").waitFor({ timeout: TIMEOUT });
  assert.equal(await page.locator("#start-view").isHidden(), true, "the start view is gone");
};

/** Done in the File menu ends the program. */
async function finish(page, ended) {
  await page.locator("summary", { hasText: "File" }).click();
  await page.click("#menu-done");
  await Promise.race([
    ended,
    new Promise((_, reject) => setTimeout(() => reject(new Error("the program did not end after Done")), 15000)),
  ]);
}

const projects = () => fs.readdirSync(path.join(documents, "freemapper")).sort();
const mapRow = (page) => page.locator(".start-pick", { hasText: "Map (.omap)" }).getByRole("button", { name: "Choose…" });

test("the start page creates a project and reopens it from the list", { skip, timeout: 180000 }, async () => {
  const first = await begin();
  const { page, errors } = await openPage(first.url);
  await page.locator("#start-view").waitFor({ timeout: TIMEOUT });
  await page.getByText("No recent projects yet.").waitFor();
  assert.equal(await page.locator("#start-body button:has-text('Create project')").isDisabled(), true);

  await page.locator(".start-pick", { hasText: "Map (.omap)" }).getByRole("button", { name: "Choose…" }).click();
  await pickFromDocuments(page, "luebeck.omap");
  const folder = await page.locator("#start-body input[type=text]").inputValue();
  assert.ok(folder.startsWith(path.join(documents, "freemapper", "luebeck-")), `default folder ${folder}`);
  await page.getByRole("button", { name: "Create project" }).click();
  await editorShows(page);
  assert.ok(fs.existsSync(path.join(folder, "freemapper-print.toml")), "the project file was written");
  await finish(page, first.ended);
  assert.deepEqual(errors, [], "no page errors");

  // A new start lists the project; one click opens it.
  const second = await begin();
  const again = await openPage(second.url);
  const name = path.basename(folder);
  await again.page.locator("#start-body .start-list button", { hasText: name }).click();
  await editorShows(again.page);
  await finish(again.page, second.ended);
  assert.deepEqual(again.errors, [], "no page errors");
});

test("a folder that holds a project is offered for opening, not overwritten", { skip, timeout: 180000 }, async () => {
  assert.equal(projects().length, 1, "the first test left one project");
  const [name] = projects();
  const file = path.join(documents, "freemapper", name, "freemapper-print.toml");
  const before = fs.readFileSync(file);
  const run = await begin();
  const { page } = await openPage(run.url);
  await page.locator("#start-view").waitFor({ timeout: TIMEOUT });
  await page.locator(".start-pick", { hasText: "Map (.omap)" }).getByRole("button", { name: "Choose…" }).click();
  await pickFromDocuments(page, "luebeck.omap");
  await page.locator("#start-body input[type=text]").fill(path.join(documents, "freemapper", name));
  await page.getByRole("button", { name: "Create project" }).click();
  await page.getByText("This folder holds a project already.").waitFor({ timeout: TIMEOUT });
  assert.deepEqual(fs.readFileSync(file), before, "the project file is untouched");
  assert.deepEqual(projects(), [name], "no second folder appeared");
  await page.getByRole("button", { name: "Open that project" }).click();
  await editorShows(page);
  await finish(page, run.ended);
});

test("a map of unknown kind asks for the kind, and Done on the start page ends the program", { skip, timeout: 180000 }, async () => {
  const run = await begin();
  const { page, errors } = await openPage(run.url);
  await page.locator("#start-view").waitFor({ timeout: TIMEOUT });
  await mapRow(page).click();
  const picker = page.locator("#picker");
  await picker.waitFor();
  await picker.locator("#picker-places button", { hasText: "Documents" }).click();
  await picker.locator("#picker-list button", { hasText: "nokind" }).click();
  await picker.locator("#picker-list button", { hasText: "plain.omap" }).click();
  await picker.waitFor({ state: "hidden" });
  const before = projects();
  await page.getByRole("button", { name: "Create project" }).click();
  await page.getByText("Which kind of map is this?").waitFor({ timeout: TIMEOUT });
  assert.deepEqual(projects(), before, "nothing was written before the kind is known");
  await page.locator("#start-body select").selectOption("sprint");
  await page.getByRole("button", { name: "Create project" }).click();
  await editorShows(page);
  assert.equal(projects().length, before.length + 1, "one project was written");
  await finish(page, run.ended);
  assert.deepEqual(errors, [], "no page errors");

  const second = await begin();
  const start = await openPage(second.url);
  await start.page.locator("#start-view").waitFor({ timeout: TIMEOUT });
  await start.page.locator("#start-body").getByRole("button", { name: "Done", exact: true }).click();
  await Promise.race([
    second.ended,
    new Promise((_, reject) => setTimeout(() => reject(new Error("the program did not end after Done")), 15000)),
  ]);
});
