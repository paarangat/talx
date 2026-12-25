import { BookOpen, House, type LucideIcon, NotebookPen, Settings, SwatchBook, TextQuote } from "lucide-react";
import { settingsIndex } from "../pages/settings/searchIndex";

export interface Place {
  to: string;
  label: string;
  icon: LucideIcon;
  /** Other words people may look for. */
  also?: string;
}

export const PLACES: Place[] = [
  { to: "home", label: "Home", icon: House, also: "today history" },
  { to: "notes", label: "Notes", icon: NotebookPen },
  { to: "dictionary", label: "Dictionary", icon: BookOpen, also: "words names spelling vocabulary" },
  { to: "snippets", label: "Snippets", icon: TextQuote, also: "shortcuts text blocks templates" },
  { to: "styles", label: "Styles", icon: SwatchBook, also: "apps tone cleanup tidy" },
];

export const SETTINGS: Place = {
  to: "settings",
  label: "Settings",
  icon: Settings,
  also: "preferences options",
};

const YEAR: Place = {
  to: "home/year",
  label: "Your year",
  icon: House,
  also: "streak statistics days in a row",
};

const SETTINGS_ROWS: Place[] = settingsIndex.map(({ title, to, words }) => ({
  to,
  label: title,
  icon: Settings,
  also: words,
}));

/** Places for a search. Those with the word in their name come before those that only mean it. */
export function findPlaces(words: string): Place[] {
  const all = [...PLACES, SETTINGS, YEAR, ...SETTINGS_ROWS];
  const wanted = words.toLowerCase().split(/\s+/);
  const has = (text: string) => wanted.every((word) => text.toLowerCase().includes(word));
  const named = all.filter(({ label }) => has(label));
  const meant = all.filter(
    (place) => !named.includes(place) && has(`${place.label} ${place.also ?? ""} ${place.to}`),
  );
  return [...named, ...meant].slice(0, 8);
}
