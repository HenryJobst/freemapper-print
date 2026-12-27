// Control numbers: the conflicts of the sheet with their proposal, the form for a position of your own, and the
// question where a correction applies (the whole layout or this sheet). A number is moved by dragging it on the sheet
// (app.js) or through the form. The server turns a drop point into direction and gap and refuses what the rules refuse.
import { t } from "../suite/texts.js";
import { appliesText, courseOf, keyFields, scopeLabels, sheetLabel } from "./keys.js";
import { make, row, select, numberInput, read, fail, clear } from "./forms.js";

// Which number of which sheet (a course of `api/project`) is meant.
const about = (info, sheet, control) => t("editor-scope-body", { control, sheet: sheetLabel(info, sheet) });

// Asks where a correction made on the sheet with the key text `course` applies: resolves to `layout_wide`, `sheet` or
// null.
export function askScope(info, course, control) {
  const dialog = document.getElementById("scope");
  const sheet = courseOf(info, course);
  if (!sheet) return Promise.resolve(null);
  const labels = scopeLabels(info, sheet);
  document.getElementById("scope-body").textContent = about(info, sheet, control);
  document.getElementById("scope-layout").textContent = labels.layout;
  document.getElementById("scope-sheet").textContent = labels.sheet;
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => resolve(dialog.returnValue === "cancel" ? null : dialog.returnValue || null), { once: true });
    dialog.returnValue = "";
    dialog.showModal();
  });
}

// The list of numbers in conflict, with the proposal of the check one button away.
export function renderConflicts(host, conflicts) {
  const box = document.getElementById("conflicts-pane");
  const list = document.getElementById("conflicts");
  box.hidden = conflicts.length === 0;
  list.replaceChildren();
  for (const conflict of conflicts) {
    const buttons = make("div", { class: "dialog-buttons" });
    if (conflict.searched) {
      const accept = make("button", { type: "button", text: t("editor-number-accept") });
      accept.addEventListener("click", () => host.acceptProposal(conflict));
      buttons.append(accept);
    }
    const own = make("button", { type: "button", text: t("editor-number-own") });
    own.addEventListener("click", () => host.editNumber(conflict.control));
    buttons.append(own);
    list.append(make("li", {}, [make("span", { text: conflict.message }), buttons]));
  }
}

// The form for a direction and a gap of your own on the sheet with the key text `course`: the keyboard route of a drag.
// The page takes the form away when another sheet is shown.
export function numberForm(host, course, control) {
  const info = host.info();
  const sheet = courseOf(info, course);
  const sources = host.sources();
  const labels = scopeLabels(info, sheet);
  const scope = row(t("editor-scope-label"), select([["layout_wide", labels.layout], ["sheet", labels.sheet]], "sheet"));
  // The sentence is about the rows of the course, so it does not hold for a correction of the whole layout.
  const applies = make("p", { class: "hint", text: appliesText(info, sheet) });
  const showApplies = () => {
    applies.hidden = scope.input.value !== "sheet" || !applies.textContent;
  };
  scope.input.addEventListener("change", showApplies);
  showApplies();
  const direction = row(t("editor-number-direction"), numberInput(""));
  const gap = row(t("editor-number-gap"), numberInput(""));
  const fields = [direction, gap];
  const form = make("form", { class: "props-form", id: "number-form", novalidate: true }, [
    make("h3", { text: t("editor-pick-number", { id: control }) }),
    make("p", { class: "hint", text: about(info, sheet, control) }),
    make("p", { class: "hint", text: t("editor-number-hint") }),
    scope.row,
    applies,
    direction.row,
    gap.row,
    make("div", { class: "dialog-buttons" }, [make("button", { type: "submit", text: t("editor-number-set") })]),
  ]);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    clear(fields);
    const [d, g] = [read(direction.input), read(gap.input)];
    if (d === null || !Number.isFinite(d)) return fail(direction, t("editor-form-number-error"));
    if (g === null || !Number.isFinite(g)) return fail(gap, t("editor-form-number-error"));
    host.write("numbers_accept", { ...keyFields(course), control, scope: scope.input.value, direction: d, gap: g, sources });
  });
  return form;
}
