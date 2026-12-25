import type { Theme } from "../../lib/bindings";
import { type Option, Section, Segmented } from "../../ui";
import { Setting, SwitchSetting } from "./parts/Setting";
import { useSave } from "./parts/useSave";

const THEMES: Option<Theme>[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

export function Appearance() {
  const { settings, save } = useSave();
  const { theme, textScale, font, motion } = settings.appearance;
  return (
    <Section title="Appearance">
      <Setting id="theme" title="Theme">
        <Segmented
          label="Theme"
          value={theme}
          onChange={(next) => save({ appearance: { theme: next } })}
          options={THEMES}
        />
      </Setting>
      <Setting id="text-size" title="Text size">
        <Segmented
          label="Text size"
          value={textScale}
          onChange={(next) => save({ appearance: { textScale: next } })}
          options={[
            { value: 1, label: "Normal" },
            { value: 1.15, label: "Large" },
            { value: 1.3, label: "Largest" },
          ]}
        />
      </Setting>
      <SwitchSetting
        id="font"
        title="Easy-read font"
        hint="Atkinson Hyperlegible, with a little more space between letters."
        checked={font === "hyperlegible"}
        onChange={(on) => save({ appearance: { font: on ? "hyperlegible" : "commissioner" } })}
      />
      <SwitchSetting
        id="motion"
        title="Less movement"
        hint="Talx also follows your computer when that asks for less."
        checked={motion === "reduced"}
        onChange={(on) => save({ appearance: { motion: on ? "reduced" : "system" } })}
      />
    </Section>
  );
}
