import type { LucideIcon } from "lucide-react";
import { cx } from "./cx";
import styles from "./Icon.module.css";

/** Every icon in one weight. 16 px beside text, 18 px on its own; both grow with the text size. */
export function Icon({ of: Shape, big, className }: { of: LucideIcon; big?: boolean; className?: string }) {
  return (
    <Shape
      aria-hidden
      className={cx(styles.icon, big && styles.big, className)}
      strokeWidth={big ? 2 : 2.25}
    />
  );
}
