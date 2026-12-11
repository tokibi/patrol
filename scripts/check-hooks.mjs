#!/usr/bin/env node
// Git フックと CI は package.json の scripts だけを呼び出す（AGENTS.md の Change rules）。
// .githooks/ は pre-commit だけで、その命令は exec pnpm verify の1行。
// ci.yml の run: は hooks-policy.mjs の許可リストにあるコマンドだけ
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
