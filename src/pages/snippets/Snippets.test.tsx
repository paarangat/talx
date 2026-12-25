import { screen, waitFor, within } from "@testing-library/react";
import axe from "axe-core";
import { expect, test } from "vitest";
import { renderPage } from "../../mock/testing";
import Snippets from ".";

const list = () => screen.findByRole("list", { name: "Your snippets" });

test("adds a snippet with a date and several lines", async () => {
  const { user, container } = renderPage(<Snippets />);
  await user.click(await screen.findByRole("button", { name: "Add snippet" }));
  await user.keyboard("invoice mail");
  const text = screen.getByLabelText<HTMLTextAreaElement>("Get");
  await user.type(text, "Hello,{Enter}from  on");
  text.setSelectionRange(12, 12);
  await user.click(screen.getByRole("button", { name: "Date" }));
  expect(text.value).toBe("Hello,\nfrom {date} on");
  expect(document.activeElement).toBe(text);
  expect(screen.getByText("today’s date")).toBeTruthy();
  const { violations } = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
  expect(violations.map(({ id, nodes }) => [id, nodes[0]?.html])).toEqual([]);
  await user.keyboard("{Control>}{Enter}{/Control}");
  expect(await within(await list()).findByText("invoice mail")).toBeTruthy();
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Add snippet" }));
});

test("the same words twice are refused", async () => {
  const { user } = renderPage(<Snippets />);
  await user.click(await screen.findByRole("button", { name: "Add snippet" }));
  await user.keyboard("My address!{Enter}");
  expect(await screen.findByText("There is already a snippet called “my address”.")).toBeTruthy();
});

test("Escape loses nothing that was written", async () => {
  const { user } = renderPage(<Snippets />);
  await user.click(await screen.findByRole("button", { name: "Add snippet" }));
  await user.keyboard("half a thought{Escape}");
  const add = screen.getByRole("button", { name: "Add snippet" });
  expect(document.activeElement).toBe(add);
  await user.click(add);
  expect(screen.getByDisplayValue("half a thought")).toBeTruthy();
});

test("changes in place, deletes, and Undo brings it back", async () => {
  const { user } = renderPage(<Snippets />);
  await user.click(await screen.findByRole("button", { name: "Edit sign off" }));
  const form = screen.getByRole("form", { name: "Edit sign off" });
  const text = within(form).getByLabelText("Get");
  await user.clear(text);
  await user.type(text, "Cheers");
  await user.click(within(form).getByRole("button", { name: "Save" }));
  expect(await within(await list()).findByText("Cheers")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Delete sign off" }));
  await waitFor(() => expect(screen.queryByText("Cheers")).toBeNull());
  await user.click(await screen.findByRole("button", { name: "Undo" }));
  expect(await screen.findByText("Cheers")).toBeTruthy();
});
