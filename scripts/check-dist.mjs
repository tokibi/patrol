#!/usr/bin/env node
// 本番のビルド（dist-web/）に e2e 用のブリッジが入っていないことを検証する。
// shared/core/bridge.ts は import.meta.env.MODE === "e2e" で e2e-bridge.ts に分岐し、
// Vite が本番のビルドからその分岐を消す。消えずに window.__patrolE2e が残ると、本番のアプリが外から状態を書き換えられる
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
  console.error(leaked.map((file) => `${file}: ${FORBIDDEN} が残っている`).join("\n"));
  console.error(
    "本番のビルドに e2e 用のブリッジが入っている。shared/core/bridge.ts の import.meta.env.MODE === \"e2e\" の分岐が、本番のビルドから消えるようにする",
  );
  process.exit(1);
}
