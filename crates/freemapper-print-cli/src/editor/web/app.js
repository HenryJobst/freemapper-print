// The editor page: project tree, course and layout choice, the sheet preview, notes, and the edits: forms for
// layouts and elements, moving an element on the sheet, undo and redo. Every change goes to the server as one
// operation with the revision the page last saw; the page never names a file.
import { get, post } from "../suite/api.js";
import { loadTexts, t, tn } from "../suite/texts.js";
import { buildTree } from "../suite/tree.js";
import { say, showBanner, clearBanner } from "../suite/status.js";
import * as sheet from "./sheet.js";
import { descriptionForm, elementForm, layoutForm, otherLayoutHint } from "./forms.js";
import { appliesText, assignmentOf, courseOf, keyFields, keyText, maskSetting, sheetLabel } from "./keys.js";
import * as masks from "./masks.js";
import * as numbers from "./numbers.js";
import * as exporter from "./exporter.js";
import { noteItem } from "./notes.js";
import * as startView from "./start.js";

const POLL_MS = 2000;

function randomId() {
  const bytes = new Uint8Array(8);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

const state = {
  info: null,
  // The key of the course sheet chosen, as a text (keys.js); empty for a layout without a course.
  course: "",
  layout: "",
  revision: null,
  svg: null,
  elements: [],
  // The number of the newest preview request; an older answer is dropped. The page names itself to the server
  // with a random id, so the numbers of another tab or of an earlier load never outdate this page's requests.
  request: 0,
  pageId: randomId(),
  // The course (its key text) and layout of the sheet on screen, which a click is resolved against, and what it was
  // drawn from: the revision of the project file and the signature of the files it names.
  shown: { course: "", layout: "", revision: null, sources: "" },
  sources: null,
  texts: false,
  closed: false,
  lost: false,
  misses: 0,
  timer: null,
  // The layouts and shared elements as the project file has them (`api/spec`), for the forms.
  spec: null,
  // The element the person selected: { id, layout } with the layout id, or null for a shared element.
  selected: null,
  zoom: 1,
  canUndo: false,
  canRedo: false,
  // A write is on its way; the poll leaves the revision alone meanwhile.
  writing: false,
  // The revision a conflict banner was shown for, so it is not shown again at every poll.
  notified: null,
  // Shared elements the person agreed to move for every layout, in this session.
  agreed: new Set(),
  // The numbers of the sheet on screen ({ control, centre_mm }) and its conflicts, as the preview lists them.
  numbers: [],
  conflicts: [],
  // The control whose number the keyboard stepped to last.
  numberSelected: null,
  // On a course sheet, its control description as the preview gives it (row, box, size, notes); else null.
  description: null,
  // The page of the sheet on screen in mm, [width, height].
  pageMm: [0, 0],
};

// What the drawing modes and the number forms need of the page.
const host = {
  info: () => state.info,
  course: () => state.shown.course || state.course,
  layout: () => state.shown.layout || state.layout,
  svg: () => state.svg,
  numbers: () => state.numbers,
  write: (name, body) => write(name, body),
  sources: () => state.shown.sources,
  sheetOnScreen: () => ({ ...keyFields(state.shown.course), layout: state.shown.layout, sources: state.shown.sources }),
  pick: (at) => hit(at),
  say: (id) => say(id),
  showProps: (node) => $("props").replaceChildren(node),
  clearProps: () => showProps([]),
  leave: () => leaveOk(),
  unselect: () => unselect(),
  acceptProposal: async (conflict) => {
    if (await endMaskMode()) await acceptProposal(conflict);
  },
  editNumber: async (control) => {
    if (await endMaskMode()) editNumber(control);
  },
};

// The moves: the shifts (mm) not yet sent, in order, and whether a request is on its way.
const moves = { waiting: [], sending: false };
// The two steps of every move: a drag snaps to SNAP_MM and an arrow key moves by it; Shift+arrow moves by JUMP_MM.
const SNAP_MM = 0.5;
const JUMP_MM = 5.0;
const DRAG_START_MM = 0.5;
const NUMBER_REACH_MM = 2.5;

const $ = (id) => document.getElementById(id);

const KIND_TEXTS = {
  title_block: "editor-kind-title-block",
  text: "editor-kind-text",
  logo: "editor-kind-logo",
  scale_check_bar: "editor-kind-scale-check-bar",
  credit_line: "editor-kind-credit-line",
  copyright_line: "editor-kind-copyright-line",
  control_descriptions: "editor-kind-control-descriptions",
  footer: "editor-kind-footer",
};
const PICK_TEXTS = {
  element: "editor-pick-element",
  number: "editor-pick-number",
  map_object: "editor-pick-map-object",
  mask: "editor-pick-mask",
};

const kindName = (kind) => t(KIND_TEXTS[kind] ?? "editor-kind-text");

function fileName(path) {
  return String(path).split(/[\\/]/).pop();
}

function treeGroups() {
  const info = state.info;
  const groups = [];
  const sources = [{ key: "source:map", label: t("editor-source-map", { file: fileName(info.map) }) }];
  if (info.courses_file) {
    sources.push({ key: "source:courses", label: t("editor-source-courses", { file: fileName(info.courses_file) }) });
  }
  groups.push({ id: "sources", label: t("editor-tree-sources"), items: sources });
  groups.push({
    id: "layouts",
    label: t("editor-tree-layouts"),
    items: info.layouts.map((layout) => {
      const scale = String(layout.print_scale ?? info.map_scale);
      const free = state.spec?.layouts.find((l) => l.id === layout.id)?.page_mm;
      return {
        key: `layout:${layout.id}`,
        label: free
          ? t("editor-layout-item-free", { id: layout.id, w: String(free[0]), h: String(free[1]), scale })
          : t("editor-layout-item", { id: layout.id, paper: layout.paper, scale }),
      };
    }),
  });
  // The elements of the layout on screen, so that each element can be reached by keyboard.
  const shown = state.shown.layout || state.layout;
  const own = state.spec?.layouts.find((l) => l.id === shown)?.elements ?? [];
  if (own.length) {
    groups.push({
      id: "layout-elements",
      label: t("editor-tree-layout-elements", { id: shown }),
      items: own.map((element) => ({
        key: `element:${encodeURIComponent(element.id)}@${encodeURIComponent(shown)}`,
        kind: element.kind,
        label: t("editor-element-item", { id: element.id, kind: kindName(element.kind) }),
      })),
    });
  }
  if (info.masks.length) {
    groups.push({
      id: "masks",
      label: t("editor-tree-masks"),
      items: info.masks.map((mask) => ({
        key: `mask:${mask.id}`,
        label: tn("editor-mask-item", mask.polygons, { id: mask.id }),
      })),
    });
  }
  if (info.shared_elements.length) {
    groups.push({
      id: "shared",
      label: t("editor-tree-shared"),
      items: info.shared_elements.map((element) => ({
        key: `element:${encodeURIComponent(element.id)}`,
        kind: element.kind,
        label: t("editor-element-item", { id: element.id, kind: kindName(element.kind) }),
      })),
    });
  }
  if (info.assignments.length) {
    groups.push({
      id: "assignments",
      label: t("editor-tree-assignments"),
      items: [...info.assignments, ...inheritingParts()].map((a) => ({ key: assignmentKey(a), label: assignmentLabel(a) })),
    });
  }
  return groups;
}

// The parts whose course has an assignment row and which have none themselves, each once: { course, part, layout }. The
// row of the course applies to them.
function inheritingParts() {
  const info = state.info;
  const found = new Map();
  for (const { key, layout } of info.courses) {
    if (!key.part || assignmentOf(info, key.course, key.part) || !assignmentOf(info, key.course)) continue;
    const row = { course: key.course, part: key.part, layout, inherits: true };
    found.set(assignmentKey(row), row);
  }
  return [...found.values()];
}

const assignmentKey = (a) => `assignment:${encodeURIComponent(a.course)}${a.part ? `@${a.part}` : ""}`;

function assignmentLabel(a) {
  const course = a.part ? t("editor-assignment-part", { course: a.course, part: String(a.part) }) : a.course;
  if (a.inherits) return t("editor-assignment-item-inherited", { course, layout: a.layout });
  if (a.mask) return t("editor-assignment-item-mask", { course, layout: a.layout, mask: a.mask });
  return t(a.no_mask && !masksOf(a).length ? "editor-assignment-item-no-mask" : "editor-assignment-item", { course, layout: a.layout });
}

// The masks the sheets of an assignment print with: without one in the row, the white-out areas of the course file. The
// row of a course does not count for a part that has a mask setting of its own.
const masksOf = (a) => {
  const ofRow = (key) => (a.part ? key.part === a.part : !key.part || !maskSetting(state.info, key).own);
  const sheets = state.info.courses.filter(({ key }) => key.course === a.course && ofRow(key));
  return [...new Set(sheets.flatMap((sheet) => sheet.masks))];
};

// The assignment of a tree key, and the course sheet it is for: none for a course that prints in parts or variations.
function assignmentAt(key) {
  const row = [...state.info.assignments, ...inheritingParts()].find((a) => assignmentKey(a) === key);
  return { row, course: courseOf(state.info, keyText(row)) };
}

// A list of label/value rows in the properties pane.
function showProps(rows) {
  const list = document.createElement("dl");
  for (const [label, value] of rows) {
    const term = document.createElement("dt");
    term.textContent = label;
    const detail = document.createElement("dd");
    detail.textContent = String(value);
    list.append(term, detail);
  }
  $("props").replaceChildren(list);
}

function propsFor(key) {
  const info = state.info;
  const [type, id] = [key.slice(0, key.indexOf(":")), key.slice(key.indexOf(":") + 1)];
  if (type !== "element") {
    // The pane shows something else now; a change made there must not bring the form of the element back.
    state.selected = null;
    refreshOutline();
  }
  if (type === "layout") {
    const spec = state.spec.layouts.find((l) => l.id === id);
    if (spec) {
      $("props").replaceChildren(layoutForm(spec, (body) => write("set_layout", body)), framesSection());
    }
  } else if (type === "mask") {
    const mask = info.masks.find((m) => m.id === id);
    showProps([
      [t("editor-field-id"), mask.id],
      [t("editor-field-polygons"), mask.polygons],
    ]);
    const form = masks.assignForm(host, mask);
    if (form) $("props").append(form);
  } else if (type === "element") {
    const at = id.indexOf("@");
    if (at < 0) selectElement(decodeURIComponent(id), null);
    else selectElement(decodeURIComponent(id.slice(0, at)), decodeURIComponent(id.slice(at + 1)));
  } else if (type === "assignment") {
    const { row: a, course } = assignmentAt(key);
    const inherited = (value) => t("editor-value-from-course", { value });
    const { mask, own } = maskSetting(info, a);
    const rows = [[t("editor-field-course"), a.course]];
    if (a.part) rows.push([t("editor-field-part"), a.part]);
    rows.push([t("editor-field-layout"), a.inherits ? inherited(a.layout) : a.layout]);
    if (mask) rows.push([t("editor-field-masks"), own ? mask : inherited(mask)]);
    else if (masksOf(a).length) rows.push([t("editor-field-masks"), masksOf(a).join(", ")]);
    else if (a.no_mask) rows.push([t("editor-field-masks"), t("editor-value-no-mask")]);
    if (course) rows.push([t("editor-field-controls"), course.controls]);
    showProps(rows);
  } else if (type === "source") {
    showProps([[t("editor-field-file"), fileName(id === "map" ? info.map : info.courses_file)]]);
  }
}

function fillSelects() {
  const info = state.info;
  const courseSelect = $("course-select");
  const none = document.createElement("option");
  none.value = "";
  none.textContent = t("editor-course-none");
  courseSelect.replaceChildren(none);
  for (const course of info.courses) {
    const option = document.createElement("option");
    option.value = keyText(course.key);
    option.textContent = sheetLabel(info, course);
    courseSelect.append(option);
  }
  const noCourses = info.courses.length === 0;
  courseSelect.hidden = noCourses;
  $("menu-export-single").parentElement.hidden = noCourses;
  $("course-label").hidden = noCourses;
  $("no-courses").hidden = !noCourses;
  const layoutSelect = $("layout-select");
  layoutSelect.replaceChildren();
  for (const layout of info.layouts) {
    const option = document.createElement("option");
    option.value = layout.id;
    option.textContent = layout.id;
    layoutSelect.append(option);
  }
  courseSelect.value = state.course;
  layoutSelect.value = state.layout;
}

function renderNotes(notes) {
  const box = $("notices");
  if (!notes.length) {
    const empty = document.createElement("p");
    empty.className = "hint";
    empty.textContent = t("editor-notices-empty");
    box.replaceChildren(empty);
    return;
  }
  const list = document.createElement("ul");
  for (const note of notes) {
    list.append(noteItem(note));
  }
  box.replaceChildren(list);
}

async function showSheet() {
  const request = ++state.request;
  say("editor-sheet-loading");
  const query = new URLSearchParams({ ...keyFields(state.course), layout: state.layout, rev: String(request), page: state.pageId });
  let answer;
  try {
    answer = await get(`api/preview?${query}`);
  } catch {
    lost();
    return;
  }
  if (answer.status === 409 && answer.data?.error === "superseded") return;
  if (request !== state.request) return;
  if (!answer.ok) {
    showBanner(typeof answer.data === "string" ? answer.data : t("editor-sheet-failed"));
    say("editor-sheet-failed");
    return;
  }
  clearBanner();
  const data = answer.data;
  const [before, boxBefore] = [state.shown, state.description?.id];
  state.svg = sheet.show($("sheet"), data.svg);
  state.shown = { course: keyText(data.sheet), layout: data.layout ?? "", revision: data.revision, sources: data.sources };
  state.elements = data.elements;
  state.description = data.description ?? null;
  state.pageMm = data.page_mm;
  state.numbers = data.numbers ?? [];
  state.conflicts = data.conflicts ?? [];
  numbers.renderConflicts(host, state.conflicts);
  if (state.info && state.treeLayout !== (state.shown.layout || state.layout)) renderTree();
  applyZoom();
  settle(before, boxBefore);
  refreshOutline();
  masks.redraw();
  renderNotes(data.notes);
  $("status-page").textContent = `${data.page_mm[0]} × ${data.page_mm[1]} mm`;
  $("status-scale").textContent = t("editor-status-scale-value", { scale: String(data.print_scale) });
  say("editor-sheet-drawn");
}

const sameSheet = (a, b) => a.course === b.course && a.layout === b.layout && a.sources === b.sources;

// Closes what belongs to the sheet that goes: the question where a number applies, the form of a number and the form of
// a control description. Each would write to a sheet that is no longer on screen.
function dropForms() {
  if ($("scope").open) $("scope").close("cancel");
  if ($("number-form") || $("description-form")) showProps([]);
  state.numberSelected = null;
}

// A new sheet is on screen in place of `before`, whose description box was `boxBefore`: nothing made on the old one
// may be sent for the new one, and the form of the selected element is that of the new sheet.
function settle(before, boxBefore) {
  const changed = !sameSheet(before, state.shown);
  if (changed) {
    dropForms();
    drag = null;
  }
  // The same sheet of a changed project may lie elsewhere on the page, and with it the line drawn on it.
  if (masks.active() && (changed || (masks.drawing() && before.revision !== state.shown.revision))) {
    const lost = masks.dirty() && !masks.sending();
    masks.stop();
    if (lost) showBanner(t("editor-mask-dropped"));
  }
  if (!changed) return;
  masks.refresh({ from: before.course, to: state.shown.course });
  if (!state.selected) return;
  const onCourse = before.course && state.selected.id === boxBefore;
  const id = (onCourse && state.description?.id) || state.selected.id;
  const owner = ownerOf(id) ?? null;
  if (!movable(id)) {
    unselect();
    showProps([]);
  } else if (isCourseDescription(id) || state.selected.layout !== owner || !$("props").querySelector("form")) {
    selectElement(id, owner);
  }
}

function unselect() {
  state.selected = null;
  state.treeApi?.setCurrent(null);
  if (state.svg) sheet.outline(state.svg, null);
}

// The element `id` of the layout `layout` (null: of the shared ones), as the project file has it.
function elementSpec(id, layout) {
  // The server leaves out a list that is empty.
  const list = (layout ? state.spec.layouts.find((l) => l.id === layout)?.elements : state.spec.shared) ?? [];
  return list.find((e) => e.id === id) ?? null;
}

// Where the element `id` lives for the sheet on screen: in the layout when the layout has it, else shared.
function ownerOf(id) {
  const layout = state.shown.layout || state.layout;
  return elementSpec(id, layout) ? layout : elementSpec(id, null) ? null : undefined;
}

// Whether `id` is the description box of the course on screen, as the preview names it: on a course sheet it
// belongs to the course's placement row, not to the layout, and it may have no element of its own.
function isCourseDescription(id) {
  return Boolean(state.shown.course && state.description && state.description.id === id);
}

// Whether an element of the sheet can be selected and moved: one of the project file, or the course's description box.
const movable = (id) => ownerOf(id) !== undefined || isCourseDescription(id);

// Marks the tree row of an element: the row under the layout on screen if there is one, else the shared row.
function markTreeElement(id, layout) {
  const own = `element:${encodeURIComponent(id)}@${encodeURIComponent(layout)}`;
  const rows = [...$("pane-tree").querySelectorAll("[data-key]")].map((li) => li.dataset.key);
  state.treeApi?.setCurrent(rows.includes(own) ? own : `element:${encodeURIComponent(id)}`);
}

// Selects the element: its form in the properties pane and its outline on the sheet.
function selectElement(id, layout) {
  const description = isCourseDescription(id);
  const spec = description ? null : elementSpec(id, layout);
  if (!description && !spec) return false;
  state.selected = { id, layout };
  markTreeElement(id, layout);
  const heading = t("editor-pick-element", { id });
  const hadFocus = $("props").contains(document.activeElement);
  if (description) {
    const key = keyFields(state.shown.course);
    const course = courseOf(state.info, state.shown.course);
    const applies = course ? appliesText(state.info, course) : "";
    $("props").replaceChildren(descriptionForm(state.description, applies, (body) => write("set_description_placement", { ...key, ...body })));
  } else {
    $("props").replaceChildren(elementForm(spec, layout, heading, (body) => write("set_element", body)));
  }
  // After Apply the form is built again; the keyboard stays in it.
  if (hadFocus) $("props").querySelector("button[type=submit]")?.focus();
  const found = state.elements.find((e) => e.id === id);
  if (state.svg) sheet.outline(state.svg, found ? found.rect_mm : null);
  return true;
}

// What lies at the point `at` of the sheet on screen, { kind, id }; null when the server refuses, or answers after
// another sheet was drawn.
async function hit(at) {
  const { shown } = state;
  const answer = await post("api/hit", { ...keyFields(shown.course), layout: shown.layout, x_mm: at.x, y_mm: at.y });
  return answer.ok && sameSheet(shown, state.shown) ? answer.data : null;
}

// The form of a control number of the sheet on screen; the arrow keys then move no element.
function editNumber(control) {
  // The project was read again without this course; the sheet that replaces it is on its way.
  if (!courseOf(state.info, state.shown.course)) return;
  state.selected = null;
  $("props").replaceChildren(numbers.numberForm(host, state.shown.course, control));
}

async function pick(at) {
  if (!state.svg) return;
  const picked = await hit(at);
  if (!picked) return;
  const { kind, id } = picked;
  if (!kind) {
    state.selected = null;
    state.treeApi?.setCurrent(null);
    sheet.outline(state.svg, null);
    showProps([[t("editor-pick-nothing"), ""]]);
    return;
  }
  const found = kind === "element" ? state.elements.find((e) => e.id === id) : null;
  if (kind === "element") {
    const owner = ownerOf(id);
    if (movable(id) && selectElement(id, owner ?? null)) return;
    sheet.outline(state.svg, found ? found.rect_mm : null);
    showProps([[t("editor-pick-footer"), ""]]);
    return;
  }
  state.selected = null;
  state.treeApi?.setCurrent(null);
  sheet.outline(state.svg, null);
  if (kind === "number" && state.shown.course) {
    editNumber(id);
    return;
  }
  showProps([[t(PICK_TEXTS[kind], { id }), ""]]);
}

// The smallest element of the sheet under the point, if it can be moved (the footer line cannot).
function elementAt(at) {
  let best = null;
  for (const element of state.elements) {
    const [x0, y0, x1, y1] = element.rect_mm;
    if (at.x < x0 || at.x > x1 || at.y < y0 || at.y > y1) continue;
    if (!movable(element.id)) continue;
    // The description box moves only on the sheet of the course's own layout.
    if (isCourseDescription(element.id) && !state.description.own_layout) continue;
    if (!best || (x1 - x0) * (y1 - y0) < (best.rect_mm[2] - best.rect_mm[0]) * (best.rect_mm[3] - best.rect_mm[1])) {
      best = element;
    }
  }
  return best;
}

// The number of a control within reach of the point, on a course sheet.
function numberAt(at) {
  if (!state.shown.course) return null;
  let best = null;
  for (const number of state.numbers) {
    const distance = Math.hypot(number.centre_mm[0] - at.x, number.centre_mm[1] - at.y);
    if (distance <= NUMBER_REACH_MM && (!best || distance < best.distance)) best = { ...number, distance };
  }
  return best;
}

// Asks where the correction applies, then sends the drop point; the server works out direction and gap.
async function dropNumber(number, at) {
  const { course, layout, sources } = state.shown;
  const scope = await numbers.askScope(state.info, course, number.control);
  if (!scope) {
    masks.redraw();
    return;
  }
  await write("numbers_accept", {
    ...keyFields(course),
    layout,
    control: number.control,
    scope,
    to_page_mm: [at.x, at.y],
    sources,
  });
  masks.redraw();
}

// The proposal of the check for one conflict, after the person said where it applies.
async function acceptProposal(conflict) {
  const { course, sources } = state.shown;
  const scope = await numbers.askScope(state.info, course, conflict.control);
  if (scope) await write("numbers_accept", { ...keyFields(course), control: conflict.control, scope, sources });
}

const snap = (value) => Math.round(value / SNAP_MM) * SNAP_MM;

// The shift `d` of a box from `lo` to `hi` on a page of length `size`, stopped at the edge it would cross (the server
// does the same for the description box).
function withinPage(lo, hi, size, d) {
  return d < 0 ? Math.max(d, Math.min(-lo, 0)) : Math.min(d, Math.max(size - hi, 0));
}

// Pointer on the sheet: a click selects through the server, a drag moves the element under the pointer. The outline
// follows the pointer; only the final position goes to the server, on pointer-up.
let drag = null;

function onPointerDown(event) {
  if (!state.svg || event.button !== 0) return;
  const at = sheet.pageMm(state.svg, event);
  $("sheet").focus();
  if (masks.active()) {
    drag = { start: at, tool: true };
    $("sheet").setPointerCapture(event.pointerId);
    return;
  }
  const candidate = elementAt(at);
  // A number that no element covers can be dragged to a new place.
  const number = candidate ? null : numberAt(at);
  drag = { start: at, candidate, number, moving: false, delta: [0, 0] };
  $("sheet").setPointerCapture(event.pointerId);
}

function onPointerMove(event) {
  if (!drag || !state.svg) return;
  const at = sheet.pageMm(state.svg, event);
  const [dx, dy] = [at.x - drag.start.x, at.y - drag.start.y];
  if (drag.tool) return;
  if (drag.number) {
    if (!drag.moving && Math.hypot(dx, dy) < DRAG_START_MM) return;
    drag.moving = true;
    sheet.draw(state.svg, { marks: [[at.x, at.y]], ring: true });
    return;
  }
  if (!drag.moving) {
    if (!drag.candidate || Math.hypot(dx, dy) < DRAG_START_MM) return;
    drag.moving = true;
  }
  const [x0, y0, x1, y1] = drag.candidate.rect_mm;
  drag.delta = [snap(dx), snap(dy)];
  if (isCourseDescription(drag.candidate.id)) {
    // The description box stops at the page edge, as the server will stop it.
    drag.delta = [withinPage(x0, x1, state.pageMm[0], drag.delta[0]), withinPage(y0, y1, state.pageMm[1], drag.delta[1])];
  }
  sheet.outline(state.svg, [x0 + drag.delta[0], y0 + drag.delta[1], x1 + drag.delta[0], y1 + drag.delta[1]]);
}

async function onPointerUp(event) {
  if (!drag) return;
  const finished = drag;
  drag = null;
  if (finished.tool) {
    const at = sheet.pageMm(state.svg, event);
    if (Math.hypot(at.x - finished.start.x, at.y - finished.start.y) < 1) await masks.click(at);
    return;
  }
  if (finished.number && finished.moving) {
    await dropNumber(finished.number, sheet.pageMm(state.svg, event));
    return;
  }
  if (!finished.moving) {
    await pick(sheet.pageMm(state.svg, event));
    return;
  }
  const [dx, dy] = finished.delta;
  const owner = ownerOf(finished.candidate.id) ?? null;
  if (dx === 0 && dy === 0) {
    sheet.outline(state.svg, finished.candidate.rect_mm);
    return;
  }
  state.selected = { id: finished.candidate.id, layout: owner };
  await moveElement(finished.candidate.id, dx, dy);
}

// Asks once per session before a shared element moves in every layout (a real dialog).
function confirmShared(id) {
  if (state.agreed.has(id)) return Promise.resolve(true);
  const dialog = $("confirm");
  $("confirm-body").textContent = t("editor-move-shared-body", { id });
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => {
      const ok = dialog.returnValue === "ok";
      if (ok) state.agreed.add(id);
      resolve(ok);
    }, { once: true });
    dialog.returnValue = "";
    dialog.showModal();
  });
}

// Sends a shift of the element. Shifts that arrive while one is on its way wait in order, each for the sheet it was
// made on; shifts of one element that follow each other are added up and sent as one. The control
// description of a course sheet fixes the course's own placement row at the shifted spot; every other element moves
// its anchor (a shared one in every layout, after asking).
async function moveElement(id, dx, dy) {
  const { course, sources } = state.shown;
  const layout = state.shown.layout || state.layout;
  const description = isCourseDescription(id);
  if (description && !state.description.own_layout) {
    // The row's anchor belongs to the page of the course's own layout.
    say(otherLayoutHint(state.description), true);
    return;
  }
  if (!description && ownerOf(id) === null && !(await confirmShared(id))) {
    await refresh();
    return;
  }
  const last = moves.waiting.at(-1);
  if (last && last.id === id && last.course === course && last.layout === layout && last.sources === sources) {
    last.dx += dx;
    last.dy += dy;
  } else {
    moves.waiting.push({ id, description, course, layout, sources, dx, dy });
  }
  if (moves.sending) return;
  moves.sending = true;
  try {
    while (moves.waiting.length) {
      const next = moves.waiting.shift();
      const shift = { layout: next.layout, dx_mm: next.dx, dy_mm: next.dy };
      if (next.description) await write("set_description_placement", { ...keyFields(next.course), ...shift, sources: next.sources });
      else await write("move_element", { id: next.id, ...shift });
    }
  } finally {
    moves.sending = false;
  }
}

// Asks before a half-drawn corridor line is thrown away (a real dialog); true when nothing is lost or the person agrees.
function leaveOk() {
  if (!masks.dirty()) return Promise.resolve(true);
  const dialog = $("leave");
  // The question is on screen already; a second one would throw.
  if (dialog.open) return Promise.resolve(false);
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => resolve(dialog.returnValue === "ok"), { once: true });
    dialog.returnValue = "";
    dialog.showModal();
  });
}

// Ends a mask mode, after asking when it holds work; false when the person keeps it.
async function endMaskMode() {
  if (!masks.active()) return true;
  if (!(await leaveOk())) return false;
  masks.stop();
  return true;
}

async function choose(course, layout) {
  if (!(await leaveOk())) {
    $("course-select").value = state.course;
    $("layout-select").value = state.layout;
    return;
  }
  if (course !== state.course || layout !== state.layout) {
    // Now, before the new sheet is drawn: nothing can be sent for the old one meanwhile.
    dropForms();
    if (masks.active()) masks.stop();
  }
  state.course = course;
  state.layout = layout;
  $("course-select").value = course;
  $("layout-select").value = layout;
  showSheet();
}

async function onSelect(key) {
  if (!(await endMaskMode())) return;
  propsFor(key);
  state.treeApi?.setCurrent(key);
  if (key.startsWith("layout:")) choose("", key.slice("layout:".length));
  else if (key.startsWith("assignment:")) {
    const { course } = assignmentAt(key);
    if (course) choose(keyText(course.key), course.layout);
  }
}

async function loadProject() {
  const answer = await get("api/project");
  if (!answer.ok) {
    showBanner(typeof answer.data === "string" ? answer.data : t("editor-status-lost"));
    return false;
  }
  const spec = await get("api/spec");
  if (!spec.ok) {
    showBanner(typeof spec.data === "string" ? spec.data : t("editor-status-lost"));
    return false;
  }
  state.info = answer.data;
  state.spec = spec.data;
  state.revision = answer.data.revision;
  state.sources = answer.data.sources;
  setHistory(answer.data.can_undo, answer.data.can_redo);
  document.documentElement.lang = answer.data.lang;
  $("status-project").textContent = answer.data.title;
  renderTree();
  return true;
}

// The tree, built again; it keeps the item the keyboard is on and the one selected.
function renderTree() {
  const tree = $("pane-tree");
  tree.dataset.treeLabel = t("editor-tree-label");
  state.treeLayout = state.shown.layout || state.layout;
  const groups = treeGroups();
  state.treeApi = buildTree(tree, groups, onSelect);
  // The tree component knows keys and labels only; the element kind picks the pictogram (ADR 0090).
  const kinds = new Map(groups.flatMap((g) => g.items.filter((i) => i.kind).map((i) => [i.key, i.kind])));
  for (const li of tree.querySelectorAll("[data-key]")) {
    if (kinds.has(li.dataset.key)) li.dataset.kind = kinds.get(li.dataset.key);
  }
}

async function start() {
  await loadTexts();
  state.texts = true;
  $("menu-done").addEventListener("click", close);
  exporter.setup(lost);
  $("menu-check").addEventListener("click", runCheck);
  $("menu-export-sheet").addEventListener("click", () => exportDialog("sheet"));
  // The same two actions as buttons in the toolbar, where the person is looking at the sheet.
  $("tool-check").addEventListener("click", runCheck);
  $("tool-export").addEventListener("click", () => exportDialog("sheet"));
  $("menu-export-all").addEventListener("click", () => exportDialog("all"));
  $("menu-export-single").addEventListener("click", () => exportDialog("single"));
  $("course-select").addEventListener("change", (e) => {
    const course = e.target.value;
    const known = courseOf(state.info, course);
    choose(course, known ? known.layout : state.layout);
  });
  $("layout-select").addEventListener("change", (e) => choose($("course-select").value, e.target.value));
  const surface = $("sheet");
  surface.addEventListener("pointerdown", onPointerDown);
  surface.addEventListener("pointermove", onPointerMove);
  surface.addEventListener("pointerup", onPointerUp);
  surface.addEventListener("pointercancel", () => {
    drag = null;
    if (state.selected) refreshOutline();
    masks.redraw();
  });
  surface.addEventListener("keydown", onSheetKey);
  document.addEventListener("keydown", onKey);
  addEventListener("resize", applyZoom);
  // The room for the sheet changes when notes come or go; the page is then fitted again.
  new ResizeObserver(applyZoom).observe($("sheet"));
  wireMenus();
  $("menu-undo").addEventListener("click", () => step("undo"));
  $("menu-redo").addEventListener("click", () => step("redo"));
  $("menu-zoom-in").addEventListener("click", () => zoomBy(1.25));
  $("menu-zoom-out").addEventListener("click", () => zoomBy(0.8));
  $("menu-zoom-fit").addEventListener("click", () => zoomTo(1));
  $("confirm-yes").addEventListener("click", () => $("confirm").close("ok"));
  $("confirm-no").addEventListener("click", () => $("confirm").close("cancel"));
  $("scope-layout").addEventListener("click", () => $("scope").close("layout_wide"));
  $("scope-sheet").addEventListener("click", () => $("scope").close("sheet"));
  $("scope-cancel").addEventListener("click", () => $("scope").close("cancel"));
  $("leave-yes").addEventListener("click", () => $("leave").close("ok"));
  $("leave-no").addEventListener("click", () => $("leave").close("cancel"));
  $("menu-mask-window").addEventListener("click", () => masks.start(host, "window"));
  $("menu-mask-corridor").addEventListener("click", () => masks.start(host, "corridor"));
  $("sheet").addEventListener("dblclick", () => masks.doubleClick());
  addEventListener("beforeunload", (event) => {
    if (masks.dirty()) {
      event.preventDefault();
      event.returnValue = "";
    }
  });
  await begin();
}

// The project slot answers 409 { start: true } while the program waits for the start view; then the person
// creates or opens a project there, and the editor starts as usual.
async function begin() {
  const answer = await get("api/project");
  if (answer.status === 409 && answer.data?.start) {
    startView.show({ onStarted: openEditor });
    return;
  }
  await openEditor();
}

async function openEditor() {
  if (!(await loadProject())) return;
  const first = state.info.courses[0];
  state.course = first ? keyText(first.key) : "";
  state.layout = first ? first.layout : (state.info.layouts[0]?.id ?? "");
  fillSelects();
  say("editor-status-ready");
  await showSheet();
  state.timer = setInterval(poll, POLL_MS);
  addEventListener("focus", poll);
}

// The project file may change under the page (a text editor, an MCP session): the page says so and reads it again
// when the person asks. Another changed file (map, courses, a logo) only draws the sheet again.
async function poll() {
  if (state.closed || state.writing || document.hidden) return;
  const known = state.revision;
  try {
    const answer = await get("api/revision");
    state.misses = 0;
    if (!answer.ok || state.writing || state.revision !== known) return;
    setHistory(answer.data.can_undo, answer.data.can_redo);
    if (answer.data.revision !== known) {
      if (state.notified !== answer.data.revision) {
        state.notified = answer.data.revision;
        conflict(t("editor-changed-outside"));
      }
    } else if (answer.data.sources !== state.sources) {
      await reload();
    }
  } catch {
    // The server did not answer. One miss can be a busy machine; the second in a row means it has ended
    // (Ctrl+C, a closed terminal) or the connection is gone.
    state.misses += 1;
    if (state.misses >= 2) lost();
    return;
  }
}

// The server is gone: say so, once, stop asking, and offer to load the page again (the editor may be running
// again at the same address).
function lost() {
  if (state.lost) return;
  state.lost = true;
  state.closed = true;
  clearInterval(state.timer);
  say("editor-status-lost");
  showBanner(t("editor-status-lost"));
  const box = document.querySelector("#banner .banner-box");
  if (!box) return;
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = t("editor-reload");
  button.addEventListener("click", () => location.reload());
  box.insertBefore(button, box.lastElementChild);
}

// A banner with the words and a button that reads the project file again.
function conflict(text) {
  showBanner(text);
  const box = document.querySelector("#banner .banner-box");
  if (!box) return;
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = t("editor-reload");
  button.addEventListener("click", async () => {
    clearBanner();
    await reload();
  });
  box.insertBefore(button, box.lastElementChild);
}

function setHistory(canUndo, canRedo) {
  state.canUndo = Boolean(canUndo);
  state.canRedo = Boolean(canRedo);
  $("menu-undo").disabled = !state.canUndo;
  $("menu-redo").disabled = !state.canRedo;
}

// The project and the sheet again, keeping the choice of course, layout and element where they still exist.
async function refresh() {
  if (!(await loadProject())) return;
  const info = state.info;
  if (state.course && !courseOf(info, state.course)) state.course = "";
  if (!info.layouts.some((l) => l.id === state.layout)) state.layout = info.layouts[0]?.id ?? "";
  fillSelects();
  await showSheet();
  if ($("mask-form") && !info.masks.some((m) => m.id === $("mask-form").dataset.mask)) showProps([]);
  masks.refresh();
  if (state.selected && !selectElement(state.selected.id, state.selected.layout)) {
    state.selected = null;
    showProps([]);
  }
}

// What the last click on the frames button did, in words.
let framesMessage = null;

// The paper frames of the map as layouts (ADR 0079): a button and, after a click, what it did.
function framesSection() {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = t("editor-frames-button");
  const hint = document.createElement("p");
  hint.className = "hint";
  hint.textContent = framesMessage ?? t("editor-frames-hint");
  button.addEventListener("click", async () => {
    if (state.writing) return;
    state.writing = true;
    try {
      const answer = await post("api/op/add_frame_layouts", {}, state.revision);
      const result = answer.ok ? answer.data.result : null;
      if (result) {
        // Kept for the next time the form is built: a refresh after the write may build it again.
        framesMessage =
          result.found === 0
            ? t("editor-frames-none")
            : t("editor-frames-result", {
                added: result.added.length,
                layouts: result.added.map((l) => l.id).join(", "),
                found: result.found,
              });
        hint.textContent = framesMessage;
      }
      await afterWrite(answer, "editor-status-changed");
      hint.textContent = framesMessage ?? hint.textContent;
    } catch {
      lost();
    } finally {
      state.writing = false;
    }
  });
  const section = document.createElement("section");
  section.append(button, hint);
  return section;
}

// One change: `POST api/op/{name}` with the revision the page last saw. Returns whether it was made.
async function write(name, body) {
  state.writing = true;
  try {
    const answer = await post(`api/op/${name}`, body, state.revision);
    return await afterWrite(answer, "editor-status-changed");
  } catch {
    lost();
    return false;
  } finally {
    state.writing = false;
  }
}

// Undo or redo of the last change.
async function step(which) {
  // No project is open while the start view shows.
  if (document.body.classList.contains("starting")) return;
  if (state.writing) return;
  // The sheet changes under a half-drawn line, so it is thrown away, after asking.
  if (!(await leaveOk())) return;
  if (masks.dirty()) masks.cancel();
  state.writing = true;
  try {
    const answer = await post(`api/${which}`, {}, state.revision);
    return await afterWrite(answer, which === "undo" ? "editor-status-undone" : "editor-status-redone");
  } catch {
    lost();
    return false;
  } finally {
    state.writing = false;
  }
}

async function afterWrite(answer, saidId) {
  if (answer.ok) {
    clearBanner();
    state.revision = answer.data.revision;
    setHistory(answer.data.can_undo, answer.data.can_redo);
    await refresh();
    say(saidId);
    return true;
  }
  if (answer.status === 409 && answer.data.sources !== undefined) {
    // The sheet on screen was drawn from other files: nothing was written, and moves still waiting were
    // made on that sheet too.
    moves.waiting = moves.waiting.filter((move) => !move.description);
    await refresh();
    showBanner(answer.data.error);
    say("editor-status-refused");
    return false;
  }
  if (answer.status === 409) {
    // The file is not the one the page saw: say so, and read it again on the person's word.
    state.notified = answer.data.revision;
    conflict(answer.data.error);
  } else {
    showBanner(typeof answer.data === "string" ? answer.data : t("editor-status-refused"));
    say("editor-status-refused");
  }
  const revision = await get("api/revision");
  if (revision.ok) setHistory(revision.data.can_undo, revision.data.can_redo);
  await refreshOutline();
  return false;
}

// The outline of the selected element on the freshly drawn sheet (or none).
function refreshOutline() {
  if (!state.svg) return;
  const found = state.selected ? state.elements.find((e) => e.id === state.selected.id) : null;
  sheet.outline(state.svg, found ? found.rect_mm : null);
}

// The menu bar: one drop-down is open at a time. Opening one closes the others; a click elsewhere, a click on an
// entry and Escape close it (a <details> does none of that by itself).
function wireMenus() {
  const menus = [...document.querySelectorAll("details.menu")];
  const closeAll = (except = null) => {
    for (const menu of menus) if (menu !== except) menu.open = false;
  };
  for (const menu of menus) {
    menu.addEventListener("toggle", () => {
      if (menu.open) closeAll(menu);
    });
    menu.addEventListener("click", (event) => {
      if (event.target.closest("summary")) closeAll(menu);
      else if (event.target.closest("button")) menu.open = false;
    });
  }
  document.addEventListener("click", (event) => {
    if (!event.target.closest("details.menu")) closeAll();
  });
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    const open = menus.find((menu) => menu.open);
    if (!open) return;
    open.open = false;
    open.querySelector("summary")?.focus();
  });
}

function applyZoom() {
  if (state.svg) sheet.setZoom($("sheet"), state.svg, state.zoom);
}

function zoomTo(zoom) {
  state.zoom = Math.min(8, Math.max(0.25, zoom));
  applyZoom();
}

const zoomBy = (factor) => zoomTo(state.zoom * factor);

// Keys everywhere on the page: undo and redo, except where a field takes them for its own text.
function onKey(event) {
  if (document.body.classList.contains("starting")) return;
  if (event.key === "Escape" && masks.active() && !$("leave").open && !$("scope").open) {
    event.preventDefault();
    masks.cancel();
    return;
  }
  if (event.key === "Escape" && state.selected && !masks.active()) {
    // Nothing selected: the arrow keys pan the sheet again.
    event.preventDefault();
    state.selected = null;
    sheet.outline(state.svg, null);
    showProps([]);
    return;
  }
  const field = event.target instanceof HTMLElement && event.target.closest("input, textarea, select");
  if (field || !(event.ctrlKey || event.metaKey) || event.altKey) return;
  if (event.key.toLowerCase() === "z") {
    event.preventDefault();
    step(event.shiftKey ? "redo" : "undo");
  } else if (event.key.toLowerCase() === "y") {
    event.preventDefault();
    step("redo");
  }
}

// Selects the next (or previous) element of the sheet that can be moved, in the order the sheet lists them.
function nextElement(direction) {
  const list = state.elements.filter((e) => movable(e.id));
  if (!list.length) return;
  const at = list.findIndex((e) => e.id === state.selected?.id);
  const next = list[(at + direction + list.length) % list.length];
  if (selectElement(next.id, ownerOf(next.id) ?? null)) say(t("editor-pick-element", { id: next.id }), true);
}

// Selects the next (or previous) control number of the sheet and opens its form: the keyboard route to any number,
// with or without a conflict.
function nextNumber(direction) {
  if (!state.shown.course || !state.numbers.length) {
    say("editor-numbers-none");
    return;
  }
  const at = state.numbers.findIndex((n) => n.control === state.numberSelected);
  const next = state.numbers[(at + direction + state.numbers.length) % state.numbers.length];
  state.numberSelected = next.control;
  const [x, y] = next.centre_mm;
  sheet.outline(state.svg, [x - 2.5, y - 2.5, x + 2.5, y + 2.5]);
  editNumber(next.control);
  say(t("editor-pick-number", { id: next.control }), true);
}

// Keys on the focused sheet: arrows move the selected element, whatever its kind, by SNAP_MM (JUMP_MM with Shift),
// else they pan; N and Shift+N select the next and previous element, M and Shift+M the next and previous control
// number; + and - zoom, 0 fits the page. Drawing on the map is mouse only.
function onSheetKey(event) {
  if (document.body.classList.contains("starting")) return;
  if (event.ctrlKey || event.metaKey || event.altKey) return;
  const arrows = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
  const arrow = arrows[event.key];
  if (arrow) {
    event.preventDefault();
    if (state.selected) {
      const step = event.shiftKey ? JUMP_MM : SNAP_MM;
      moveElement(state.selected.id, arrow[0] * step, arrow[1] * step);
    } else {
      $("sheet").scrollBy(arrow[0] * 60, arrow[1] * 60);
    }
  } else if (masks.active() && /^[nm]$/i.test(event.key)) {
    // The form of the mask mode stays in the pane.
    event.preventDefault();
  } else if (event.key === "n" || event.key === "N") {
    event.preventDefault();
    nextElement(event.shiftKey ? -1 : 1);
  } else if (event.key === "m" || event.key === "M") {
    event.preventDefault();
    nextNumber(event.shiftKey ? -1 : 1);
  } else if (event.key === "+" || event.key === "=") {
    event.preventDefault();
    zoomBy(1.25);
  } else if (event.key === "-") {
    event.preventDefault();
    zoomBy(0.8);
  } else if (event.key === "0") {
    event.preventDefault();
    zoomTo(1);
  }
}

async function reload() {
  state.notified = null;
  await refresh();
  say("editor-status-reloaded");
}

// The notes of every sheet, as `check_project` gives them, in the notes pane until the next sheet is drawn.
async function runCheck() {
  const failed = await exporter.check($("notices"));
  if (failed) showBanner(failed);
  else clearBanner();
}

// Opens the export dialog for this sheet, for all sheets, or for all courses as one PDF.
function exportDialog(kind) {
  const course = state.shown.course || state.course;
  const layout = state.shown.layout || state.layout;
  if (kind === "sheet") {
    const body = course ? { sheets: [keyFields(course)] } : { layouts: [layout] };
    const known = courseOf(state.info, course);
    exporter.open(t("editor-export-what-sheet", { name: known ? sheetLabel(state.info, known) : layout }), body);
  } else if (kind === "single") {
    exporter.open(t("editor-export-what-single"), { single_file: true });
  } else {
    exporter.open(t("editor-export-what-all"), {});
  }
}

// Ends the server; the page then has nothing left to ask.
// After Done the server is gone: replace the editor by a page that says so, instead of leaving a live-looking
// editor that no longer answers. It reuses the start page's frame.
function showClosed() {
  document.body.classList.add("starting");
  $("start-view").hidden = false;
  document.querySelector("#start-view h1").textContent = t("editor-closed-heading");
  const text = document.createElement("p");
  text.textContent = t("editor-status-closed");
  $("start-body").replaceChildren(text);
}

async function close() {
  if (!(await leaveOk())) return;
  try {
    const answer = await post("api/done");
    if (answer.ok) {
      state.closed = true;
      showClosed();
    }
    say(answer.ok ? "editor-status-closed" : "editor-status-lost");
  } catch {
    say("editor-status-lost");
  }
}

start().catch(() => {
  if (state.texts) say("editor-status-lost");
  else $("status-message").textContent = "The editor page could not start.";
});
