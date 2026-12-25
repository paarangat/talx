import { type ReactNode, useState } from "react";
import { Button, Dialog, SearchField } from "../../../ui";
import styles from "../settings.module.css";

export interface CheckItem {
  id: string;
  label: string;
  hint?: string;
  /** Appears only when somebody looks for it. */
  tucked?: boolean;
}

interface CheckDialogProps {
  open: boolean;
  onClose: () => void;
  title: string;
  lead: ReactNode;
  searchLabel: string;
  /** What to say when the search finds nothing. */
  nothing: string;
  items: CheckItem[];
  chosen: string[];
  onToggle: (id: string) => void;
}

function List({ searchLabel, nothing, items, chosen, onToggle }: CheckDialogProps) {
  const [text, setText] = useState("");
  // Chosen ones begin at the top, but do not jump around while you tick.
  const [first] = useState(chosen);
  const wanted = text.trim().toLowerCase();
  const shown = items
    .filter(({ id, label, tucked }) =>
      wanted ? label.toLowerCase().includes(wanted) : !tucked || first.includes(id),
    )
    .sort((a, b) => Number(first.includes(b.id)) - Number(first.includes(a.id)));
  return (
    <>
      <SearchField label={searchLabel} value={text} onChange={setText} />
      <ul className={styles.checks}>
        {shown.map(({ id, label, hint }) => (
          <li key={id}>
            <label className={styles.check}>
              <input type="checkbox" checked={chosen.includes(id)} onChange={() => onToggle(id)} />
              <span dir="auto">{label}</span>
              {hint && <small>{hint}</small>}
            </label>
          </li>
        ))}
      </ul>
      <p role="status" className={shown.length ? "sr" : styles.nothing}>
        {shown.length ? `${shown.length} shown` : nothing}
      </p>
    </>
  );
}

/** Tick as many as you like. Each tick is saved at once, so there is only "Done". */
export function CheckDialog(props: CheckDialogProps) {
  const { open, onClose, title, lead } = props;
  return (
    <Dialog open={open} onClose={onClose} title={title} actions={<Button onClick={onClose}>Done</Button>}>
      <p className={styles.lead}>{lead}</p>
      <List {...props} />
    </Dialog>
  );
}

export const toggled = (all: string[], one: string) =>
  all.includes(one) ? all.filter((other) => other !== one) : [...all, one];
