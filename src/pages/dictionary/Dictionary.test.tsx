import { act, screen, waitFor, within } from "@testing-library/react";
import axe from "axe-core";
import { expect, test, vi } from "vitest";
import type { SessionState, Word } from "../../lib/ipc";
import { IDLE } from "../../lib/queries";
import { backend } from "../../mock";
import { renderPage } from "../../mock/testing";
import Dictionary from ".";

const list = () => screen.findByRole("list", { name: "Your words" });
const names = async () =>
  within(await list())
    .getAllByRole("button", { name: /^Edit / })
    .map((button) => button.getAttribute("aria-label")?.slice(5));

test("Enter adds a word at the top and the field is ready for the next one", async () => {
  const { user, container } = renderPage(<Dictionary />);
  await list();
  await user.type(screen.getByLabelText("Word or name"), "Nkechi{Tab}n ketchy, neketchi, N ketchy{Enter}");
  await waitFor(async () => expect((await names())[0]).toBe("Nkechi"));
  expect(within(await list()).getByText("n ketchy, neketchi")).toBeTruthy();
  const field = screen.getByLabelText<HTMLInputElement>("Word or name");
  expect(field.value).toBe("");
  expect(document.activeElement).toBe(field);
  const { violations } = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
  expect(violations.map(({ id, nodes }) => [id, nodes[0]?.html])).toEqual([]);
});

test("the same word twice is told, or learns the new sound", async () => {
  const { user } = renderPage(<Dictionary />);
  const before = (await names()).length;
  const field = screen.getByLabelText("Word or name");
  await user.type(field, "postgres{Enter}");
  expect(await screen.findByText(/in your dictionary as “Postgres”/)).toBeTruthy();
  await user.clear(field);
  await user.type(field, "Postgres{Tab}post grease{Enter}");
  expect(await within(await list()).findByText("post gress, post grease")).toBeTruthy();
  expect(await names()).toHaveLength(before);
  await user.type(field, "Shawn{Tab}Sean{Enter}");
  expect(await screen.findByText("“Sean” already turns into “Siân”.")).toBeTruthy();
});

test("a word changes in place and Escape leaves it alone", async () => {
  const { user } = renderPage(<Dictionary />);
  await user.click(await screen.findByRole("button", { name: "Edit Tauri" }));
  await user.keyboard("x{Escape}");
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Edit Tauri" }));
  await user.keyboard("{Enter}");
  const form = screen.getByRole("form", { name: "Edit Tauri" });
  await user.type(within(form).getByLabelText("Word or name"), " 2{Enter}");
  const button = await screen.findByRole("button", { name: "Edit Tauri 2" });
  await waitFor(() => expect(document.activeElement).toBe(button));
});

test("deleting moves the focus to the next word, and Undo brings the word back", async () => {
  const { user } = renderPage(<Dictionary />);
  const all = await names();
  const at = all.indexOf("JSON file");
  await user.click(screen.getByRole("button", { name: "Delete JSON file" }));
  expect(document.activeElement).toBe(screen.getByRole("button", { name: `Delete ${all[at + 1]}` }));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Edit JSON file" })).toBeNull());
  await user.click(await screen.findByRole("button", { name: "Undo" }));
  expect(await screen.findByRole("button", { name: "Edit JSON file" })).toBeTruthy();
});

test("search ignores accents and offers to add what is missing", async () => {
  const { user } = renderPage(<Dictionary />);
  await list();
  const search = screen.getByRole("searchbox", { name: "Find a word" });
  await user.type(search, "sian");
  await waitFor(async () => expect(await names()).toEqual(["Siân"]));
  await user.clear(search);
  await user.type(search, "Zubair");
  await user.click(await screen.findByRole("button", { name: "Add “Zubair”" }));
  expect(document.activeElement).toBe(screen.getByDisplayValue("Zubair"));
  expect((await names()).length).toBeGreaterThan(1);
});

test("a thousand words more do not mean a thousand rows more", async () => {
  const many = Array.from(
    { length: 5000 },
    (_, i): Word => ({ id: `m${i}`, word: `Word ${i}`, heard: [], learned: false, uses: 0, createdAt: i }),
  );
  const real = backend.call;
  vi.spyOn(backend, "call").mockImplementation((name, args) =>
    name === "list_words" ? (Promise.resolve(many) as never) : real(name, args),
  );
  const { user } = renderPage(<Dictionary />);
  expect(await names()).toHaveLength(100);
  await user.click(screen.getByRole("button", { name: "Show more" }));
  expect(await names()).toHaveLength(200);
  await user.type(screen.getByRole("searchbox"), "Word 17");
  await waitFor(async () => expect((await names()).at(-1)).toBe("Word 17"));
});

test("importing says what came of it", async () => {
  const { user } = renderPage(<Dictionary />);
  await user.click(await screen.findByRole("button", { name: "Import" }));
  expect(await screen.findByText("12 words added, 3 were already there.")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Dismiss" }));
  expect(screen.queryByText(/words added/)).toBeNull();
});

/** Stands in for the recorder: hears the given texts, one per recording. */
function recorder(texts: string[]) {
  const handlers = new Map<string, Set<(payload: never) => void>>();
  const realOn = backend.on;
  const realCall = backend.call;
  const emit = (event: "session" | "level", payload: SessionState | number) =>
    act(() => {
      for (const handler of handlers.get(event) ?? []) handler(payload as never);
    });
  const phase = (next: Partial<SessionState>) => emit("session", { ...IDLE, mode: "practice", ...next });
  const calls: string[] = [];
  vi.spyOn(backend, "on").mockImplementation((event, handler) => {
    if (event !== "session" && event !== "level") return realOn(event, handler);
    const set = handlers.get(event) ?? new Set();
    handlers.set(event, set.add(handler as never));
    return () => set.delete(handler as never);
  });
  vi.spyOn(backend, "call").mockImplementation((name, args) => {
    if (!name.endsWith("_dictation")) return realCall(name, args);
    calls.push(name);
    if (name === "start_dictation") setTimeout(() => phase({ phase: "listening" }));
    if (name === "stop_dictation")
      setTimeout(() => {
        phase({ phase: "hearing" });
        const text = texts.shift();
        phase(text ? { phase: "written", live: { settled: text, moving: "" } } : { phase: "nothingHeard" });
      });
    return Promise.resolve(null) as never;
  });
  return {
    calls,
    /** A word and the silence after it. */
    async speak(time: number) {
      await screen.findByText(new RegExp(`${time} of 3`));
      await act(() => new Promise((done) => setTimeout(done, 5)));
      for (let i = 0; i < 6; i++) emit("level", 180);
      for (let i = 0; i < 16; i++) emit("level", 8);
    },
  };
}

test("Say it records three times by itself and fills in what Talx got wrong", async () => {
  const { calls, speak } = recorder(["Sir sha.", "Seersha", "Sir sha"]);
  const { user } = renderPage(<Dictionary />);
  await list();
  await user.click(screen.getByRole("button", { name: "Say it" }));
  expect(screen.getByText("Write the word first, then say it.")).toBeTruthy();
  await user.keyboard("Saoirse");
  await user.click(screen.getByRole("button", { name: "Say it" }));
  for (const time of [1, 2, 3]) await speak(time);
  expect(await screen.findByDisplayValue("sir sha, seersha")).toBeTruthy();
  expect(calls.filter((name) => name === "start_dictation")).toHaveLength(3);
  expect(calls).not.toContain("cancel_dictation");
});

test("Say it tells when it heard nothing, and Escape stops it", async () => {
  const { calls, speak } = recorder([]);
  const { user } = renderPage(<Dictionary />);
  await list();
  await user.type(screen.getByLabelText("Word or name"), "Saoirse");
  await user.click(screen.getByRole("button", { name: "Say it" }));
  await speak(1);
  expect((await screen.findByText(/Talx heard nothing/)).getAttribute("role")).toBe("alert");
  await user.click(screen.getByRole("button", { name: "Say it" }));
  await user.keyboard("{Escape}");
  expect(calls.at(-1)).toBe("cancel_dictation");
  expect(screen.getByRole("button", { name: "Say it" })).toBeTruthy();
});
