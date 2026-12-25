import type { LocalModel } from "../../../lib/bindings";

/** What the models that "know about 100 languages" know. */
const MANY =
  "af am ar as az ba be bg bn bo br bs ca cs cy da de el en es et eu fa fi fo fr gl gu ha haw he hi hr ht hu hy id is it ja jv ka kk km kn ko la lb ln lo lt lv mg mi mk ml mn mr ms mt my ne nl nn no oc pa pl ps pt ro ru sa sd si sk sl sn so sq sr su sv sw ta te tg th tk tl tr tt uk ur uz vi yi yo yue zh".split(
    " ",
  );

const names = new Intl.DisplayNames(["en"], { type: "language" });
export const languageName = (code: string) => names.of(code) ?? code;

export const LANGUAGES = [...MANY].sort((a, b) => languageName(a).localeCompare(languageName(b)));

/** "en-GB" and "en" are one language to a voice model, and so are the two names for Norwegian. */
const same = (code: string) => (code.split("-")[0] ?? code).replace(/^nb$/, "no");

export const knows = (model: LocalModel, code: string) =>
  (model.languages.length ? model.languages : MANY).some((known) => same(known) === same(code));

export const missingFrom = (model: LocalModel, chosen: string[]) =>
  chosen.filter((code) => !knows(model, code));

/** The model to offer when the one in use does not know a language: one that is here, or the best. */
export function modelFor(models: LocalModel[], chosen: string[]): LocalModel | undefined {
  const able = models.filter((model) => !missingFrom(model, chosen).length);
  return (
    able.find(({ state }) => state === "ready") ?? able.find(({ recommended }) => recommended) ?? able[0]
  );
}

const list = new Intl.ListFormat("en", { type: "conjunction" });
export const listed = (all: string[]) => list.format(all);
