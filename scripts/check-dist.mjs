#!/usr/bin/env node
// Checks that the production build (dist-web/) does not contain the e2e bridge.
// shared/core/bridge.ts branches to e2e-bridge.ts when import.meta.env.MODE === "e2e",
// and Vite removes that branch from the production build. If it stays and window.__patrolE2e remains, the production app's state can be rewritten from outside
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const DIST = "dist-web";
const FORBIDDEN = "__patrolE2e";

const walk = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    return entry.isDirectory() ? walk(path) : [path];
  });

const leaked = walk(DIST).filter((file) => readFileSync(file, "utf8").includes(FORBIDDEN));

if (leaked.length > 0) {
  console.error(leaked.map((file) => `${file}: ${FORBIDDEN} is still present`).join("\n"));
  console.error(
    "The production build contains the e2e bridge. Make sure the import.meta.env.MODE === \"e2e\" branch in shared/core/bridge.ts is removed from the production build",
  );
  process.exit(1);
}
