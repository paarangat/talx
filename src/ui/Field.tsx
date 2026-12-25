import { Search } from "lucide-react";
import { type ComponentProps, type ReactNode, useId } from "react";
import { cx } from "./cx";
import styles from "./Field.module.css";
import { Icon } from "./Icon";

interface FieldProps {
  label: string;
  hint?: ReactNode;
  /** What is wrong and what to do, in one sentence. */
  error?: string | null;
  value: string;
  onChange: (value: string) => void;
  /** Keeps the label for screen readers only, when a `Row` already shows it. */
  hideLabel?: boolean;
}

function Frame(
  props: Pick<FieldProps, "label" | "hint" | "error" | "hideLabel"> & { id: string; children: ReactNode },
) {
  const { id, label, hint, error, hideLabel, children } = props;
  return (
    <div className={styles.frame}>
      <label htmlFor={id} className={hideLabel ? "sr" : styles.label}>
        {label}
      </label>
      {children}
      {hint && (
        <p id={`${id}-hint`} className={styles.hint}>
          {hint}
        </p>
      )}
      <p id={`${id}-error`} className={styles.error} aria-live="polite">
        {error}
      </p>
    </div>
  );
}

const described = (id: string, { hint, error }: Pick<FieldProps, "hint" | "error">) => ({
  "aria-describedby": cx(hint ? `${id}-hint` : "", error && `${id}-error`) || undefined,
  "aria-invalid": error ? true : undefined,
});

type Native<Tag extends "input" | "textarea"> = Omit<ComponentProps<Tag>, "value" | "onChange">;

export function TextField({
  label,
  hint,
  error,
  value,
  onChange,
  hideLabel,
  className,
  ...rest
}: FieldProps & Native<"input">) {
  const own = useId();
  const id = rest.id ?? own;
  return (
    <Frame {...{ id, label, hint, error, hideLabel }}>
      <input
        type="text"
        dir="auto"
        autoComplete="off"
        {...rest}
        {...described(id, { hint, error })}
        id={id}
        className={cx(styles.field, className)}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
    </Frame>
  );
}

export function TextArea({
  label,
  hint,
  error,
  value,
  onChange,
  hideLabel,
  className,
  ...rest
}: FieldProps & Native<"textarea">) {
  const own = useId();
  const id = rest.id ?? own;
  return (
    <Frame {...{ id, label, hint, error, hideLabel }}>
      <textarea
        dir="auto"
        rows={3}
        {...rest}
        {...described(id, { hint, error })}
        id={id}
        className={cx(styles.field, styles.area, className)}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
    </Frame>
  );
}

type SearchFieldProps = Pick<FieldProps, "label" | "value" | "onChange"> & Native<"input">;

/** Narrows down the list under it. Escape clears it. */
export function SearchField({ label, value, onChange, className, ...rest }: SearchFieldProps) {
  return (
    <div className={cx(styles.search, className)}>
      <Icon of={Search} className={styles.glass} />
      <input
        type="search"
        dir="auto"
        autoComplete="off"
        spellCheck={false}
        aria-label={label}
        placeholder={label}
        {...rest}
        className={styles.field}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key !== "Escape" || !value) return;
          event.stopPropagation();
          onChange("");
        }}
      />
    </div>
  );
}
