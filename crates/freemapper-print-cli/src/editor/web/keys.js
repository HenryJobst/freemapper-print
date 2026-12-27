// The course sheets by key. A printed name can stand for two sheets (part 2 of `Wechsel` and a course `Wechsel-2`),
// so the page asks the server for { course, code, part, twin }, as `api/project` lists it for each course. In the
// selects and in the state of the page a key is one text, empty for no course.
import { t } from "../suite/texts.js";

export const keyText = (key) => (key ? JSON.stringify([key.course, key.code ?? null, key.part ?? null, key.twin ?? 0]) : "");

// The fields of a request for the sheet of a key text; none without a course.
export function keyFields(text) {
  if (!text) return {};
  const [course, code, part, twin] = JSON.parse(text);
  const fields = { course };
  if (code !== null) fields.code = code;
  if (part !== null) fields.part = part;
  if (twin) fields.twin = twin;
  return fields;
}

// The course of `api/project` with this key text.
export const courseOf = (info, text) => info.courses.find((c) => keyText(c.key) === text) ?? null;

// The sheets of `sheets` ({ name, key }) that only their place in the course file tells apart from `sheet`, and `sheet`
// itself. The name counts too: a check does not give the code of a variation, only its name does.
const namesakes = (sheets, sheet) =>
  sheets.filter((s) => s.name === sheet.name && ["course", "code", "part"].every((field) => (s.key[field] ?? null) === (sheet.key[field] ?? null)));

// The printed name of a sheet of the list `sheets`, each { name, key }. A name that another sheet has too says more: of
// which course it is a part or a variation, and for courses of one name its number among them in course file order.
export function labelOf(sheets, sheet) {
  const { course, code, part } = sheet.key;
  const twins = namesakes(sheets, sheet);
  let name = sheet.name;
  if (sheets.filter((s) => s.name === name).length > twins.length) {
    if (part) name = t("editor-sheet-part", { name, part: String(part), course });
    else if (code) name = t("editor-sheet-variation", { name, code, course });
  }
  return twins.length > 1 ? t("editor-sheet-twin", { name, n: String(twins.indexOf(sheet) + 1) }) : name;
}

export const sheetLabel = (info, course) => labelOf(info.courses, course);

// Whether another course of the same name prints a sheet that the project rows of `sheet` count for too. The rows of a
// whole course count for the parts of the other one. The variations of a course share its rows and are one course, but a
// plain course of the same name is another. The same rule as `shared` in `LoadedCourses::sheet_rows`.
const sharesRows = (info, sheet) => {
  const { course, code, part } = sheet.key;
  return info.courses.some((s) => s !== sheet && s.key.course === course && (!part || s.key.part === part) && !(code && s.key.code));
};

// Which sheets a change to the project rows of `sheet` (a course of `api/project`) reaches besides the one on screen: a
// sentence, or none for a course that prints whole on one sheet.
export function appliesText(info, sheet) {
  const { course, code, part } = sheet.key;
  const shared = sharesRows(info, sheet);
  const said = [];
  if (code) said.push(t(part ? "editor-part-applies-variations" : "editor-applies-variations", { part: String(part ?? ""), course }));
  else if (part) said.push(t(shared ? "editor-part-applies-namesakes" : "editor-part-applies", { part: String(part), course }));
  if (shared) said.push(t("editor-applies-namesakes"));
  return said.join(" ");
}

// The two answers to where a number correction applies: { layout, sheet }.
export function scopeLabels(info, sheet) {
  const { course, code, part } = sheet.key;
  let own = t("editor-scope-sheet");
  if (sharesRows(info, sheet)) own = t(part ? "editor-scope-sheet-part-namesakes" : "editor-scope-sheet-namesakes", { part: String(part ?? ""), course });
  else if (code) own = t(part ? "editor-scope-sheet-part-variations" : "editor-scope-sheet-variations", { part: String(part ?? ""), course });
  return { layout: t("editor-scope-layout", { layout: sheet.layout }), sheet: own };
}

// The assignment row of a course (without `part`) or of one of its parts, if the project file has it.
export const assignmentOf = (info, course, part) =>
  info.assignments.find((a) => a.course === course && (a.part ?? null) === (part ?? null)) ?? null;

// The mask setting that applies to a course or part: { mask, own }. A part has one of its own when its row names a
// mask or says that it prints without; otherwise it has that of its course.
export function maskSetting(info, { course, part }) {
  const own = assignmentOf(info, course, part);
  if (!part || own?.mask || own?.no_mask) return { mask: own?.mask ?? null, own: Boolean(own?.mask || own?.no_mask) };
  return { mask: assignmentOf(info, course)?.mask ?? null, own: false };
}
