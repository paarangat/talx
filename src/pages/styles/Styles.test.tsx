import { screen, waitFor, within } from "@testing-library/react";
import axe from "axe-core";
import { afterEach, expect, test } from "vitest";
import { backend } from "../../mock";
import { renderPage } from "../../mock/testing";
import Styles from ".";

afterEach(() => {
  location.hash = "";
});

const saved = async (name: string) =>
  (await backend.call("list_styles", {})).find((style) => style.name === name);
const rail = () => screen.findByRole("navigation", { name: "Styles" });

test("choosing how much is saved, shown on the example, and honest without a writing model", async () => {
  const { user, container } = renderPage(<Styles />);
  await user.click(within(await rail()).getByRole("link", { name: /Chat/ }));
  expect(await screen.findByRole("heading", { name: "How much should Talx tidy your chat?" })).toBeTruthy();
  expect(screen.queryByText(/needs a writing model/)).toBeNull();
  await user.click(screen.getByRole("radio", { name: "Strong" }));
  expect(screen.getByText(/needs a writing model/)).toBeTruthy();
  await waitFor(async () => expect((await saved("Chat"))?.strength).toBe("strong"));
  await waitFor(() => expect(container.querySelector("del")).toBeTruthy());
  const { violations } = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
  expect(violations.map(({ id, nodes }) => [id, nodes[0]?.html])).toEqual([]);
});

test("an app belongs to one style: moving it says so and can be undone", async () => {
  const { user } = renderPage(<Styles />);
  await user.click(await screen.findByRole("button", { name: "Add app" }));
  await user.click(await screen.findByRole("menuitem", { name: "Slack, now in Chat" }));
  expect(await screen.findByText("Slack moved here from Chat")).toBeTruthy();
  const apps = async (name: string) => (await saved(name))?.apps.map((app) => app.name);
  await waitFor(async () => expect(await apps("Email")).toContain("Slack"));
  expect(await apps("Chat")).not.toContain("Slack");
  await user.click(screen.getByRole("button", { name: "Undo" }));
  await waitFor(async () => expect(await apps("Chat")).toContain("Slack"));
  expect(await apps("Email")).not.toContain("Slack");
});

test("an own style is added by name, saves its instructions, and comes back after a delete", async () => {
  const { user } = renderPage(<Styles />);
  await user.click(await screen.findByRole("button", { name: "Add style" }));
  await user.keyboard("Reports{Enter}");
  const link = await within(await rail()).findByRole("link", { name: /Reports/ });
  await waitFor(() => expect(document.activeElement).toBe(link));
  await user.type(screen.getByLabelText("Extra instructions"), "Use British spelling.");
  await user.click(screen.getByRole("switch", { name: "Start in lower case" }));
  await waitFor(async () =>
    expect(await saved("Reports")).toMatchObject({ instructions: "Use British spelling.", lowerCase: true }),
  );
  await user.click(screen.getByRole("button", { name: "Delete style" }));
  await waitFor(async () => expect(await saved("Reports")).toBeUndefined());
  await user.click(await screen.findByRole("button", { name: "Undo" }));
  await waitFor(async () => expect((await saved("Reports"))?.instructions).toBe("Use British spelling."));
});

test("leaving right after typing still saves", async () => {
  const { user, unmount } = renderPage(<Styles />);
  await user.type(await screen.findByLabelText("Extra instructions"), "Short.");
  unmount();
  await waitFor(async () => expect((await saved("Email"))?.instructions).toBe("Short."));
});

test("the example can be your own sentence", async () => {
  const { user } = renderPage(<Styles />);
  await user.click(await screen.findByRole("button", { name: "Use my own" }));
  await user.keyboard("see you at the harbour{Enter}");
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Use my own" }));
  expect(await screen.findByText(/harbour/, {}, { timeout: 2000 })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Back to the example" }));
  expect(screen.getByText("The same sentence, every time")).toBeTruthy();
});
