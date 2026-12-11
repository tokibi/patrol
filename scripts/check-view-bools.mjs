#!/usr/bin/env node
// コアが UI に渡す型に、can で始まる真偽値を並べていないか確認する。規則は view-bools.mjs
import { readdirSync, readFileSync } from "node:fs";

import { viewBoolViolations } from "./view-bools.mjs";

const DIR = "src/ui/shared/core/generated";

const violations = readdirSync(DIR)
  .filter((name) => name.endsWith(".ts"))
  .flatMap((name) => viewBoolViolations(`${DIR}/${name}`, readFileSync(`${DIR}/${name}`, "utf8")));

if (violations.length > 0) {
  console.error(violations.join("\n"));
  process.exit(1);
}
