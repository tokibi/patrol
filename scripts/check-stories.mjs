#!/usr/bin/env node
// Checks that every UI component has a story and that its title is <layer>/<folder>/<ComponentName>.
// It covers the .tsx files under src/ui/ (except *.stories.tsx and *.test.tsx).
// Example: src/ui/shared/ui/push-button.tsx → shared/ui/PushButton
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, join, relative } from "node:path";

const UI_ROOT = "src/ui";

// Files without a story. Write the reason when you add one
const NO_STORY = new Map([
  ["src/ui/app/app.tsx", "The app root. The PanelPage story renders the same screen"],
  [
    "src/ui/shared/storybook/surfaces.tsx",
    "A decorator for stories. It is not a UI component and renders nothing",
  ],
  [
    "src/ui/shared/i18n/context.tsx",
    "LocaleProvider and hooks such as useMessages. It has no visuals",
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
    errors.push(`${allowed}: is listed in NO_STORY but does not exist. Remove it from scripts/check-stories.mjs`);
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
      `${file}: has no story. Create ${story} and add a story for each state. If the file has no visuals, add it to NO_STORY in scripts/check-stories.mjs with the reason`,
    );
    continue;
  }
  const [layer, folder] = relative(UI_ROOT, file).split("/");
  const expected = `${layer}/${folder}/${pascalCase(stem)}`;
  const actual = /^ {2}title: "([^"]+)"/mu.exec(readFileSync(story, "utf8"))?.[1];
  if (actual !== expected) {
    errors.push(
      `${story}: title is ${actual === undefined ? "missing" : `"${actual}"`}. Make it "${expected}"`,
    );
  }
}

if (errors.length > 0) {
  console.error(errors.join("\n"));
  console.error(`\n${errors.length} error(s). Put <name>.stories.tsx in the same folder as each UI component`);
  process.exit(1);
}
