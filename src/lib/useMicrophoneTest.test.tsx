import { act, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { backend } from "../mock";
import { renderWindow } from "../mock/testing";
import { Microphone } from "../onboarding/Microphone";
import type { Way } from "../onboarding/steps";
import { MicrophoneTest } from "../pages/settings/parts/MicrophoneTest";
import type { Microphone as Device, Problem } from "./bindings";

afterEach(() => vi.restoreAllMocks());

const UNPLUGGED: Problem = {
  kind: "microphoneMissing",
  message: "The microphone was unplugged.",
  action: null,
};

/** Stands in for a computer with these microphones, whose cable somebody can pull. */
function computer(devices: Device[] | null) {
  const realOn = backend.on;
  const realCall = backend.call;
  const failed = new Set<(problem: Problem) => void>();
  const asked: boolean[] = [];
  vi.spyOn(backend, "on").mockImplementation((event, handler) => {
    if (event !== "test-failed") return realOn(event, handler);
    failed.add(handler as never);
    return () => failed.delete(handler as never);
  });
  vi.spyOn(backend, "call").mockImplementation((name, args) => {
    if (name === "test_microphone") asked.push((args as { on: boolean }).on);
    if (name === "list_microphones" && devices) return Promise.resolve(devices) as never;
    return realCall(name, args);
  });
  return { asked, unplug: () => act(() => failed.forEach((tell) => void tell(UNPLUGGED))) };
}

test("the test in the settings ends when the microphone is unplugged, and can start again", async () => {
  const { asked, unplug } = computer(null);
  const { user } = renderWindow(<MicrophoneTest microphone={null} />);
  await user.click(screen.getByRole("button", { name: "Test" }));
  expect(asked).toEqual([true]);
  unplug();
  await screen.findByText(UNPLUGGED.message);
  expect(asked).toEqual([true, false]);
  await user.click(screen.getByRole("button", { name: "Test" }));
  expect(screen.queryByText(UNPLUGGED.message)).toBeNull();
  await screen.findByText("Talx hears you.");
});

const way: Way = { place: "Step 1 of 3", back: null, next: () => {}, goTo: () => {} };

test("the first step says so when there is no microphone, and does not ask to speak", async () => {
  const { asked } = computer([]);
  renderWindow(<Microphone way={way} />);
  await screen.findByText(/^This computer has no microphone yet/);
  expect(asked).not.toContain(true);
});

test("the first step says what went wrong with the microphone", async () => {
  const { asked, unplug } = computer(null);
  renderWindow(<Microphone way={way} />);
  await waitFor(() => expect(asked).toContain(true));
  unplug();
  await screen.findByText(UNPLUGGED.message);
});
