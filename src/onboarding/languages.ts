import type { LocalModel } from "../lib/bindings";
import { LANGUAGES, missingFrom, modelFor } from "../pages/settings/parts/languages";

/** "en-GB" is "en", and both written forms of Norwegian are one spoken language. */
export function systemLanguage(tag = navigator.language) {
  const code = (tag.split("-")[0] ?? "").toLowerCase().replace(/^n[bn]$/, "no");
  return LANGUAGES.includes(code) ? code : "en";
}

/** The model for these languages: the present one as long as it knows them all. */
export function suitable(models: LocalModel[], languages: string[], current: string): string {
  const now = models.find(({ id }) => id === current);
  if (now && !missingFrom(now, languages).length) return current;
  return modelFor(models, languages)?.id ?? current;
}
