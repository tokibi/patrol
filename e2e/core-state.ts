/**
 * The real core builds the screen state. The test has the core load a fixture and receives the `ViewState` after the actions are applied,
 * from the core example (`crates/core/examples/e2e_view_state.rs`). The UI side has no logic for building state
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

/** The working directory of this process (a copy of the executable, and the input for each state). Removed when the process exits */
const scratchDir = (): string => {
  if (!scratch) {
    const dir = mkdtempSync(path.join(tmpdir(), "patrol-core-state-"));
    process.once("exit", () => rmSync(dir, { recursive: true, force: true }));
    scratch = dir;
  }
  return scratch;
};

/** How many times to prepare the executable again, and the interval between tries (ms) */
const ATTEMPTS = 5;
const RETRY_DELAY = 300;

interface CargoMessage {
  reason?: string;
  target?: { name?: string };
  executable?: string | null;
}

/** Builds the example and returns the executable path that cargo reports (the location changes with `CARGO_TARGET_DIR` and similar, so the path comes from cargo) */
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
 * Copies the executable to a location private to this process and checks that it launches. Returns the copy's path on success, otherwise null.
 * Another process's `cargo build` replaces the executable even when it is up to date. macOS kills an executable that is launched while it is being replaced,
 * so the executable is never launched directly from the build location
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
    // It was replaced during the copy
    return null;
  }
  // With no arguments it prints its usage and exits. A signal remains only when the process was killed
  const probe = spawnSync(copy, { stdio: "ignore" });
  return probe.signal || probe.error ? null : copy;
};

let binary: string | undefined;

/**
 * The example executable (prepared once per process).
 * Running `cargo run` for each state takes over a second each time, so the build runs once and the copy is launched directly
 */
const exampleBinary = (): string => {
  for (let attempt = 0; !binary && attempt < ATTEMPTS; attempt += 1) {
    binary = copyExample(buildExample()) ?? undefined;
    if (!binary) {
      // Waits synchronously with Atomics.wait
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, RETRY_DELAY);
    }
  }
  if (!binary) {
    throw new Error("could not start the e2e_view_state example");
  }
  return binary;
};

/**
 * `fixture` is the fixture file (path relative to the repository). `actions` are the actions applied in order after loading.
 * `patch` replaces top-level keys of the fixture (values that actions cannot produce, such as a host's polling interval)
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

/** One segment the shell draws in the menu bar (an SF symbol and a count) */
export interface MenuBarSegment {
  symbol: string;
  count: number;
}

/** The menu bar segments of the core that loaded `fixture`, in drawing order */
export const coreMenuBar = (fixture: string): MenuBarSegment[] => {
  const output = execFileSync(
    exampleBinary(),
    ["--menu-bar", path.join(REPO, fixture)],
    { maxBuffer: MAX_BUFFER }
  ).toString();
  return (JSON.parse(output) as { segments: MenuBarSegment[] }).segments;
};
