import { lazy, Suspense, useEffect, useState } from "react";
import { on } from "../lib/ipc";
import { hasMod } from "../lib/platform";
import { useSettings } from "../lib/queries";
import { go, usePath } from "../lib/router";
import { Dictation } from "../pages/home/Dictation";
import { Home } from "../pages/home/Home";
import { Year } from "../pages/home/Year";
import { Toaster } from "../ui";
import styles from "./App.module.css";
import { Mishap } from "./Mishap";
import { SearchPalette } from "./SearchPalette";
import { Sidebar } from "./Sidebar";

// Each of these reads what comes after the slash itself, with `usePath`.
const PAGES = {
  notes: lazy(() => import("../pages/notes")),
  dictionary: lazy(() => import("../pages/dictionary")),
  snippets: lazy(() => import("../pages/snippets")),
  styles: lazy(() => import("../pages/styles")),
  settings: lazy(() => import("../pages/settings")),
};
const Onboarding = lazy(() => import("../onboarding"));

function CurrentPage({ path }: { path: string }) {
  const [section = "home", rest] = path.split("/");
  const Other = PAGES[section as keyof typeof PAGES];
  if (Other) return <Other />;
  if (section !== "home" || !rest) return <Home />;
  return rest === "year" ? <Year /> : <Dictation key={rest} id={rest} />;
}

function Shell() {
  const path = usePath();
  const [searching, setSearching] = useState(false);
  useEffect(() => {
    const keys = (event: KeyboardEvent) => {
      if (!hasMod(event) || event.shiftKey || event.altKey) return;
      if (event.key.toLowerCase() === "k") setSearching(true);
      else if (event.key === ",") go("settings");
      else return;
      event.preventDefault();
    };
    addEventListener("keydown", keys);
    const stop = on("navigate", ({ to }) => (to === "search" ? setSearching(true) : go(to)));
    return () => {
      removeEventListener("keydown", keys);
      stop();
    };
  }, []);
  return (
    <div className={styles.app}>
      <Sidebar current={path.split("/")[0] ?? ""} onSearch={() => setSearching(true)} />
      <main className={styles.main}>
        <Mishap key={path}>
          <Suspense fallback={null}>
            <CurrentPage path={path} />
          </Suspense>
        </Mishap>
      </main>
      <SearchPalette open={searching} onClose={() => setSearching(false)} />
    </div>
  );
}

export function App() {
  const { onboardingDone } = useSettings().settings;
  return (
    <>
      <Suspense fallback={null}>{onboardingDone ? <Shell /> : <Onboarding />}</Suspense>
      <Toaster />
    </>
  );
}
