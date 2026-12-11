import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

import { e2eSymbols } from "./e2e/symbols.ts";

export default defineConfig(({ mode }) => ({
  // Only in e2e, returns SF symbols in place of the shell's `patrol-symbol` scheme
  plugins: [react(), tailwindcss(), ...(mode === "e2e" ? [e2eSymbols()] : [])],
  // Tauri opens it as devUrl (src-tauri/tauri.conf.json), so the port is fixed
  server: { port: 1420, strictPort: true },
  // dist/ is where the release zip goes, so Vite's output goes to a different directory (Vite empties its output directory)
  build: { outDir: "dist-web", target: "es2022" },
  test: {
    // The check scripts in scripts/ split their decision logic into modules, which are tested here
    include: ["src/**/*.test.{ts,tsx}", "scripts/**/*.test.mjs"],
  },
}));
