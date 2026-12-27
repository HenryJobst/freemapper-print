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

// The printed name of a course; a part that shares it with another course also says what it is a part of.
export function sheetLabel(info, course) {
  const shared = info.courses.some((c) => c !== course && c.name === course.name);
  return shared && course.key.part
    ? t("editor-sheet-part", { name: course.name, part: String(course.key.part), course: course.key.course })
    : course.name;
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
