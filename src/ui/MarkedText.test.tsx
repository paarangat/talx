import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import type { Mark } from "../lib/bindings";
import { MarkedText } from "./MarkedText";

const marks: Mark[] = [
  { kind: "removed", text: "um", change: null },
  { kind: "removed", text: "hi", change: null },
  { kind: "added", text: "Hi", change: null },
  { kind: "same", text: " ", change: null },
  { kind: "removed", text: "daniel", change: null },
  { kind: "added", text: "Ilya", change: null },
  { kind: "same", text: " it works", change: null },
];

test("shows what was written, or that together with what is gone", () => {
  const { container, rerender } = render(<MarkedText marks={marks} show={false} />);
  expect(container).toHaveProperty("textContent", "Hi Ilya it works");
  rerender(<MarkedText marks={marks} show />);
  // "hi" to "Hi" is not worth a struck-out word.
  expect([...container.querySelectorAll("del")].map((del) => del.textContent)).toEqual([
    "[taken out: um]",
    "[taken out: daniel]",
  ]);
  expect([...container.querySelectorAll("ins")].map((ins) => ins.textContent)).toEqual([
    "Hi",
    "[added: Ilya]",
  ]);
});
