import { ChevronLeft } from "lucide-react";
import { type ReactNode, useEffect, useRef } from "react";
import { platform } from "../lib/platform";
import { hasNavigated, link } from "../lib/router";
import { cx } from "./cx";
import { Icon } from "./Icon";
import styles from "./Page.module.css";

export interface PageProps {
  title: string;
  /** One quiet line under the title. */
  lead?: ReactNode;
  /** The one thing to do here, top right. */
  action?: ReactNode;
  back?: { label: string; to: string };
  wide?: boolean;
  /** Stays at the bottom while the page scrolls. */
  footer?: ReactNode;
  children: ReactNode;
}

/** On a Mac there is no title bar: the empty top of the page moves the window. */
const moves = { "data-tauri-drag-region": platform === "macos" || undefined };

/** The frame of every page: title top left, one action top right, the rest scrolls. */
export function Page({ title, lead, action, back, wide, footer, children }: PageProps) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (hasNavigated()) heading.current?.focus({ preventScroll: true });
  }, []);
  useEffect(() => {
    document.title = `${title} · Talx`;
  }, [title]);
  const column = cx(styles.column, wide && styles.wide);
  return (
    <div className={styles.page}>
      <header className={cx(styles.head, column)} {...moves}>
        {back && (
          <a className={styles.back} {...link(back.to)}>
            <Icon of={ChevronLeft} />
            {back.label}
          </a>
        )}
        <div className={styles.title} {...moves}>
          <h1 ref={heading} tabIndex={-1}>
            {title}
          </h1>
          {action}
        </div>
        {lead && <div className={styles.lead}>{lead}</div>}
      </header>
      <div className={styles.body} data-scroll>
        <div className={column}>{children}</div>
      </div>
      {footer && <footer className={cx(styles.foot, column)}>{footer}</footer>}
    </div>
  );
}
