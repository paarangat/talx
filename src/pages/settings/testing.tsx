import { act, screen } from "@testing-library/react";
import type { Settings as Stored } from "../../lib/bindings";
import { platform } from "../../lib/platform";
import { go } from "../../lib/router";
import { backend } from "../../mock";
import * as sample from "../../mock/data";
import { renderPage } from "../../mock/testing";
import Settings from "./index";
import { SECTIONS } from "./sections";

/** What is saved right now, not what the page shows. */
export const stored = (): Promise<Stored> => backend.call("get_settings", {});

/** The settings of a new installation, for tests that change them. */
export const startOver = () => backend.call("save_settings", { settings: sample.settings(platform) });

/** Opens one part of the settings the way a link to it does. */
export async function openSettings(slug: string) {
  const section = SECTIONS.find((one) => one.slug === slug);
  if (!section) throw new Error(`There is no section "${slug}".`);
  act(() => go(`settings/${slug}`));
  const view = renderPage(<Settings />);
  await screen.findByRole("link", { name: section.label, current: "page" });
  await screen.findAllByRole("heading", { level: 2 });
  return view;
}
