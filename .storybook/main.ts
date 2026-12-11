import type { StorybookConfig } from "@storybook/react-vite";
import { mergeConfig } from "vite";

import { e2eSymbols } from "../e2e/symbols.ts";
import { coreStates } from "./core-states.ts";
import { mockBridge } from "./vite-plugins.ts";

const config: StorybookConfig = {
  framework: "@storybook/react-vite",
  core: { disableTelemetry: true, disableWhatsNewNotifications: true },
  stories: ["../src/**/*.stories.tsx"],
  // Does not use react-docgen. TypeScript owns the prop types
  typescript: { reactDocgen: false },
  // Storybook loads the app's vite.config.ts (React, Tailwind) automatically
  viteFinal: (viteConfig) =>
    mergeConfig(viteConfig, {
      // SF symbols are served the same way as in e2e (`/__symbols/`). The images cannot be committed because of their license, so they are not part of the build output
      plugins: [coreStates(), mockBridge(), e2eSymbols()],
    }),
};

export default config;
