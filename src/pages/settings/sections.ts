import type { ComponentType } from "react";
import { About } from "./About";
import { Appearance } from "./Appearance";
import { General } from "./General";
import { Privacy } from "./Privacy";
import { Shortcuts } from "./Shortcuts";
import { Sound } from "./Sound";
import { Voice } from "./Voice";
import { Writing } from "./Writing";

export interface SettingsSection {
  /** As in the address: `settings/<slug>`. */
  slug: string;
  label: string;
  Content: ComponentType;
}

export const SECTIONS: [SettingsSection, ...SettingsSection[]] = [
  { slug: "general", label: "General", Content: General },
  { slug: "voice", label: "Voice model", Content: Voice },
  { slug: "writing", label: "Writing model", Content: Writing },
  { slug: "shortcuts", label: "Shortcuts", Content: Shortcuts },
  { slug: "sound", label: "Mic and sound", Content: Sound },
  { slug: "appearance", label: "Appearance", Content: Appearance },
  { slug: "privacy", label: "Privacy", Content: Privacy },
  { slug: "about", label: "About", Content: About },
];
