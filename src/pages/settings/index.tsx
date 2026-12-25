import { useEffect, useRef } from "react";
import { usePath } from "../../lib/router";
import { ListDetail, ListItem, Page } from "../../ui";
import { SECTIONS } from "./sections";
import styles from "./settings.module.css";

/** The shell builds the page anew for each address, so this outlives it: you came from the list. */
let fromList = false;

export default function Settings() {
  const slug = usePath().split("/")[1]?.split("#")[0];
  const { slug: current, Content } = SECTIONS.find((section) => section.slug === slug) ?? SECTIONS[0];
  const box = useRef<HTMLDivElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each section
  useEffect(() => {
    if (fromList)
      box.current?.querySelector<HTMLElement>("nav [aria-current]")?.focus({ preventScroll: true });
    fromList = false;
  }, [current]);
  return (
    <Page title="Settings">
      <div
        ref={box}
        className={styles.frame}
        onClickCapture={(event) => {
          fromList = Boolean((event.target as Element).closest("nav a"));
        }}
      >
        <ListDetail
          label="Settings"
          list={SECTIONS.map((section) => (
            <ListItem
              key={section.slug}
              title={section.label}
              to={`settings/${section.slug}`}
              current={section.slug === current}
            />
          ))}
        >
          <Content key={current} />
        </ListDetail>
      </div>
    </Page>
  );
}
