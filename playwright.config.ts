import { defineConfig, devices } from "@playwright/test";

const PORT = 1421;

/**
 * パネルのUIを、実際のWebKitで確かめる。シェル(Tauri)は使わず、状態は実際のコアが作ったものをページへ流し込む
 * (e2e/core-state.ts)。UIが渡した操作は、ページが記録したものを読む(src/ui/shared/core/e2e-bridge.ts)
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
  webServer: {
    command: `pnpm exec vite --mode e2e --port ${PORT} --strictPort`,
    url: `http://localhost:${PORT}`,
    reuseExistingServer: !process.env.CI,
  },
});
