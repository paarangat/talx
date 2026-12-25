import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import axe from "axe-core";
import { beforeEach, expect, test, vi } from "vitest";
import { asProblem } from "../../lib/problems";
import { go } from "../../lib/router";
import { backend } from "../../mock";
import { renderPage } from "../../mock/testing";
import Notes from "./index";

// jsdom does not lay text out, which the editor asks for when it scrolls to the cursor.
Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect();
document.elementFromPoint = () => null;

const stored = (id: string) => backend.call("get_note", { id });
const openId = () => location.hash.split("/").at(-1) ?? "";
const title = () => screen.findByRole("textbox", { name: "Title" });
const editor = () => screen.findByRole("textbox", { name: "Text" });

/** Typing as the browser does it: into the page, where the editor notices. */
async function write(text: string) {
  const field = await editor();
  act(() => field.focus());
  const line = field.querySelector("p:last-of-type") as HTMLElement;
  await act(async () => {
    line.textContent = `${line.textContent}${text}`;
    fireEvent.input(field);
    await Promise.resolve();
  });
}

const more = async (user: ReturnType<typeof renderPage>["user"], item: string) => {
  await user.click(await screen.findByRole("button", { name: "More" }));
  await user.click(await screen.findByRole("menuitem", { name: item }));
};

beforeEach(() => {
  localStorage.clear();
  act(() => go("notes"));
});

test("a new note is saved by itself", async () => {
  const { user } = renderPage(<Notes />);
  await user.click(await screen.findByRole("button", { name: "New note" }));
  const field = await title();
  await waitFor(() => expect(document.activeElement).toBe(field));
  await user.keyboard("Shopping{Enter}");
  const text = await editor();
  await waitFor(() => expect(document.activeElement).toBe(text));
  await write("Bread and milk");
  await screen.findByText("Saved");
  const note = await stored(openId());
  expect(note.title).toBe("Shopping");
  expect(note.markdown).toBe("Bread and milk");
  await screen.findByRole("link", { name: /Shopping/, current: "page" });
});

test("a note nobody wrote in does not stay", async () => {
  const { user } = renderPage(<Notes />);
  await user.click(await screen.findByRole("button", { name: "New note" }));
  await title();
  const id = openId();
  const links = await screen.findAllByRole("link");
  await user.click(links.find((link) => !link.id.endsWith(id)) as HTMLElement);
  await waitFor(() => expect(document.getElementById(`note-${id}`)).toBeNull());
});

test("words survive a failed save, also when the note is closed", async () => {
  const { user, unmount } = renderPage(<Notes />);
  await user.click(await screen.findByRole("button", { name: "New note" }));
  const real = backend.call;
  const broken = vi.spyOn(backend, "call");
  broken.mockImplementation((command, args) =>
    command === "save_note" ? Promise.reject(asProblem("disk full")) : real(command, args as never),
  );
  await user.type(await title(), "Kept");
  await screen.findByText(/safe on this computer/);
  const id = openId();
  unmount();
  broken.mockRestore();
  expect((await stored(id)).title).toBe("");

  renderPage(<Notes />);
  expect(await title()).toHaveProperty("value", "Kept");
  await waitFor(async () => expect((await stored(id)).title).toBe("Kept"));
  await waitFor(() => expect(localStorage.getItem(`talx.note.${id}`)).toBeNull());
});

test("deleting is instant, keeps the focus and can be undone", async () => {
  const { user } = renderPage(<Notes />);
  await title();
  const id = openId();
  await more(user, "Delete note");
  await waitFor(() => expect(openId()).not.toBe(id));
  await waitFor(() => expect(document.activeElement?.id).toBe(`note-${openId()}`));
  expect(document.getElementById(`note-${id}`)).toBeNull();
  await user.click(await screen.findByRole("button", { name: "Undo" }));
  await waitFor(() => expect(openId()).toBe(id));
  await screen.findByRole("article");
});

test("a proposal changes nothing until it is accepted", async () => {
  const settings = await backend.call("get_settings", {});
  act(() => go("notes/n1"));
  const { user } = renderPage(<Notes />);
  await title();
  const before = (await editor()).textContent ?? "";

  await more(user, "Summarise");
  await user.click(
    within(await screen.findByRole("region", { name: "Summary" })).getByRole("button", { name: "Close" }),
  );

  const writing = { ...settings.writing, provider: "openai" as const };
  await backend.call("save_settings", { settings: { ...settings, writing } });
  await more(user, "Summarise");
  await user.click(await screen.findByRole("button", { name: "Do not add" }));
  expect((await editor()).textContent).toBe(before);

  await more(user, "Summarise");
  await user.click(await screen.findByRole("button", { name: "Add to the top" }));
  const after = (await editor()).textContent ?? "";
  expect(after.length).toBeGreaterThan(before.length);
  expect(after.endsWith(before.slice(-20))).toBe(true);
  await waitFor(async () => expect((await stored(openId())).doc).toContain(after.slice(0, 20)));
  await backend.call("save_settings", { settings });
});

test("what is said lands in the note and its recording under it", async () => {
  const { user } = renderPage(<Notes />);
  await user.click(await screen.findByRole("button", { name: "New note" }));
  await write("Before.");
  await user.click(screen.getByRole("button", { name: "Record" }));
  await screen.findByRole("button", { name: "Pause" });
  await user.click(await screen.findByRole("button", { name: "Stop" }));
  await screen.findByRole("button", { name: "Exact words" });
  const text = (await editor()).textContent ?? "";
  expect(text.startsWith("Before.")).toBe(true);
  expect(text.length).toBeGreaterThan("Before.".length);
  await waitFor(async () => expect((await stored(openId())).markdown.startsWith("Before.")).toBe(true));
  // Once, although the app adds the words to the stored note as well.
  const note = await stored(openId());
  const words = note.recordings[0]?.transcript ?? "";
  await waitFor(async () => expect((await stored(openId())).markdown.split(words)).toHaveLength(2));
});

test("the arrow keys go through the list and open what they reach", async () => {
  const { user } = renderPage(<Notes />);
  await title();
  const [first, second] = screen.getAllByRole("link");
  act(() => first?.focus());
  await user.keyboard("{ArrowDown}");
  await waitFor(() => expect(location.hash.endsWith(second?.id.replace("note-", "") ?? "?")).toBe(true));
  await waitFor(() => expect(document.activeElement).toBe(second));
});

test("searching finds notes and says so when there are none", async () => {
  const { user } = renderPage(<Notes />);
  await user.type(await screen.findByRole("searchbox", { name: "Search notes" }), "zzzz");
  await screen.findByText("No note has these words.");
});

test("nothing here is hard to reach with a screen reader", async () => {
  const { container } = renderPage(<Notes />);
  await title();
  await editor();
  const { violations } = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
  expect(violations.map(({ id, nodes }) => `${id}: ${nodes[0]?.html}`)).toEqual([]);
});
