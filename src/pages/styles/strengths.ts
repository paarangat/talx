import type { Strength, Style } from "../../lib/ipc";

export const STRENGTHS: { value: Strength; label: string; says: string }[] = [
  { value: "off", label: "Off", says: "Exactly what you said, untouched." },
  { value: "light", label: "Light", says: "Takes out filler. Adds capitals and punctuation." },
  {
    value: "medium",
    label: "Medium",
    says: "Also follows you when you change your mind, and writes numbers as figures.",
  },
  {
    value: "strong",
    label: "Strong",
    says: "Also shortens and rephrases, so it reads as if you had typed it with care.",
  },
];

export const strengthOf = (style: Style) => STRENGTHS.find(({ value }) => value === style.strength);

/** Only these two do more than Talx's own rules can. */
export const wantsModel = ({ strength }: Style) => strength === "medium" || strength === "strong";

const BUILT_IN: Record<string, string> = {
  Email: "your email",
  Chat: "your chat",
  Code: "your code",
  "Everything else": "your other writing",
};
export const question = ({ builtIn, name }: Style) =>
  `How much should Talx tidy ${(builtIn && BUILT_IN[name]) || "here"}?`;

/** The one that takes whatever is left has no apps of its own. */
export const isRest = ({ builtIn, name }: Style) => builtIn && name === "Everything else";
