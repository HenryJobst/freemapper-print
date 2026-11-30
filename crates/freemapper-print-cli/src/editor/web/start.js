// The start view: what the page shows when the program was started without arguments (issue #23). It lists the
// recent projects, opens a project folder and creates a project from a map (and courses). Files and folders are
// chosen in one picker that lists what the server's `api/start/browse` answers; the page never builds a path
// itself, it only passes on the paths of those answers (and what the person types into the folder field).
import { get, post } from "../suite/api.js";
import { t } from "../suite/texts.js";
import { say } from "../suite/status.js";
import { make, row, select } from "./forms.js";

const KINDS = ["omap", "courses", "folder"];
const PICKER_TITLES = {
  omap: "editor-start-picker-omap",
  courses: "editor-start-picker-courses",
  folder: "editor-start-picker-folder",
};
const MAP_KINDS = [
  ["sprint", "editor-start-kind-sprint"],
  ["schoolyard", "editor-start-kind-schoolyard"],
  ["forest", "editor-start-kind-forest"],
];

const $ = (id) => document.getElementById(id);

const reason = (answer) => (typeof answer.data === "string" && answer.data ? answer.data : t("editor-status-lost"));

// The picker. Resolves with the chosen path, or null when the person cancels.
function pick(kind) {
  if (!KINDS.includes(kind)) return Promise.resolve(null);
  const dialog = $("picker");
  $("picker-title").textContent = t(PICKER_TITLES[kind]);
  const error = $("picker-error");
  const use = $("picker-use");
  const up = $("picker-up");
  let turn = 0;
  let chosen = null;
  let listing = null;

  const choose = (path) => {
    chosen = path;
    dialog.close();
  };

  const render = () => {
    error.hidden = true;
    $("picker-dir").textContent = listing.dir ?? "";
    // The way back to the start places stays even when a folder has no parent (a drive root).
    up.hidden = !listing.parent;
    up.onclick = () => load(listing.parent);
    use.hidden = kind !== "folder" || !listing.dir;
    use.onclick = () => choose(listing.dir);
    $("picker-places").replaceChildren(
      ...listing.places.map((place) => {
        const button = make("button", { type: "button", text: place.name });
        button.addEventListener("click", () => load(place.path));
        return make("li", {}, [button]);
      }),
    );
    const items = [
      ...listing.folders.map((entry) => entryButton(entry, "folder", () => load(entry.path))),
      ...listing.files.map((entry) => entryButton(entry, "file", () => choose(entry.path))),
    ];
    $("picker-list").replaceChildren(...items);
    $("picker-empty").hidden = items.length > 0;
    // Keyboard users keep their place: the first entry, or the heading when there is none.
    (items[0]?.firstElementChild ?? $("picker-title")).focus();
  };

  const load = async (dir) => {
    const mine = ++turn;
    let answer;
    try {
      answer = await get(`api/start/browse?kinds=${kind}${dir ? "&dir=" + encodeURIComponent(dir) : ""}`);
    } catch {
      answer = { ok: false, data: null };
    }
    if (mine !== turn) return;
    if (!answer.ok) {
      error.textContent = reason(answer);
      error.hidden = false;
      return;
    }
    listing = answer.data;
    render();
  };

  return new Promise((resolve) => {
    dialog.addEventListener("close", () => resolve(chosen), { once: true });
    $("picker-cancel").onclick = () => dialog.close();
    dialog.showModal();
    load(null);
  });
}

function entryButton(entry, className, onClick) {
  const button = make("button", { type: "button", class: className, text: entry.name });
  button.addEventListener("click", onClick);
  return make("li", {}, [button]);
}

// A chosen path as a line of text, or "nothing chosen".
function shown(path) {
  return path || t("editor-start-none");
}

// Shows the start view. `host.onStarted()` runs once a project is open (create or open succeeded).
export async function show(host) {
  document.body.classList.add("starting");
  const view = $("start-view");
  view.hidden = false;
  const body = $("start-body");
  const message = make("p", { class: "start-message", role: "alert", hidden: true });
  const form = { map: "", courses: "", touched: false };
  // One request at a time: the buttons are off while it runs, and the editor starts once.
  let busy = false;
  let begun = false;
  const run = async (work) => {
    if (busy) return;
    busy = true;
    for (const button of body.querySelectorAll("button")) button.disabled = true;
    try {
      await work();
    } finally {
      busy = false;
      for (const button of body.querySelectorAll("button")) button.disabled = false;
      update();
    }
  };

  const fail = (text) => {
    message.textContent = text;
    message.hidden = false;
  };

  const started = async () => {
    if (begun) return;
    begun = true;
    view.hidden = true;
    document.body.classList.remove("starting");
    await host.onStarted();
  };

  const open = async (project) => {
    message.hidden = true;
    let answer;
    try {
      answer = await post("api/start/open", { project });
    } catch {
      return fail(t("editor-status-lost"));
    }
    // 409 { started: true }: the slot is filled already, so the editor has the project.
    if (answer.ok || (answer.status === 409 && answer.data?.started)) await started();
    else fail(reason(answer));
  };

  // Recent projects.
  const recent = make("ul", { class: "start-list" });
  const recentEmpty = make("p", { class: "hint", text: t("editor-start-recent-empty"), hidden: true });
  try {
    const answer = await get("api/start/recent");
    const projects = answer.ok ? answer.data.projects : [];
    for (const project of projects) {
      const button = make("button", { type: "button", text: project.folder || project.path });
      button.addEventListener("click", () => run(() => open(project.path)));
      recent.append(make("li", {}, [button, make("span", { class: "hint", text: ` ${project.path}` })]));
    }
    recentEmpty.hidden = projects.length > 0;
  } catch {
    recentEmpty.hidden = false;
  }

  // Open a project: a folder that holds freemapper-print.toml.
  const openButton = make("button", { type: "button", text: t("editor-start-open-button") });
  openButton.addEventListener("click", async () => {
    if (busy) return;
    const folder = await pick("folder");
    if (folder) await run(() => open(folder));
  });

  // Create a project.
  const mapText = make("span", { class: "path", text: shown("") });
  const mapButton = make("button", { type: "button", text: t("editor-start-choose") });
  const coursesText = make("span", { class: "path", text: shown("") });
  const coursesButton = make("button", { type: "button", text: t("editor-start-choose") });
  const coursesClear = make("button", { type: "button", text: t("editor-start-clear"), hidden: true });
  const folderInput = make("input", { type: "text", size: 48, autocomplete: "off", spellcheck: "false" });
  const folderButton = make("button", { type: "button", text: t("editor-start-choose") });
  const create = make("button", { type: "button", class: "primary", text: t("editor-start-create"), disabled: true });
  const kind = select(MAP_KINDS.map(([value, id]) => [value, t(id)]), "sprint");
  const kindRow = row(t("editor-start-kind-question"), kind);
  kindRow.row.hidden = true;
  const existing = make("div", { class: "start-exists", hidden: true });

  const update = () => {
    mapText.textContent = shown(form.map);
    coursesText.textContent = shown(form.courses);
    coursesClear.hidden = !form.courses;
    create.disabled = !form.map || !folderInput.value.trim();
  };
  // The kind was asked for the inputs as they were; a change of an input asks again if need be.
  const changed = () => {
    kindRow.row.hidden = true;
    existing.hidden = true;
    update();
  };

  mapButton.addEventListener("click", async () => {
    const map = await pick("omap");
    if (!map) return;
    form.map = map;
    if (!form.touched) {
      try {
        const answer = await get(`api/start/defaults?map=${encodeURIComponent(map)}`);
        if (answer.ok && !form.touched) folderInput.value = answer.data.folder;
      } catch {
        // The person types the folder.
      }
    }
    changed();
  });
  coursesButton.addEventListener("click", async () => {
    const courses = await pick("courses");
    if (!courses) return;
    form.courses = courses;
    changed();
  });
  coursesClear.addEventListener("click", () => {
    form.courses = "";
    changed();
  });
  folderButton.addEventListener("click", async () => {
    const folder = await pick("folder");
    if (folder) {
      folderInput.value = folder;
      form.touched = true;
      changed();
    }
  });
  folderInput.addEventListener("input", () => {
    form.touched = true;
    changed();
  });

  create.addEventListener("click", () => run(createProject));
  async function createProject() {
    message.hidden = true;
    existing.hidden = true;
    const request = { map: form.map, folder: folderInput.value.trim() };
    if (form.courses) request.courses = form.courses;
    if (!kindRow.row.hidden) request.kind = kind.value;
    let answer;
    try {
      answer = await post("api/start/create", request);
    } catch {
      return fail(t("editor-status-lost"));
    }
    if (answer.ok || (answer.status === 409 && answer.data?.started)) return started();
    if (answer.status === 422 && answer.data?.need_kind) {
      kindRow.row.hidden = false;
      kind.focus();
    } else if (answer.status === 409 && answer.data?.exists) {
      const again = make("button", { type: "button", text: t("editor-start-open-existing") });
      again.addEventListener("click", () => run(() => open(answer.data.exists)));
      existing.replaceChildren(make("p", { text: t("editor-start-exists") }), again);
      existing.hidden = false;
    } else {
      fail(reason(answer));
    }
  }

  const done = make("button", { type: "button", text: t("editor-start-done") });
  done.addEventListener("click", async () => {
    try {
      const answer = await post("api/done");
      if (answer.ok) {
        // The program ends; nothing is left to ask.
        body.replaceChildren(make("p", { text: t("editor-status-closed") }));
        say("editor-status-closed");
      } else say("editor-status-lost");
    } catch {
      say("editor-status-lost");
    }
  });

  const section = (heading, ...children) =>
    make("section", { class: "start-section" }, [make("h2", { text: t(heading) }), ...children]);
  const pickRow = (label, text, ...buttons) =>
    make("div", { class: "row start-pick" }, [make("span", { class: "name", text: t(label) }), text, ...buttons]);
  const folderRow = row(t("editor-start-folder"), folderInput);
  folderRow.row.append(folderButton);

  body.replaceChildren(
    section("editor-start-recent-heading", recent, recentEmpty),
    section("editor-start-open-heading", openButton),
    section(
      "editor-start-create-heading",
      pickRow("editor-start-map", mapText, mapButton),
      pickRow("editor-start-courses", coursesText, coursesButton, coursesClear),
      folderRow.row,
      kindRow.row,
      create,
      existing,
    ),
    message,
    make("div", { class: "dialog-buttons" }, [done]),
  );
  update();
}
