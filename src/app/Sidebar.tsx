import { Search } from "lucide-react";
import { platform } from "../lib/platform";
import { link } from "../lib/router";
import { keycaps } from "../lib/shortcut";
import { cx, Icon } from "../ui";
import mark from "./mark.png";
import { PLACES, type Place, SETTINGS } from "./navigation";
import styles from "./Sidebar.module.css";

const mac = platform === "macos";

function Item({ place: { to, label, icon }, current }: { place: Place; current: boolean }) {
  return (
    <a className={styles.item} aria-current={current ? "page" : undefined} title={label} {...link(to)}>
      <Icon of={icon} />
      <span className={styles.label}>{label}</span>
    </a>
  );
}

export function Sidebar({ current, onSearch }: { current: string; onSearch: () => void }) {
  return (
    // On a Mac the window has no title bar of its own: the empty part of the sidebar moves it.
    <nav
      aria-label="Main"
      className={cx(styles.side, mac && styles.mac)}
      data-tauri-drag-region={mac || undefined}
    >
      <p className={styles.brand} data-tauri-drag-region={mac || undefined}>
        <img src={mark} alt="" />
        Talx
      </p>
      <button
        type="button"
        className={cx(styles.item, styles.search)}
        aria-keyshortcuts={mac ? "Meta+K" : "Control+K"}
        title="Search"
        onClick={onSearch}
      >
        <Icon of={Search} />
        <span className={styles.label}>Search</span>
        <kbd aria-hidden>{keycaps(mac ? "Cmd+K" : "Ctrl+K", platform).join(mac ? "" : " ")}</kbd>
      </button>
      {PLACES.map((place) => (
        <Item key={place.to} place={place} current={current === place.to} />
      ))}
      <div className={styles.foot}>
        <Item place={SETTINGS} current={current === SETTINGS.to} />
      </div>
    </nav>
  );
}
