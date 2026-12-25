import { type ReactNode, useEffect, useRef } from "react";
import { usePath } from "../../../lib/router";
import { type Option, Row, type RowProps, Select, Switch } from "../../../ui";
import styles from "../settings.module.css";

/** A place inside a section that `settings/<section>#<id>` leads to and gently marks. */
export function Anchor({ id, children }: { id: string; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const wanted = usePath().split("#")[1] === id;
  useEffect(() => {
    const element = box.current;
    if (!wanted || !element) return;
    element.dataset.marked = "";
    // After the page has put the focus on its title.
    const frame = requestAnimationFrame(() => {
      element.focus({ preventScroll: true });
      element.scrollIntoView({ block: "center" });
    });
    const timer = setTimeout(() => delete element.dataset.marked, 2400);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(timer);
      delete element.dataset.marked;
    };
  }, [wanted]);
  return (
    <div ref={box} id={id} className={styles.anchor} tabIndex={-1}>
      {children}
    </div>
  );
}

export function Setting({ id, ...row }: RowProps & { id: string }) {
  return (
    <Anchor id={id}>
      <Row {...row} />
    </Anchor>
  );
}

interface SwitchSettingProps {
  id: string;
  title: string;
  hint?: ReactNode;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

export function SwitchSetting({ id, title, hint, checked, onChange }: SwitchSettingProps) {
  const control = `${id}-switch`;
  return (
    <Setting id={id} title={title} hint={hint} htmlFor={control}>
      <Switch id={control} label={title} checked={checked} onChange={onChange} />
    </Setting>
  );
}

interface SelectSettingProps<T> {
  id: string;
  title: string;
  hint?: ReactNode;
  value: T;
  options: Option<T>[];
  onChange: (value: T) => void;
  below?: ReactNode;
}

export function SelectSetting<T>({ id, title, hint, below, ...select }: SelectSettingProps<T>) {
  const control = `${id}-select`;
  return (
    <Setting id={id} title={title} hint={hint} htmlFor={control} below={below}>
      <Select id={control} label={title} {...select} />
    </Setting>
  );
}

/** Keeps a value visible that was set by hand or by an older version. */
export const including = (value: number, options: Option<number>[], say: (value: number) => string) =>
  options.some((option) => option.value === value) ? options : [...options, { value, label: say(value) }];
