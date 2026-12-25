import { Check } from "lucide-react";
import { Icon } from "../../../ui";
import styles from "../settings.module.css";

/** "In use", "Allowed", "Saved": nothing to do here. */
export const Good = ({ children }: { children: string }) => (
  <span className={styles.good}>
    <Icon of={Check} />
    {children}
  </span>
);
