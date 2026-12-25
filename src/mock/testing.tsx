import { QueryClientProvider } from "@tanstack/react-query";
import { render } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { type ReactNode, Suspense } from "react";
import { connect, createClient } from "../lib/queries";
import { Toaster } from "../ui";

/** Renders anything against the mock. Returns `user` for typing and clicking. */
export function renderWindow(window: ReactNode) {
  const client = createClient();
  connect(client);
  const view = render(
    <QueryClientProvider client={client}>
      <Suspense fallback={null}>{window}</Suspense>
    </QueryClientProvider>,
  );
  return { ...view, client, user: userEvent.setup() };
}

/** Renders one page the way the shell would. */
export const renderPage = (page: ReactNode) =>
  renderWindow(
    <>
      <main>{page}</main>
      <Toaster />
    </>,
  );
