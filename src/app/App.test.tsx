import { screen, waitFor, within } from "@testing-library/react";
import axe from "axe-core";
import { beforeEach, expect, test, vi } from "vitest";
import { backend } from "../mock";
import { renderWindow } from "../mock/testing";
import { App } from "./App";
import { Mishap } from "./Mishap";

beforeEach(() => {
  location.hash = "";
});

const today = () => screen.findByRole("heading", { level: 1, name: "Today" });
const newest = async () => {
  const [first] = await backend.call("list_dictations", {
    query: { text: "", before: null, since: null, limit: 1 },
  });
  if (!first) throw new Error("the mock has a history");
  return first;
};
const openNewest = async () => {
  const said = await newest();
  location.hash = `#/home/${said.id}`;
  const view = renderWindow(<App />);
  await screen.findByRole("button", { name: "Teach a word" });
  return { ...view, said };
};

/** Colours need a real browser; `styles/tokens.test.ts` checks the contrast. */
async function expectAccessible(container: Element) {
  const { violations } = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
  expect(violations.map(({ id, nodes }) => `${id}: ${nodes.map((node) => node.html).join(" ")}`)).toEqual([]);
}

test("the shell with Home and the search is accessible", async () => {
  const { baseElement, user } = renderWindow(<App />);
  await today();
  await screen.findByRole("heading", { level: 2, name: "Yesterday" });
  await expectAccessible(baseElement);
  await user.keyboard("{Control>}k{/Control}");
  await user.type(await screen.findByRole("combobox", { name: "Search" }), "contract");
  await screen.findAllByRole("option", { name: /contract/ });
  await expectAccessible(screen.getByRole("dialog"));
});

test("search finds a dictation and Enter opens it", async () => {
  const { user } = renderWindow(<App />);
  await today();
  await user.keyboard("{Control>}k{/Control}");
  await user.type(await screen.findByRole("combobox", { name: "Search" }), "clause four");
  await screen.findAllByRole("option", { name: /clause four/ });
  await user.keyboard("{Enter}");
  expect(await screen.findByRole("textbox")).toHaveProperty("value", expect.stringContaining("clause four"));
});

test("a change is put back, undone, and the focus stays in the list", async () => {
  const { user, container, said } = await openNewest();
  await user.click(screen.getByRole("switch", { name: "Show what changed" }));
  await expectAccessible(container);
  const list = screen.getByRole("list", { name: "What changed" });
  const count = within(list).getAllByRole("button").length;
  const [first] = within(list).getAllByRole("button");
  if (first) await user.click(first);
  await waitFor(() => expect(within(list).getAllByRole("button")).toHaveLength(count - 1));
  expect(list.contains(document.activeElement)).toBe(true);
  expect((await newest()).text).not.toBe(said.text);
  await user.click(await screen.findByRole("button", { name: "Undo" }));
  await waitFor(async () => expect((await newest()).text).toBe(said.text));
});

test("text is edited in place, and Escape leaves it alone", async () => {
  const { user, said } = await openNewest();
  const field = screen.getByRole("textbox");
  await user.type(field, " Something else{Escape}");
  expect(field).toHaveProperty("value", said.text);
  await user.type(field, " And bring the Zyrcon.");
  await user.tab();
  await waitFor(async () => expect((await newest()).text).toBe(`${said.text} And bring the Zyrcon.`));
});

test("delete is instant and can be undone", async () => {
  const { user, said } = await openNewest();
  await user.click(screen.getByRole("button", { name: "More" }));
  await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
  await today();
  expect((await newest()).id).not.toBe(said.id);
  await user.click(await screen.findByRole("button", { name: "Undo" }));
  await waitFor(async () => expect((await newest()).id).toBe(said.id));
});

test("a window that cannot start says so, and opens on the second try", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  const answer = vi.spyOn(backend, "call").mockRejectedValueOnce({ title: "No answer", help: "" });
  const { user } = renderWindow(
    <Mishap>
      <App />
    </Mishap>,
  );
  await user.click(await screen.findByRole("button", { name: "Open it again" }));
  await today();
  expect(answer).toHaveBeenCalled();
  vi.restoreAllMocks();
});
