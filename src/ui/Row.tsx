import type { ReactNode } from "react";
import { cx } from "./cx";
import styles from "./Row.module.css";

export interface RowProps {
  title: string;
  /** One plain sentence. */
  hint?: ReactNode;
  /** Id of the control, so that pressing the title works too. */
  htmlFor?: string;
  /** The control, on the right. */
  children?: ReactNode;
  /** Something across the full width under the row, such as `Progress`. */
  below?: ReactNode;
}

/** One setting: what it is on the left, the control on the right. */
export function Row({ title, hint, htmlFor, children, below }: RowProps) {
  return (
    <div className={styles.set}>
      <div className={styles.row}>
        <div className={styles.words}>
          {htmlFor ? (
            <label className={styles.title} htmlFor={htmlFor}>
              {title}
            </label>
          ) : (
            <div className={styles.title}>{title}</div>
          )}
          {hint && <div className={styles.hint}>{hint}</div>}
        </div>
        {children && <div className={styles.control}>{children}</div>}
      </div>
      {below && <div className={styles.below}>{below}</div>}
    </div>
  );
}

export interface SectionProps {
  title: string;
  hint?: ReactNode;
  /** 2 names the whole right side, 3 a group inside it. */
  level?: 2 | 3;
  children: ReactNode;
}

export function Section({ title, hint, level = 2, children }: SectionProps) {
  const Title = level === 2 ? "h2" : "h3";
  return (
    <section className={cx(styles.section, level === 3 && styles.group)}>
      <Title>{title}</Title>
      {hint && <div className={styles.intro}>{hint}</div>}
      <div className={styles.rows}>{children}</div>
    </section>
  );
}
