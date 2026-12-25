import { Check, Copy, LoaderCircle, type LucideIcon } from "lucide-react";
import { Tooltip } from "radix-ui";
import { type ComponentProps, useEffect, useState } from "react";
import { call } from "../lib/ipc";
import styles from "./Button.module.css";
import { cx } from "./cx";
import { Icon } from "./Icon";

export type ButtonKind = "primary" | "plain" | "quiet" | "danger" | "dye";

export interface ButtonProps extends ComponentProps<"button"> {
  /** One primary per page. "dye" only stops live voice. */
  kind?: ButtonKind;
  icon?: LucideIcon;
  /** Works on it: keeps its place and its focus, ignores presses. */
  busy?: boolean;
}

export function Button({ kind = "plain", icon, busy, className, children, onClick, ...rest }: ButtonProps) {
  const shown = busy ? LoaderCircle : icon;
  return (
    <button
      type="button"
      className={cx(styles.button, styles[kind], className)}
      aria-busy={busy || undefined}
      aria-disabled={busy || undefined}
      onClick={(event) => (busy ? event.preventDefault() : onClick?.(event))}
      {...rest}
    >
      {shown && <Icon of={shown} className={busy ? styles.spin : undefined} />}
      <span>{children}</span>
    </button>
  );
}

export interface IconButtonProps extends ComponentProps<"button"> {
  /** Its name for screen readers and its tooltip. */
  label: string;
  icon: LucideIcon;
}

export function IconButton({ label, icon, className, ...rest }: IconButtonProps) {
  return (
    <Tooltip.Provider delayDuration={500}>
      <Tooltip.Root>
        <Tooltip.Trigger asChild>
          <button type="button" className={cx(styles.tool, className)} aria-label={label} {...rest}>
            <Icon of={icon} big />
          </button>
        </Tooltip.Trigger>
        <Tooltip.Portal>
          <Tooltip.Content className={styles.tip} sideOffset={6} collisionPadding={8}>
            {label}
          </Tooltip.Content>
        </Tooltip.Portal>
      </Tooltip.Root>
    </Tooltip.Provider>
  );
}

interface CopyButtonProps extends Omit<ComponentProps<"button">, "children"> {
  text: string;
  kind?: ButtonKind;
}

/** "Copy" turns into "Copied" in the same width, so nothing moves. */
export function CopyButton({ text, kind = "quiet", className, ...rest }: CopyButtonProps) {
  const [done, setDone] = useState(false);
  useEffect(() => {
    if (!done) return;
    const timer = setTimeout(() => setDone(false), 1600);
    return () => clearTimeout(timer);
  }, [done]);
  return (
    <>
      <button
        type="button"
        className={cx(styles.button, styles[kind], styles.copy, done && styles.done, className)}
        onClick={() => call("copy_text", { text }).then(() => setDone(true))}
        {...rest}
      >
        <span>
          <Icon of={Copy} />
          Copy
        </span>
        <span aria-hidden>
          <Icon of={Check} />
          Copied
        </span>
      </button>
      <span role="status" className="sr">
        {done && "Copied"}
      </span>
    </>
  );
}
