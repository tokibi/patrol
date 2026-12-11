import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

import { e2eSymbols } from "./e2e/symbols.ts";

export default defineConfig(({ mode }) => ({
  // e2e のときだけ、シェルの `patrol-symbol` スキームの代わりにSFシンボルを返す
  plugins: [react(), tailwindcss(), ...(mode === "e2e" ? [e2eSymbols()] : [])],
  // Tauri が devUrl（src-tauri/tauri.conf.json）として開くため、ポートを固定する
  server: { port: 1420, strictPort: true },
  // dist/ はリリース用の zip の置き場なので、Vite の出力は別のディレクトリにする（Vite は出力先を空にする）
  build: { outDir: "dist-web", target: "es2022" },
  test: {
    // The check scripts in scripts/ split their decision logic into modules, which are tested here
    include: ["src/**/*.test.{ts,tsx}", "scripts/**/*.test.mjs"],
  },
}));
