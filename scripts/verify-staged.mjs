#!/usr/bin/env node
// The pre-commit hook runs this. It runs pnpm verify, except when only docs are staged (the paths are in hooks-policy.mjs).
// It reads the index as git hands it over, so the environment is left alone: git sets GIT_INDEX_FILE for git commit -a and git commit <path>
import { spawnSync } from "node:child_process";

import { isDocsOnly } from "./hooks-policy.mjs";

// --no-renames lists the old path of a move too, so moving src/x.ts to docs/x.ts is not docs only
const staged = spawnSync("git", ["diff", "--cached", "--name-only", "--no-renames", "-z"], {
  encoding: "utf8",
  maxBuffer: 64 * 1024 * 1024,
});
if (staged.status !== 0) {
  console.error(staged.stderr);
  process.exit(staged.status ?? 1);
}

if (isDocsOnly(staged.stdout.split("\0").filter((path) => path !== ""))) {
  console.log("Only docs are staged, so pnpm verify is skipped.");
  process.exit(0);
}

process.exit(spawnSync("pnpm", ["verify"], { stdio: "inherit" }).status ?? 1);
