#!/usr/bin/env node
// Checks that code comments are written in English. It reads the comments of tracked .rs, .swift, .ts, .tsx, .mjs, .css and .json files,
// and the # comments of TOML, YAML, shell, Makefile, .gitignore and Git hook files. The rule is in comment-language.mjs
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { basename, extname } from "node:path";

import { extractComments, extractHashComments, hasJapanese } from "./comment-language.mjs";

// ts-rs writes these from the Rust doc comments. Fix the Rust side instead
const GENERATED = "src/ui/shared/core/generated/";

// .json is read for the comments in .fallowrc.json. Plain JSON has none, and its strings are skipped
const EXTRACTORS = new Map([
  ...[".rs", ".swift", ".ts", ".tsx", ".mjs", ".css", ".json"].map((ext) => [
    ext,
    (source) => extractComments(source, ext),
  ]),
  ...[".toml", ".sh", ".yml", ".yaml", "Makefile", ".gitignore", "pre-commit"].map((kind) => [
    kind,
    extractHashComments,
  ]),
]);

// A file without an extension (Makefile, .gitignore, .githooks/pre-commit) is known by its name
const kindOf = (path) => extname(path) || basename(path);

const commentsOf = (path) => EXTRACTORS.get(kindOf(path))?.(readFileSync(path, "utf8")) ?? [];

const hits = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 })
  .split("\0")
  .filter((path) => path !== "" && !path.startsWith(GENERATED))
  .flatMap((path) =>
    commentsOf(path)
      .filter(({ text }) => hasJapanese(text))
      .map(({ line, text }) => `${path}:${line}: ${text.trim()}`),
  );

if (hits.length > 0) {
  console.error(hits.join("\n"));
  console.error(
    `\n${hits.length} comment line(s) in Japanese. Write code comments in English. To quote Japanese UI copy, put it in backticks or double quotes`,
  );
  process.exit(1);
}
