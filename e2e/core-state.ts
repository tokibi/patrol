/**
 * 画面の状態は、実際のコアが作る。フィクスチャをコアに読ませ、操作を適用した後の `ViewState` を、
 * コアのexample(`crates/core/examples/e2e_view_state.rs`)から受け取る。UI側には状態の作り方を持たない
 */
import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import type { Action } from "../src/ui/shared/core/generated/Action.ts";
import type { ViewState } from "../src/ui/shared/core/generated/ViewState.ts";

const REPO = path.join(import.meta.dirname, "..");

/** `fixture` はフィクスチャのファイル(リポジトリからの相対パス)。`actions` は、読み込み後に順に適用する操作 */
export const coreViewState = (
  fixture: string,
  actions: Action[] = []
): ViewState => {
  const args = [
    "run",
    "-q",
    "-p",
    "patrol-core",
    "--example",
    "e2e_view_state",
    "--",
    path.join(REPO, fixture),
  ];
  if (actions.length > 0) {
    const file = path.join(
      mkdtempSync(path.join(tmpdir(), "patrol-e2e-")),
      "actions.json"
    );
    writeFileSync(file, JSON.stringify(actions));
    args.push(file);
  }
  return JSON.parse(
    execFileSync("cargo", args, {
      cwd: REPO,
      maxBuffer: 64 * 1024 * 1024,
    }).toString()
  ) as ViewState;
};
