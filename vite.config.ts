import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  // Tauri が devUrl（src-tauri/tauri.conf.json）として開くため、ポートを固定する
  server: { port: 1420, strictPort: true },
  // dist/ は Swift 版のリリースの zip の置き場なので、Vite の出力は別のディレクトリにする（Vite は出力先を空にする）
  build: { outDir: "dist-web", target: "es2022" },
  test: {
    include: ["src/**/*.test.{ts,tsx}"],
  },
});
