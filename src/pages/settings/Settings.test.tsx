import { act, screen, waitFor } from "@testing-library/react";
import axe from "axe-core";
import { beforeEach, expect, test } from "vitest";
import { go } from "../../lib/router";
import { renderPage } from "../../mock/testing";
import Settings from "./index";
import { settingsIndex } from "./searchIndex";
import { SECTIONS } from "./sections";
import { openSettings, startOver, stored } from "./testing";

beforeEach(startOver);

test.each(SECTIONS.map(({ slug }) => slug))(
  "%s: search finds its rows, and nothing is in the way",
  async (slug) => {
    const { container } = await openSettings(slug);
    const ids = settingsIndex
      .filter(({ to }) => to.startsWith(`settings/${slug}#`))
      .map(({ to }) => to.split("#")[1]);
    expect(ids.length).toBeGreaterThan(0);
    await waitFor(() => expect(ids.filter((id) => !document.getElementById(id ?? ""))).toEqual([]));

    const { violations } = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
    expect(violations.map(({ id, nodes }) => [id, nodes[0]?.html])).toEqual([]);
  },
);

test("every search entry leads to a section that exists", () => {
  const slugs = SECTIONS.map(({ slug }) => slug);
  const lost = settingsIndex.filter(({ to }) => !slugs.includes(to.split(/[/#]/)[1] ?? ""));
  expect(lost).toEqual([]);
});

test("a link to one setting puts the focus there", async () => {
  act(() => go("settings/sound#pause"));
  renderPage(<Settings />);
  await waitFor(() => expect(document.activeElement?.id).toBe("pause"));
});

test("an unknown address shows the first section", async () => {
  act(() => go("settings/nowhere"));
  renderPage(<Settings />);
  await screen.findByRole("link", { name: "General", current: "page" });
});

test("a switch saves at once, and only itself", async () => {
  const before = await stored();
  const { user } = await openSettings("general");
  await user.click(await screen.findByRole("switch", { name: "End with a space" }));
  await waitFor(async () =>
    expect(await stored()).toEqual({
      ...before,
      output: { ...before.output, trailingSpace: !before.output.trailingSpace },
    }),
  );
});

test("keeping things for a shorter time can be taken back", async () => {
  const { user } = await openSettings("privacy");
  await user.click(await screen.findByRole("combobox", { name: "Keep my dictations" }));
  await user.click(await screen.findByRole("option", { name: "7 days" }));
  await screen.findByText("Dictations older than this will be deleted.");
  expect((await stored()).privacy.history).toBe("days7");
  await user.click(screen.getByRole("button", { name: "Undo" }));
  await waitFor(async () => expect((await stored()).privacy.history).toBe("forever"));
});

test("erasing everything needs the word first", async () => {
  const { user } = await openSettings("privacy");
  await user.click(await screen.findByRole("button", { name: "Erase…" }));
  const erase = await screen.findByRole("button", { name: "Erase everything" });
  expect(erase).toHaveProperty("disabled", true);
  await user.type(screen.getByRole("textbox", { name: /Type “erase”/ }), "Erase");
  expect(erase).toHaveProperty("disabled", false);
  await user.click(erase);
  await screen.findByText("Everything was erased.");
});
