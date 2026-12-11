import { defineConfig } from "oxlint";
import core from "ultracite/oxlint/core";
import react from "ultracite/oxlint/react";

import { IGNORE_PATTERNS } from "./ignore-patterns.ts";

// no-restricted-imports は、同じファイルに複数の override が当たると後のものがオプションごと置き換える。
// そのため禁止パターンはここで名前を付け、各 override が必要な分を並べて渡す
const TAURI_PATTERN = {
  group: ["@tauri-apps/**"],
  message:
    "@tauri-apps/api は src/ui/shared/core/ だけが import できる。コアとの通信は useViewState と dispatch を使う",
};
// ウィジェットは props だけを受け取る。型は shared/core から import してよいので、パスではなく import する名前で禁止する
const WIDGET_CORE_PATTERN = {
  group: ["**/shared/core", "**/shared/core/*"],
  importNames: ["dispatch", "useViewState", "openUrl"],
  message:
    "ウィジェットは dispatch・useViewState・openUrl を import しない。ページが dispatch を呼び出し、コールバックを props で渡す。ダイアログと設定のウィジェットは onAction を受け取る",
};
// test-view-state.ts は vitest 専用。ストーリーの状態はコアが作る（e2e/story-states.ts と shared/storybook/core-states.ts）
const STORY_PATTERN = {
  group: ["**/test-view-state"],
  message:
    "ストーリーで ViewState を手で組み立てない。test-view-state は vitest 専用。e2e/story-states.ts に状態を足し、shared/storybook/core-states.ts から読む",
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
      // コアとの通信は src/ui/shared/core/ だけが担う。ほかの層は、そこの公開 API（useViewState と dispatch）を使う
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
      // 上の2つが重なるファイルは、後の override が前を置き換えるので、3つ全部を渡す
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
