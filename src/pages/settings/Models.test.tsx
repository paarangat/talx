import { screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";
import { openSettings, startOver, stored } from "./testing";

const row = (id: string) => within(document.getElementById(id) as HTMLElement);

beforeEach(startOver);

test("a model is fetched, used and deleted again", async () => {
  const { user } = await openSettings("voice");
  await user.click(await screen.findByRole("button", { name: "Download Whisper Base" }));
  await user.click(await screen.findByRole("button", { name: "Use Whisper Base" }, { timeout: 20_000 }));
  await waitFor(() => row("whisper-base").getByText("In use"));
  expect((await stored()).speech.localModel).toBe("whisper-base");

  // The one in use has no way to delete it, so nobody ends up without a model by accident.
  expect(row("whisper-base").queryByRole("button")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Use Parakeet v3" }));
  await user.click(await screen.findByRole("button", { name: "More for Whisper Base" }));
  await user.click(await screen.findByRole("menuitem", { name: /^Delete and free/ }));
  await screen.findByText("Whisper Base was deleted. You can download it again.");
  await screen.findByRole("button", { name: "Download Whisper Base" });
});

test("an online service is used once it accepts a key, not before", async () => {
  const { user } = await openSettings("voice");
  await user.click(await screen.findByRole("radio", { name: /With an online service/ }));
  await screen.findByText("Not in use yet. Talx switches over as soon as Groq accepts your key.");
  expect((await stored()).speech.place).toBe("device");

  await user.click(screen.getByRole("button", { name: "Save key" }));
  await screen.findByText("Paste your key first.");
  await user.type(screen.getByLabelText("Groq key"), "a wrong key");
  await user.click(screen.getByRole("button", { name: "Save key" }));
  await screen.findByText("Groq did not accept this key.");
  expect((await stored()).speech.place).toBe("device");

  await user.clear(screen.getByLabelText("Groq key"));
  await user.type(screen.getByLabelText("Groq key"), "gsk_0123456789");
  await user.click(screen.getByRole("button", { name: "Save key" }));
  await screen.findByText("Groq accepted your key.");
  await waitFor(async () => expect((await stored()).speech.place).toBe("cloud"));

  // Without the key nothing could be heard, so Talx goes back to the model on this computer.
  await user.click(await screen.findByRole("button", { name: "Remove the Groq key" }));
  await waitFor(async () => expect((await stored()).speech.place).toBe("device"));
});

test("a writing model on this computer is used as soon as it answers", async () => {
  const { user } = await openSettings("writing");
  await user.click(await screen.findByRole("radio", { name: /A model on this computer/ }));
  await waitFor(async () =>
    expect((await stored()).writing).toMatchObject({ provider: "ollama", model: "gemma3:4b" }),
  );
  await user.click(screen.getByRole("radio", { name: /No writing model/ }));
  await waitFor(async () => expect((await stored()).writing.provider).toBeNull());
});

test("a program that is not open is not used, and the page says why", async () => {
  const { user } = await openSettings("writing");
  await user.click(await screen.findByRole("radio", { name: /A model on this computer/ }));
  await waitFor(async () => expect((await stored()).writing.provider).toBe("ollama"));
  await user.click(await screen.findByRole("combobox", { name: "Program" }));
  await user.click(await screen.findByRole("option", { name: /LM Studio/ }));
  await screen.findByText("LM Studio is not running. Open it and try again.");
  expect((await stored()).writing.provider).toBe("ollama");
});

test("the example shows what the cleanup takes out", async () => {
  const { user } = await openSettings("writing");
  await user.click(await screen.findByRole("button", { name: "Tidy it up" }));
  await waitFor(() => expect(row("try").getByRole("status").textContent).not.toBe(""));
  expect(row("try").getByRole("status").querySelector("del")).not.toBeNull();
});
