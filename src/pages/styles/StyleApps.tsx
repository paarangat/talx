import { Plus, X } from "lucide-react";
import { useRef, useState } from "react";
import type { AppRef, Style } from "../../lib/ipc";
import { useRunningApps } from "../../lib/queries";
import { Button, IconButton, Menu } from "../../ui";
import styles from "./Styles.module.css";

interface StyleAppsProps {
  style: Style;
  all: Style[];
  onAdd: (app: AppRef) => void;
  onRemove: (app: AppRef) => void;
}

/** The apps this style is for, each with a cross, and the button that adds one more. */
export function StyleApps({ style, all, onAdd, onRemove }: StyleAppsProps) {
  const { data: running = [], refetch } = useRunningApps();
  const [looked, setLooked] = useState(false);
  const adder = useRef<HTMLButtonElement>(null);
  const here = new Set(style.apps.map(({ id }) => id));
  const ownerOf = (app: AppRef) => all.find(({ apps }) => apps.some(({ id }) => id === app.id));

  // Open apps, and those another style already has: those can move without being open.
  const others = new Map<string, AppRef>();
  for (const app of [...running, ...all.flatMap(({ apps }) => apps)])
    if (!here.has(app.id) && !others.has(app.id)) others.set(app.id, app);
  const items = [...others.values()]
    .sort((a, b) => a.name.localeCompare(b.name))
    .map((app) => {
      const owner = ownerOf(app);
      return { label: owner ? `${app.name}, now in ${owner.name}` : app.name, onSelect: () => onAdd(app) };
    });

  return (
    <>
      <div className={styles.apps}>
        {style.apps.length === 0 && <span className="quiet">Not used in any app yet.</span>}
        {style.apps.length > 0 && (
          <ul aria-label="Used in">
            {style.apps.map((app) => (
              <li key={app.id} className={styles.app}>
                {app.name}
                <IconButton
                  icon={X}
                  label={`Remove ${app.name}`}
                  onClick={() => {
                    adder.current?.focus();
                    onRemove(app);
                  }}
                />
              </li>
            ))}
          </ul>
        )}
        <Menu
          label="Apps"
          items={items}
          trigger={
            <Button
              ref={adder}
              kind="quiet"
              icon={Plus}
              disabled={!items.length}
              onPointerEnter={() => void refetch()}
              onFocus={() => void refetch()}
              onPointerDown={() => setLooked(true)}
              onKeyDown={(event) => event.key !== "Tab" && setLooked(true)}
            >
              Add app
            </Button>
          }
        />
      </div>
      {(looked || !items.length) && (
        <p className="quiet small">An app that is not in the list appears there once it is open.</p>
      )}
    </>
  );
}
