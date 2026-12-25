import "@fontsource-variable/atkinson-hyperlegible-next/wght.css";
import "@fontsource-variable/bricolage-grotesque/wght.css";
import "../styles/tokens.css";
import "../styles/base.css";
import { QueryClientProvider } from "@tanstack/react-query";
import { type ComponentType, Fragment, type ReactNode, StrictMode, Suspense } from "react";
import { createRoot } from "react-dom/client";
import { connect, createClient } from "../lib/queries";
import { showSystemTheme, useAppearance } from "./theme";

function Dressed({ children }: { children: ReactNode }) {
  useAppearance();
  return children;
}

/**
 * Puts a window on the screen: data, fonts, colours and text size. Both windows begin here.
 * `Guard` is what people see when that fails.
 */
export function start(window: ReactNode, Guard: ComponentType<{ children: ReactNode }> = Fragment) {
  showSystemTheme();
  const client = createClient();
  connect(client);
  createRoot(document.getElementById("root") as HTMLElement).render(
    <StrictMode>
      <QueryClientProvider client={client}>
        <Guard>
          <Suspense fallback={null}>
            <Dressed>{window}</Dressed>
          </Suspense>
        </Guard>
      </QueryClientProvider>
    </StrictMode>,
  );
}
