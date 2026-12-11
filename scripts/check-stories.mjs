#!/usr/bin/env node
// すべての UI コンポーネントにストーリーがあり、そのタイトルが <層>/<フォルダ>/<コンポーネント名> であることを検証する。
// src/ui/ 以下の .tsx（*.stories.tsx と *.test.tsx を除く）が対象。
// 例: src/ui/shared/ui/push-button.tsx → shared/ui/PushButton
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, join, relative } from "node:path";

const UI_ROOT = "src/ui";

// ストーリーを持たないファイル。足すときは理由を書く
const NO_STORY = new Map([
  ["src/ui/app/app.tsx", "アプリのルート。PanelPage のストーリーが同じ画面を描画する"],
  [
    "src/ui/shared/storybook/surfaces.tsx",
    "ストーリー用のデコレータ。UI コンポーネントではなく、描画するものを持たない",
  ],
  [
    "src/ui/shared/i18n/context.tsx",
    "LocaleProvider と useMessages などのフック。見た目を持たない",
  ],
]);

const walk = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    return entry.isDirectory() ? walk(path) : [path];
  });

const pascalCase = (stem) =>
  stem
    .split("-")
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
    .join("");

const errors = [];

const components = walk(UI_ROOT)
  .filter(
    (path) =>
      path.endsWith(".tsx") && !path.endsWith(".stories.tsx") && !path.endsWith(".test.tsx"),
  )
  .toSorted();

for (const allowed of NO_STORY.keys()) {
  if (!existsSync(allowed)) {
    errors.push(`${allowed}: NO_STORY に載っているが存在しない。scripts/check-stories.mjs から消す`);
  }
}

for (const file of components) {
  if (NO_STORY.has(file)) {
    continue;
  }
  const stem = basename(file, ".tsx");
  const story = file.replace(/\.tsx$/u, ".stories.tsx");
  if (!existsSync(story)) {
    errors.push(
      `${file}: ストーリーがない。${story} を作り、状態ごとにストーリーを足す。見た目を持たないファイルなら scripts/check-stories.mjs の NO_STORY に理由を書いて足す`,
    );
    continue;
  }
  const [layer, folder] = relative(UI_ROOT, file).split("/");
  const expected = `${layer}/${folder}/${pascalCase(stem)}`;
  const actual = /^ {2}title: "([^"]+)"/mu.exec(readFileSync(story, "utf8"))?.[1];
  if (actual !== expected) {
    errors.push(
      `${story}: title が ${actual === undefined ? "見つからない" : `"${actual}"`}。"${expected}" にする`,
    );
  }
}

if (errors.length > 0) {
  console.error(errors.join("\n"));
  console.error(`\n${errors.length} 件。UI コンポーネントには、同じフォルダに <名前>.stories.tsx を置く`);
  process.exit(1);
}
