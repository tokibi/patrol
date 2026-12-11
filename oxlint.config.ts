import { defineConfig } from "oxlint";
import core from "ultracite/oxlint/core";
import react from "ultracite/oxlint/react";

import { IGNORE_PATTERNS } from "./ignore-patterns.ts";

// When several overrides apply to one file, the later no-restricted-imports replaces the earlier one together with its options.
// So the banned patterns are named here, and each override passes the ones it needs
const TAURI_PATTERN = {
  group: ["@tauri-apps/**"],
  message:
    "Only src/ui/shared/core/ may import @tauri-apps/api. Talk to the core with useViewState and dispatch",
};
// A widget receives only props. Types may be imported from shared/core, so ban by the imported name, not by the path
const WIDGET_CORE_PATTERN = {
  group: ["**/shared/core", "**/shared/core/*"],
  importNames: ["dispatch", "useViewState", "openUrl"],
  message:
    "A widget does not import dispatch, useViewState or openUrl. The page calls dispatch and passes callbacks as props. Dialog and settings widgets receive onAction",
};
// test-view-state.ts is for vitest only. The core builds story state (e2e/story-states.ts and shared/storybook/core-states.ts)
const STORY_PATTERN = {
  group: ["**/test-view-state"],
  message:
    "Do not build ViewState by hand in a story. test-view-state is for vitest only. Add the state to e2e/story-states.ts and read it from shared/storybook/core-states.ts",
};

const restrictImports = (...patterns: object[]) => ({
  "no-restricted-imports": ["error", { patterns }] as [
    "error",
    { patterns: object[] },
  ],
});

export default defineConfig({
  env: core.env,
  extends: [core, react],
  ignorePatterns: [...(core.ignorePatterns ?? []), ...IGNORE_PATTERNS],
  jsPlugins: ["./lint/design-token-plugin.ts"],
  overrides: [
    {
      files: ["src/ui/**/*.{ts,tsx}"],
      rules: {
        "design-token/no-raw-radius": "error",
        "design-token/no-raw-shadow": "error",
        "design-token/no-raw-text-size": "error",
      },
    },
    {
      // Only src/ui/shared/core/ handles communication with the core. Other layers use its public API (useViewState and dispatch)
      files: ["src/**/*.{ts,tsx}"],
      rules: restrictImports(TAURI_PATTERN),
    },
    {
      files: ["src/ui/widgets/**/*.{ts,tsx}"],
      rules: restrictImports(TAURI_PATTERN, WIDGET_CORE_PATTERN),
    },
    {
      files: ["src/**/*.stories.tsx"],
      rules: restrictImports(TAURI_PATTERN, STORY_PATTERN),
    },
    {
      // For a file matched by both overrides above, the later override replaces the earlier one, so pass all three patterns
      files: ["src/ui/widgets/**/*.stories.tsx"],
      rules: restrictImports(TAURI_PATTERN, WIDGET_CORE_PATTERN, STORY_PATTERN),
    },
    {
      files: ["src/ui/shared/core/**"],
      rules: {
        "no-restricted-imports": "off",
      },
    },
  ],
});
