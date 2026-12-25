import { BookOpen, House, type LucideIcon, NotebookPen, Settings, SwatchBook, TextQuote } from "lucide-react";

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

/** Only for search. */
export const DEEPER: Place[] = [
  { to: "home/year", label: "Your year", icon: House, also: "streak statistics days in a row" },
  { to: "settings/general", label: "General settings", icon: Settings, also: "launch login updates" },
  { to: "settings/voice", label: "Voice model", icon: Settings, also: "language download whisper parakeet" },
  { to: "settings/writing", label: "Writing model", icon: Settings, also: "key groq ollama openai" },
  { to: "settings/shortcuts", label: "Shortcuts", icon: Settings, also: "keys hotkey hold" },
  { to: "settings/sound", label: "Sound and microphone", icon: Settings, also: "input silence music" },
  {
    to: "settings/appearance",
    label: "Appearance",
    icon: Settings,
    also: "theme dark light font text size motion",
  },
  { to: "settings/privacy", label: "Privacy", icon: Settings, also: "delete recordings history export data" },
  { to: "settings/about", label: "About Talx", icon: Settings, also: "version update" },
];
