import { AxeBuilder } from "@axe-core/playwright";
import { expect, type Page, test } from "@playwright/test";

const PAGES = [
  "home",
  "home/year",
  "notes",
  "dictionary",
  "snippets",
  "styles",
  "settings/general",
  "settings/voice",
  "settings/writing",
  "settings/shortcuts",
  "settings/sound",
  "settings/appearance",
  "settings/privacy",
  "settings/about",
];
const SITUATIONS = [
  { name: "light", query: "?theme=light" },
  { name: "dark", query: "?theme=dark" },
  { name: "nothing there yet", query: "?theme=light&empty" },
];
/** The smallest window Talx allows, and the one it starts with. */
const WIDTHS = [
  { width: 720, height: 520 },
  { width: 1120, height: 760 },
];

/** Everything has arrived and nothing moves any more. */
async function settled(page: Page) {
  await page.evaluate(async () => {
    await document.fonts.ready;
    const ending = document.getAnimations().filter((one) => one.effect?.getTiming().iterations !== Infinity);
    await Promise.allSettled(ending.map(({ finished }) => finished));
  });
}

async function expectAccessible(axe: AxeBuilder) {
  const { violations } = await axe.analyze();
  expect(violations.map(({ id, nodes }) => [id, ...nodes.map(({ html }) => html)])).toEqual([]);
}

async function expectGood(page: Page) {
  await page.locator("h1").first().waitFor();
  await settled(page);
  await expectAccessible(new AxeBuilder({ page }));
  // Nothing may stick out to the side.
  const over = await page.evaluate(() =>
    [document.documentElement, ...document.querySelectorAll("main, main *")]
      .filter(
        (one) => /auto|scroll/.test(getComputedStyle(one).overflowX) || one === document.documentElement,
      )
      .filter((one) => one.scrollWidth > one.clientWidth + 1)
      .map((one) => one.outerHTML.slice(0, 120)),
  );
  expect(over).toEqual([]);
}

let errors: string[] = [];
test.beforeEach(({ page }) => {
  errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
});
test.afterEach(() => expect(errors).toEqual([]));

for (const { name, query } of SITUATIONS)
  for (const viewport of WIDTHS)
    test(`every page, ${name}, ${viewport.width} wide`, async ({ page }) => {
      test.slow();
      await page.setViewportSize(viewport);
      for (const path of PAGES)
        await test.step(path, async () => {
          await page.goto(`/${query}#/${path}`);
          await expectGood(page);
        });
    });

test("the largest text and the easy-read font fit into the smallest window", async ({ page }) => {
  test.slow();
  await page.setViewportSize({ width: 720, height: 520 });
  await page.goto("/#/settings/appearance");
  await page.getByRole("radio", { name: "Largest" }).click();
  await page.getByRole("switch", { name: "Easy-read font" }).click();
  for (const path of PAGES)
    await test.step(path, async () => {
      // Without loading the page again, or the made-up data starts over.
      await page.evaluate((next) => {
        location.hash = `#/${next}`;
      }, path);
      await expectGood(page);
    });
});

for (const theme of ["light", "dark"]) {
  test(`a dictation, its changes and the search, ${theme}`, async ({ page }) => {
    await page.goto(`/?theme=${theme}`);
    await page
      .getByRole("link", { name: /numbers|Priya|invoice|contract/ })
      .first()
      .click();
    await expectGood(page);
    await page.getByRole("switch", { name: "Show what changed" }).click();
    await expectGood(page);
    await page.keyboard.press("ControlOrMeta+k");
    await page.getByRole("combobox", { name: "Search" }).fill("theme");
    await page.getByRole("option").first().waitFor();
    await expectGood(page);
  });

  test(`the first start, ${theme}`, async ({ page }) => {
    await page.goto(`/?onboarding&platform=macos&theme=${theme}`);
    for (const step of ["1", "2", "3", "4"]) {
      await page.getByText(`Step ${step} of 4`).waitFor();
      await expectGood(page);
      if (step !== "4") await page.getByRole("button", { name: "Skip" }).click();
    }
  });
}

const FACES = [
  "listening",
  "listening&mode=handsFree",
  "paused&mode=note",
  "hearing",
  "tidying",
  "cancelled",
  "written",
  "nothingHeard",
  "copied&problem=pasteBlocked",
  "copied&problem=secureField",
  "failed&problem=microphoneDenied",
  "failed&problem=offline",
  "failed&problem=keyRejected",
];

for (const theme of ["light", "dark"])
  test(`the pill, ${theme}`, async ({ page }) => {
    test.slow();
    for (const face of FACES)
      await test.step(face, async () => {
        await page.goto(`/pill.html?theme=${theme}&state=${face}`);
        // The made-up session takes its pose a moment after the page has loaded.
        await page.locator("main > :not([data-idle])").first().waitFor();
        await settled(page);
        // A window this small has no headline.
        await expectAccessible(new AxeBuilder({ page }).disableRules("page-has-heading-one"));
      });
  });
