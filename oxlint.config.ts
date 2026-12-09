import { defineConfig } from "oxlint";
import core from "ultracite/oxlint/core";
import react from "ultracite/oxlint/react";

import { IGNORE_PATTERNS } from "./ignore-patterns.ts";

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
      // コアとの通信は src/ui/shared/core/ だけが担う。ほかの層は、そこの公開 API（useViewState と dispatch）を使う
      files: ["src/**/*.{ts,tsx}"],
      rules: {
        "no-restricted-imports": [
          "error",
          {
            patterns: [
              {
                group: ["@tauri-apps/**"],
                message:
                  "@tauri-apps/api は src/ui/shared/core/ だけが import できる。コアとの通信は useViewState と dispatch を使う",
              },
            ],
          },
        ],
      },
    },
    {
      files: ["src/ui/shared/core/**"],
      rules: {
        "no-restricted-imports": "off",
      },
    },
  ],
});
