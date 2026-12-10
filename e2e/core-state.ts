/**
 * 画面の状態は、実際のコアが作る。フィクスチャをコアに読ませ、操作を適用した後の `ViewState` を、
 * コアのexample(`crates/core/examples/e2e_view_state.rs`)から受け取る。UI側には状態の作り方を持たない
 */
import { execFileSync, spawnSync } from "node:child_process";
import {
  chmodSync,
  copyFileSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import type { Action } from "../src/ui/shared/core/generated/Action.ts";
import type { ViewState } from "../src/ui/shared/core/generated/ViewState.ts";

const REPO = path.join(import.meta.dirname, "..");
const MAX_BUFFER = 64 * 1024 * 1024;

let scratch: string | undefined;

/** このプロセスの作業用ディレクトリ(実行ファイルの複製と、状態ごとの入力)。プロセスの終了時に消す */
const scratchDir = (): string => {
  if (!scratch) {
    const dir = mkdtempSync(path.join(tmpdir(), "patrol-core-state-"));
    process.once("exit", () => rmSync(dir, { recursive: true, force: true }));
    scratch = dir;
  }
  return scratch;
};

/** 実行ファイルを用意し直す回数と、その間隔(ms) */
const ATTEMPTS = 5;
const RETRY_DELAY = 300;

interface CargoMessage {
  reason?: string;
  target?: { name?: string };
  executable?: string | null;
}

/** exampleをビルドし、cargo が報告する実行ファイルのパスを返す(`CARGO_TARGET_DIR` などで置き場が変わるため、パスは cargo に聞く) */
const buildExample = (): string => {
  const output = execFileSync(
    "cargo",
    [
      "build",
      "-q",
      "-p",
      "patrol-core",
      "--example",
      "e2e_view_state",
      "--message-format=json",
    ],
    { cwd: REPO, maxBuffer: MAX_BUFFER }
  ).toString();
  const artifact = output
    .split("\n")
    .filter((line) => line.startsWith("{"))
    .map((line) => JSON.parse(line) as CargoMessage)
    .find(
      (message) =>
        message.reason === "compiler-artifact" &&
        message.target?.name === "e2e_view_state"
    );
  if (!artifact?.executable) {
    throw new Error("cargo did not report the e2e_view_state executable");
  }
  return artifact.executable;
};

/**
 * 実行ファイルを、このプロセスだけの場所へ複製して、起動できるか確かめる。成功したら複製のパス、しなければ null。
 * 別のプロセスの `cargo build` は、最新のときにも実行ファイルを置き直す。macOSは、その最中の実行ファイルを起動するとKillするため、
 * 置き場から直接は起動しない
 */
const copyExample = (executable: string): string | null => {
  const copy = path.join(
    mkdtempSync(path.join(scratchDir(), "bin-")),
    "e2e_view_state"
  );
  try {
    copyFileSync(executable, copy);
    chmodSync(copy, 0o755);
  } catch {
    // 複製の最中に、置き直された
    return null;
  }
  // 引数がないと使い方を出して終わる。Killされた場合だけ、シグナルが残る
  const probe = spawnSync(copy, { stdio: "ignore" });
  return probe.signal || probe.error ? null : copy;
};

let binary: string | undefined;

/**
 * exampleの実行ファイル(プロセスにつき1度だけ用意する)。
 * 状態を作るたびに `cargo run` を起こすと、1回に1秒以上かかるため、ビルドは1度にして、複製を直接起動する
 */
const exampleBinary = (): string => {
  for (let attempt = 0; !binary && attempt < ATTEMPTS; attempt += 1) {
    binary = copyExample(buildExample()) ?? undefined;
    if (!binary) {
      // Atomics.wait で、同期的に待つ
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, RETRY_DELAY);
    }
  }
  if (!binary) {
    throw new Error("could not start the e2e_view_state example");
  }
  return binary;
};

/**
 * `fixture` はフィクスチャのファイル(リポジトリからの相対パス)。`actions` は、読み込み後に順に適用する操作。
 * `patch` は、フィクスチャの最上位のキーを差し替える(ホストのポーリング間隔など、操作では作れない値)
 */
export const coreViewState = (
  fixture: string,
  actions: Action[] = [],
  patch: Record<string, unknown> = {}
): ViewState => {
  const dir = mkdtempSync(path.join(scratchDir(), "state-"));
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
  const args = [fixturePath];
  if (actions.length > 0) {
    const file = path.join(dir, "actions.json");
    writeFileSync(file, JSON.stringify(actions));
    args.push(file);
  }
  const output = execFileSync(exampleBinary(), args, {
    maxBuffer: MAX_BUFFER,
  }).toString();
  return JSON.parse(output) as ViewState;
};

/** シェルがメニューバーに描く1セグメント(SFシンボルと件数) */
export interface MenuBarSegment {
  symbol: string;
  count: number;
}

/** `fixture` を読み込んだコアの、メニューバーのセグメント。描く順に並ぶ */
export const coreMenuBar = (fixture: string): MenuBarSegment[] => {
  const output = execFileSync(
    exampleBinary(),
    ["--menu-bar", path.join(REPO, fixture)],
    { maxBuffer: MAX_BUFFER }
  ).toString();
  return (JSON.parse(output) as { segments: MenuBarSegment[] }).segments;
};
