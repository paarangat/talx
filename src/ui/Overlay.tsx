import type { LucideIcon } from "lucide-react";
import { DropdownMenu, Dialog as RadixDialog } from "radix-ui";
import type { ReactNode } from "react";
import { Icon } from "./Icon";
import styles from "./Overlay.module.css";

export interface DialogProps {
  open: boolean;
  onClose: () => void;
  title: string;
  children: ReactNode;
  /** Buttons, the safe one first. */
  actions: ReactNode;
}

/** Only for what cannot be undone, or a short question. */
export function Dialog({ open, onClose, title, children, actions }: DialogProps) {
  return (
    <RadixDialog.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <RadixDialog.Portal>
        <RadixDialog.Overlay className={styles.veil}>
          <RadixDialog.Content className={styles.dialog}>
            <RadixDialog.Title className={styles.title}>{title}</RadixDialog.Title>
            <RadixDialog.Description asChild>
              <div className={styles.text}>{children}</div>
            </RadixDialog.Description>
            <div className={styles.actions}>{actions}</div>
          </RadixDialog.Content>
        </RadixDialog.Overlay>
      </RadixDialog.Portal>
    </RadixDialog.Root>
  );
}

export interface MenuItem {
  label: string;
  icon?: LucideIcon;
  danger?: boolean;
  onSelect: () => void;
}

export interface MenuProps {
  /** A `Button` or `IconButton`. */
  trigger: ReactNode;
  items: MenuItem[];
  label: string;
}

export function Menu({ trigger, items, label }: MenuProps) {
  return (
    <DropdownMenu.Root modal={false}>
      <DropdownMenu.Trigger asChild>{trigger}</DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content className={styles.menu} aria-label={label} sideOffset={6} collisionPadding={8}>
          {items.map(({ label: name, icon, danger, onSelect }) => (
            <DropdownMenu.Item
              key={name}
              className={styles.item}
              data-danger={danger || undefined}
              onSelect={onSelect}
            >
              {icon && <Icon of={icon} />}
              {name}
            </DropdownMenu.Item>
          ))}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}
