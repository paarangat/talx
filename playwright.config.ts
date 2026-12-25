import { defineConfig } from "@playwright/test";

const address = "http://localhost:1420";

// The interface with made-up data, in a real browser. See `src/mock`.
export default defineConfig({
  testDir: "e2e",
  forbidOnly: Boolean(process.env.CI),
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "list",
  use: {
    baseURL: address,
    // On your own computer the Chrome you already have is good enough.
    channel: process.env.CI ? undefined : "chrome",
    screenshot: "only-on-failure",
  },
  webServer: { command: "pnpm dev", url: address, reuseExistingServer: !process.env.CI },
});
