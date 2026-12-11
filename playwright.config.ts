import { defineConfig, devices } from "@playwright/test";

const PORT = 1421;
/** Storybook dev server. It does not collide with `pnpm storybook` (6006) if the user is running that */
const STORYBOOK_PORT = 6007;

/**
 * Checks the panel UI and every Storybook story in real WebKit. It does not use the shell (Tauri); it feeds the page the state that the real core built
 * (e2e/core-state.ts). The actions the UI passed are read from what the page recorded (src/ui/shared/core/e2e-bridge.ts)
 */
export default defineConfig({
  testDir: "e2e",
  testMatch: "**/*.spec.ts",
  outputDir: "test-results",
  reporter: [["list"]],
  workers: 2,
  use: {
    baseURL: `http://localhost:${PORT}`,
    ...devices["Desktop Safari"],
    locale: "ja-JP",
    timezoneId: "Asia/Tokyo",
    deviceScaleFactor: 2,
  },
  projects: [{ name: "webkit" }],
  webServer: [
    {
      command: `pnpm exec vite --mode e2e --port ${PORT} --strictPort`,
      url: `http://localhost:${PORT}`,
      reuseExistingServer: !process.env.CI,
    },
    {
      // storybook.spec.ts checks the rendering of every story
      command: `pnpm exec storybook dev --port ${STORYBOOK_PORT} --exact-port --ci`,
      url: `http://127.0.0.1:${STORYBOOK_PORT}/index.json`,
      reuseExistingServer: !process.env.CI,
    },
  ],
});
