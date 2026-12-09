/**
 * 画面の状態は、実際のコアが作る。フィクスチャをコアに読ませ、操作を適用した後の `ViewState` を、
 * コアのexample(`crates/core/examples/e2e_view_state.rs`)から受け取る。UI側には状態の作り方を持たない
 */
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import type { Action } from "../src/ui/shared/core/generated/Action.ts";
import type { ViewState } from "../src/ui/shared/core/generated/ViewState.ts";

const REPO = path.join(import.meta.dirname, "..");

/**
 * `fixture` はフィクスチャのファイル(リポジトリからの相対パス)。`actions` は、読み込み後に順に適用する操作。
 * `patch` は、フィクスチャの最上位のキーを差し替える(ホストのポーリング間隔など、操作では作れない値)
 */
export const coreViewState = (
  fixture: string,
  actions: Action[] = [],
  patch: Record<string, unknown> = {}
): ViewState => {
  const dir = mkdtempSync(path.join(tmpdir(), "patrol-e2e-"));
  let fixturePath = path.join(REPO, fixture);
  if (Object.keys(patch).length > 0) {
    fixturePath = path.join(dir, "fixture.json");
    writeFileSync(
      fixturePath,
      JSON.stringify({
        ...JSON.parse(readFileSync(path.join(REPO, fixture), "utf-8")),
        ...patch,
      })
    );
  }
  const args = [
    "run",
    "-q",
    "-p",
    "patrol-core",
    "--example",
    "e2e_view_state",
    "--",
    fixturePath,
  ];
  if (actions.length > 0) {
    const file = path.join(dir, "actions.json");
    writeFileSync(file, JSON.stringify(actions));
    args.push(file);
  }
  const run = () =>
    execFileSync("cargo", args, {
      cwd: REPO,
      maxBuffer: 64 * 1024 * 1024,
    }).toString();
  // 2つのworkerが同時にcargoを起こすと、まれに失敗する。1度だけやり直す
  let output: string;
  try {
    output = run();
  } catch {
    output = run();
  }
  return JSON.parse(output) as ViewState;
};
