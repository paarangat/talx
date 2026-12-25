import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**"] },
  },
  build: {
    // The oldest web views Talx runs in: WKWebView on macOS 13.3 and WebKitGTK 2.40.
    target: "safari16.4",
    rolldownOptions: { input: { main: "index.html", pill: "pill.html" } },
  },
  test: {
    environment: "jsdom",
    environmentOptions: { jsdom: { url: "http://localhost/?still" } },
    setupFiles: ["src/mock/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}"],
    restoreMocks: true,
    // A whole window in jsdom takes its time on a busy machine.
    testTimeout: 30_000,
  },
});
