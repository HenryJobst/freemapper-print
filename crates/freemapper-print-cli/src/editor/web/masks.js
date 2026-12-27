// Masks: the window mode (click the numbers of the controls that get a window), the corridor mode (click the points
// of a line, double-click ends it) and the assignment of a mask to a course. Drawing is mouse only; every action
// also has fields, so a keyboard needs no mouse: type the controls as codes or places, type the points as text.
// The server does the work (`mask_window`, `mask_corridor`, `assign_mask`); nothing here decides a rule.
import { t } from "../suite/texts.js";
import * as sheet from "./sheet.js";
import { appliesText, courseOf, keyFields, keyText, maskSetting, sheetLabel } from "./keys.js";
import { make, row, select, numberInput, read, fail, clear } from "./forms.js";

// The state of the mode on screen. `points` is the corridor line drawn so far, in page mm (y down) of the sheet on
// screen; the page ends the mode when it shows another one. `sending`: the work is on its way to the server.
const tool = { mode: null, points: [], host: null, form: null, sending: false };

// The course select and hint of the form in the pane: { host, hint, course, update }.
let shown = null;

export const active = () => tool.mode !== null;

// The mode holds work not yet sent: a corridor line half drawn, or controls chosen for a window mask. Leaving
// would lose it.
export const dirty = () =>
  (tool.mode === "corridor" && tool.points.length > 0) ||
  (tool.mode === "window" && codesOf(tool.form.controls.input).length > 0);

// A line is drawn on the sheet and not on its way yet: another page layout puts its points elsewhere on the map.
export const drawing = () => tool.mode === "corridor" && tool.points.length > 0 && !tool.sending;
export const sending = () => tool.sending;

function courseOptions(host, withNone) {
  const options = host.info().courses.map((c) => [keyText(c.key), sheetLabel(host.info(), c)]);
  return withNone ? [["", t("editor-mask-no-course")], ...options] : options;
}

// Below the course select: which sheets the change reaches, and which mask a part prints with now. `labels` are the texts
// of the form that name the course, each { node, course, part } with the two text ids. [`refresh`] writes it
// again.
function partHint(host, course, labels) {
  const hint = make("p", { class: "hint", id: "mask-part", role: "status", "aria-live": "polite" });
  const set = () => {
    const key = keyFields(course.input.value);
    for (const { node, course: ofCourse, part } of labels) node.textContent = t(key.part ? part : ofCourse);
    const known = courseOf(host.info(), course.input.value);
    const said = known ? [appliesText(host.info(), known)] : [];
    const { mask, own } = maskSetting(host.info(), key);
    if (key.part) {
      said.push(
        own
          ? t(mask ? "editor-part-mask-own" : "editor-part-mask-off", { mask: mask ?? "" })
          : t(mask ? "editor-part-mask-inherited" : "editor-part-mask-none", { mask: mask ?? "" }),
      );
    }
    // Without a mask the white-out areas of the course file count, as the server lists them.
    if (known && !mask && known.masks.length) said.push(t("editor-mask-white-outs", { masks: known.masks.join(", ") }));
    hint.textContent = said.filter(Boolean).join(" ");
    hint.hidden = !hint.textContent;
  };
  course.input.addEventListener("change", set);
  set();
  shown = { host, hint, course, update: set };
  return { hint };
}

// The project was read again: the form in the pane lists the courses there are now and says what holds now. With
// `follow`, { from, to } as key texts, a mask pane that was for the sheet `from` is for `to`, the one on screen now.
export function refresh(follow = null) {
  if (!shown?.hint.isConnected) return;
  const { host, course, update } = shown;
  const now = course.input.value;
  const withNone = course.input.options[0]?.value === "";
  course.input.replaceChildren(...select(courseOptions(host, withNone), "").childNodes);
  const wanted = follow && follow.to && now === follow.from ? follow.to : now;
  course.input.value = wanted === "" || courseOf(host.info(), wanted) ? wanted : host.course();
  update();
}

const assignLabel = (assign) => [
  { node: assign.row.querySelector("label"), course: "editor-mask-assign", part: "editor-mask-assign-part" },
];

// A course or part whose row has a mask setting keeps it: the program never replaces one, so assigning is off then.
function assignDefault(host, course, box) {
  const set = () => {
    const taken = course.input.value && maskSetting(host.info(), keyFields(course.input.value)).own;
    box.input.checked = !taken && Boolean(course.input.value);
  };
  course.input.addEventListener("change", set);
  set();
}

// The codes in the controls field, as a list.
function codesOf(input) {
  return input.value.split(",").map((code) => code.trim()).filter(Boolean);
}

// The marks on the sheet: the controls of the window mask, or the corridor line, drawn over the preview.
export function redraw() {
  const svg = tool.host?.svg();
  if (!svg) return;
  if (tool.mode === "window") {
    const chosen = new Set(codesOf(tool.form.controls.input));
    const marks = tool.host.numbers().filter((n) => chosen.has(n.control)).map((n) => n.centre_mm);
    sheet.draw(svg, { marks, ring: true });
  } else if (tool.mode === "corridor") {
    sheet.draw(svg, { line: tool.points, marks: tool.points });
  } else {
    sheet.draw(svg, {});
  }
}

function hint() {
  return make("p", { class: "hint", text: t("editor-mask-draw-hint") });
}

function buttons(...nodes) {
  return make("div", { class: "dialog-buttons" }, nodes);
}

// Sends the work of the mode, which ends when the server takes it.
async function send(name, body) {
  const { host, form } = tool;
  tool.sending = true;
  try {
    // Another mode may have started, or the sheet may have changed and ended this one.
    if ((await host.write(name, body)) && tool.form === form) stop();
  } finally {
    tool.sending = false;
  }
}

// Ends the mode and empties the panel.
export function stop() {
  tool.mode = null;
  tool.points = [];
  tool.form = null;
  const host = tool.host;
  tool.host = null;
  if (host) {
    host.clearProps();
    const svg = host.svg();
    if (svg) sheet.draw(svg, {});
  }
}

function windowForm(host) {
  const course = row(t("editor-field-course"), select(courseOptions(host, false), host.course()));
  const controls = row(t("editor-mask-controls"), make("input", { type: "text", autocomplete: "off" }));
  const controlsHint = make("p", { class: "hint", text: t("editor-mask-controls-hint") });
  const radius = row(t("editor-mask-radius"), numberInput(""));
  radius.input.placeholder = "15";
  const radiusFor = row(t("editor-mask-radius-for"), make("input", { type: "text", autocomplete: "off" }));
  const gap = row(t("editor-mask-gap"), numberInput(""));
  gap.input.placeholder = "3";
  const noStart = row(t("editor-mask-no-start"), make("input", { type: "checkbox" }));
  const noFinish = row(t("editor-mask-no-finish"), make("input", { type: "checkbox" }));
  const id = row(t("editor-mask-id"), make("input", { type: "text", autocomplete: "off" }));
  const assign = row(t("editor-mask-assign"), make("input", { type: "checkbox", checked: true }));
  assignDefault(host, course, assign);
  const { hint: part } = partHint(host, course, assignLabel(assign));
  controls.input.addEventListener("input", redraw);
  const fields = [radius, gap];
  const form = make("form", { class: "props-form", novalidate: true }, [
    make("h3", { text: t("editor-mask-window-heading") }),
    hint(),
    course.row,
    part,
    controls.row,
    controlsHint,
    radius.row,
    radiusFor.row,
    gap.row,
    noStart.row,
    noFinish.row,
    id.row,
    assign.row,
    buttons(
      make("button", { type: "submit", text: t("editor-mask-window-add") }),
      make("button", { type: "button", id: "mask-stop", text: t("editor-mask-stop") }),
    ),
  ]);
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    clear(fields);
    const body = { ...keyFields(course.input.value), assign: assign.input.checked, sources: host.sources() };
    if (controls.input.value.trim()) body.controls = controls.input.value.trim();
    const mm = read(radius.input);
    if (mm !== null && !Number.isFinite(mm)) return fail(radius, t("editor-form-number-error"));
    if (mm !== null) body.radius = mm;
    const own = radiusFor.input.value.split(",").map((item) => item.trim()).filter(Boolean);
    if (own.length) body.radius_for = own;
    const gapMm = read(gap.input);
    if (gapMm !== null && !Number.isFinite(gapMm)) return fail(gap, t("editor-form-number-error"));
    if (gapMm !== null) body.gap = gapMm;
    if (noStart.input.checked) body.no_start = true;
    if (noFinish.input.checked) body.no_finish = true;
    if (id.input.value.trim()) body.id = id.input.value.trim();
    await send("mask_window", body);
  });
  form.querySelector("#mask-stop").addEventListener("click", stop);
  tool.form = { controls };
  return form;
}

// The points of a line in the points field, one `x,y` per point as the server reads them.
function corridorForm(host) {
  const course = row(t("editor-field-course"), select(courseOptions(host, true), host.course()));
  const typed = row(t("editor-mask-points"), make("textarea", { rows: 3 }));
  typed.input.placeholder = "10,-20;40,-25;70,-20";
  const typedHint = make("p", { class: "hint", text: t("editor-mask-points-hint") });
  const status = make("p", { class: "hint", id: "corridor-status", role: "status", "aria-live": "polite" });
  const width = row(t("editor-mask-width"), numberInput(""));
  width.input.placeholder = "10";
  const id = row(t("editor-mask-id"), make("input", { type: "text", autocomplete: "off" }));
  const assign = row(t("editor-mask-assign"), make("input", { type: "checkbox", checked: true }));
  assignDefault(host, course, assign);
  const { hint: part } = partHint(host, course, assignLabel(assign));
  const form = make("form", { class: "props-form", novalidate: true }, [
    make("h3", { text: t("editor-mask-corridor-heading") }),
    hint(),
    status,
    course.row,
    part,
    typed.row,
    typedHint,
    width.row,
    id.row,
    assign.row,
    buttons(
      make("button", { type: "submit", text: t("editor-mask-corridor-add") }),
      make("button", { type: "button", id: "corridor-discard", text: t("editor-mask-discard") }),
      make("button", { type: "button", id: "mask-stop", text: t("editor-mask-stop") }),
    ),
  ]);
  const count = () => {
    status.textContent = t("editor-mask-points-drawn", { n: String(tool.points.length) });
  };
  count();
  const submit = async () => {
    clear([typed, width]);
    const text = typed.input.value.trim();
    const body = keyFields(course.input.value);
    if (text) body.points = text;
    else if (tool.points.length >= 2) {
      // The points belong to the sheet on screen, whichever course the corridor is for.
      body.page_points_mm = tool.points;
      body.drawn_on = host.sheetOnScreen();
    } else return fail(typed, t("editor-mask-points-error"));
    const mm = read(width.input);
    if (mm !== null && !Number.isFinite(mm)) return fail(width, t("editor-form-number-error"));
    if (mm !== null) body.width = mm;
    if (id.input.value.trim()) body.id = id.input.value.trim();
    body.assign = assign.input.checked && Boolean(body.course);
    await send("mask_corridor", body);
  };
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    submit();
  });
  form.querySelector("#corridor-discard").addEventListener("click", () => {
    tool.points = [];
    count();
    redraw();
  });
  form.querySelector("#mask-stop").addEventListener("click", () => host.leave().then((ok) => ok && stop()));
  tool.form = { count, submit };
  return form;
}

// Opens the mode `mode` (`window` or `corridor`) after the half-drawn line of the one before is dealt with.
export async function start(host, mode) {
  if (tool.mode && !(await host.leave())) return;
  if (tool.mode) stop();
  if (!host.info().courses.length && mode === "window") {
    host.say("editor-mask-needs-courses");
    return;
  }
  tool.mode = mode;
  tool.host = host;
  tool.points = [];
  host.unselect();
  const form = mode === "window" ? windowForm(host) : corridorForm(host);
  host.showProps(form);
  form.querySelector("input, select, textarea")?.focus();
  redraw();
}

// A click of the mouse on the sheet at `at` (page mm).
export async function click(at) {
  if (tool.mode === "window") {
    const { form } = tool;
    const answer = await tool.host.pick(at);
    if (tool.form !== form) return;
    if (answer?.kind !== "number") {
      tool.host.say("editor-mask-click-number");
      return;
    }
    const input = tool.form.controls.input;
    const codes = codesOf(input);
    const at2 = codes.indexOf(answer.id);
    if (at2 >= 0) codes.splice(at2, 1);
    else codes.push(answer.id);
    input.value = codes.join(",");
    redraw();
  } else if (tool.mode === "corridor") {
    const round = (v) => Math.round(v * 100) / 100;
    tool.points.push([round(at.x), round(at.y)]);
    tool.form.count();
    redraw();
  }
}

// A double-click ends the line and makes the mask. The browser sends two clicks before it, so the second one added
// the last point a second time.
export function doubleClick() {
  if (tool.mode !== "corridor") return;
  tool.points.pop();
  tool.form.count();
  redraw();
  if (tool.points.length >= 2) tool.form.submit();
}

// Escape: the line drawn so far goes; with none, the mode ends.
export function cancel() {
  if (tool.mode === "corridor" && tool.points.length) {
    tool.points = [];
    tool.form.count();
    redraw();
  } else if (tool.mode) stop();
}

// The panel of a mask in the tree: the course that prints with it, or none.
export function assignForm(host, mask) {
  const course = row(t("editor-field-course"), select(courseOptions(host, false), host.course()));
  if (!host.info().courses.length) return null;
  const assign = make("button", { type: "submit" });
  const unassign = make("button", { type: "button", id: "mask-unassign" });
  const { hint } = partHint(host, course, [
    { node: assign, course: "editor-mask-assign-button", part: "editor-mask-assign-button-part" },
    { node: unassign, course: "editor-mask-unassign", part: "editor-mask-unassign-part" },
  ]);
  // The form stays open after a change; `refresh` makes it say what holds then.
  const write = (body) => host.write("assign_mask", { ...keyFields(course.input.value), ...body });
  const form = make("form", { class: "props-form", id: "mask-form", novalidate: true }, [
    make("h3", { text: t("editor-mask-assign-heading", { id: mask.id }) }),
    course.row,
    hint,
    buttons(assign, unassign),
  ]);
  form.dataset.mask = mask.id;
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    write({ mask: mask.id });
  });
  unassign.addEventListener("click", () => write({}));
  return form;
}
