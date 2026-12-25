import { RadioGroup } from "radix-ui";
import { type ReactNode, useId } from "react";
import styles from "../settings.module.css";

export interface Choice<T extends string> {
  value: T;
  title: string;
  /** What it means for you, in one or two short sentences. */
  hint: ReactNode;
}

interface ChoicesProps<T extends string> {
  label: string;
  value: T;
  onChange: (value: T) => void;
  choices: Choice<T>[];
}

/** One of two or three ways, each with its consequence next to it. */
export function Choices<T extends string>({ label, value, onChange, choices }: ChoicesProps<T>) {
  const id = useId();
  return (
    <RadioGroup.Root
      className={styles.choices}
      aria-label={label}
      value={value}
      onValueChange={(next) => onChange(next as T)}
    >
      {choices.map((choice) => (
        <RadioGroup.Item
          key={choice.value}
          value={choice.value}
          className={styles.choice}
          aria-labelledby={`${id}-${choice.value}`}
          aria-describedby={`${id}-${choice.value}-hint`}
        >
          <span className={styles.dot} />
          <span>
            <span id={`${id}-${choice.value}`} className={styles.choiceTitle}>
              {choice.title}
            </span>
            <span id={`${id}-${choice.value}-hint`} className={styles.choiceHint}>
              {choice.hint}
            </span>
          </span>
        </RadioGroup.Item>
      ))}
    </RadioGroup.Root>
  );
}
