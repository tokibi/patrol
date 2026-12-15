#!/usr/bin/env node
// Git hooks and CI call only the scripts in package.json.
// .githooks/ holds only pre-commit, and its only command is the single line exec pnpm verify:staged.
// A run: in ci.yml may use only commands on the allow list in hooks-policy.mjs, and a paths-ignore: must list the docs paths that the hook skips
import { readdirSync, readFileSync } from "node:fs";

import { ciViolations, hookFileViolations, preCommitViolations } from "./hooks-policy.mjs";

const violations = [
  ...hookFileViolations(readdirSync(".githooks")),
  ...preCommitViolations(readFileSync(".githooks/pre-commit", "utf8")),
  ...ciViolations(readFileSync(".github/workflows/ci.yml", "utf8")),
];

if (violations.length > 0) {
  console.error(violations.join("\n"));
  process.exit(1);
}
