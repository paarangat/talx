import { Check, ChevronDown } from "lucide-react";
import { RadioGroup, Select as RadixSelect, Slider as RadixSlider, Switch as RadixSwitch } from "radix-ui";
import type { CSSProperties } from "react";
import styles from "./Controls.module.css";
import { cx } from "./cx";
import { Icon } from "./Icon";

interface SwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  /** Its name for screen readers. Give `id` to the `Row` as `htmlFor` too. */
  label: string;
  id?: string;
  disabled?: boolean;
}

export function Switch({ checked, onChange, label, id, disabled }: SwitchProps) {
  return (
    <RadixSwitch.Root
      id={id}
      className={styles.switch}
      checked={checked}
      onCheckedChange={onChange}
      aria-label={label}
      disabled={disabled}
    >
      <RadixSwitch.Thumb className={styles.thumb} />
    </RadixSwitch.Root>
  );
}

export interface Option<T> {
  value: T;
  label: string;
  hint?: string;
}

interface ChoiceProps<T> {
  value: T;
  onChange: (value: T) => void;
  options: Option<T>[];
  label: string;
  id?: string;
  disabled?: boolean;
}

// Radix wants non-empty strings as values, so both choices below use the position instead.

export function Select<T>({ value, onChange, options, label, id, disabled }: ChoiceProps<T>) {
  const chosen = options.findIndex((option) => Object.is(option.value, value));
  return (
    <RadixSelect.Root
      value={chosen < 0 ? "" : String(chosen)}
      onValueChange={(index) => {
        const option = options[Number(index)];
        if (index !== "" && option) onChange(option.value);
      }}
      disabled={disabled}
    >
      <RadixSelect.Trigger id={id} className={styles.select} aria-label={label}>
        <span className={styles.chosen}>
          <RadixSelect.Value placeholder="Choose" />
        </span>
        <Icon of={ChevronDown} />
      </RadixSelect.Trigger>
      <RadixSelect.Portal>
        <RadixSelect.Content className={styles.options} position="popper" sideOffset={6} collisionPadding={8}>
          <RadixSelect.Viewport>
            {options.map((option, index) => (
              <RadixSelect.Item key={option.label} value={String(index)} className={styles.option}>
                <RadixSelect.ItemText>{option.label}</RadixSelect.ItemText>
                {option.hint && <span className={styles.optionHint}>{option.hint}</span>}
                <RadixSelect.ItemIndicator className={styles.tick}>
                  <Icon of={Check} />
                </RadixSelect.ItemIndicator>
              </RadixSelect.Item>
            ))}
          </RadixSelect.Viewport>
        </RadixSelect.Content>
      </RadixSelect.Portal>
    </RadixSelect.Root>
  );
}

/** Two to four short choices side by side; arrow keys move between them. */
export function Segmented<T>({
  value,
  onChange,
  options,
  label,
  id,
  disabled,
  big,
}: ChoiceProps<T> & { big?: boolean }) {
  const chosen = options.findIndex((option) => Object.is(option.value, value));
  return (
    <RadioGroup.Root
      id={id}
      className={cx(styles.segmented, big && styles.big)}
      style={{ "--n": options.length, "--i": Math.max(0, chosen) } as CSSProperties}
      data-none={chosen < 0 || undefined}
      value={String(chosen)}
      onValueChange={(index) => onChange(options[Number(index)]!.value)}
      aria-label={label}
      disabled={disabled}
      orientation="horizontal"
    >
      {options.map((option, index) => (
        <RadioGroup.Item key={option.label} value={String(index)} className={styles.segment}>
          {option.label}
        </RadioGroup.Item>
      ))}
    </RadioGroup.Root>
  );
}

interface SliderProps {
  value: number;
  onChange: (value: number) => void;
  min: number;
  max: number;
  step?: number;
  label: string;
  /** What a screen reader says instead of the number: "60 percent". */
  say?: (value: number) => string;
  disabled?: boolean;
}

export function Slider({ value, onChange, min, max, step = 1, label, say, disabled }: SliderProps) {
  return (
    <RadixSlider.Root
      className={styles.slider}
      value={[value]}
      onValueChange={([next]) => next !== undefined && onChange(next)}
      min={min}
      max={max}
      step={step}
      disabled={disabled}
    >
      <RadixSlider.Track className={styles.track}>
        <RadixSlider.Range className={styles.range} />
      </RadixSlider.Track>
      <RadixSlider.Thumb className={styles.knob} aria-label={label} aria-valuetext={say?.(value)} />
    </RadixSlider.Root>
  );
}
