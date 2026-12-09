import type { StorybookConfig } from "@storybook/react-vite";
import { mergeConfig } from "vite";

import { e2eSymbols } from "../e2e/symbols.ts";
import { coreStates } from "./core-states.ts";
import { mockBridge } from "./vite-plugins.ts";

const config: StorybookConfig = {
  framework: "@storybook/react-vite",
  core: { disableTelemetry: true, disableWhatsNewNotifications: true },
  stories: ["../src/**/*.stories.tsx"],
  // react-docgen は使わない。プロップの型はTypeScriptが持つ
  typescript: { reactDocgen: false },
  // アプリの vite.config.ts(React、Tailwind)は、Storybookが自動で読む
  viteFinal: (viteConfig) =>
    mergeConfig(viteConfig, {
      // SFシンボルは、e2eと同じ配信(`/__symbols/`)。画像はライセンス上コミットできないため、ビルドの成果物には入らない
      plugins: [coreStates(), mockBridge(), e2eSymbols()],
    }),
};

export default config;
