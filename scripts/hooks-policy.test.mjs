import { describe, expect, it } from "vitest";

import { ciViolations, hookFileViolations, preCommitViolations } from "./hooks-policy.mjs";

describe("hookFileViolations", () => {
  it("reports no violation when only pre-commit exists", () => {
    expect(hookFileViolations(["pre-commit"])).toEqual([]);
  });

  it("reports a violation for another hook", () => {
    expect(hookFileViolations(["pre-commit", "pre-push"])).toEqual([
      expect.stringContaining(".githooks/pre-push"),
    ]);
  });
});

describe("preCommitViolations", () => {
  it("reports no violation when, without the shebang and comments, only exec pnpm verify remains", () => {
    expect(preCommitViolations("#!/bin/sh\n# verify\nexec pnpm verify\n")).toEqual([]);
  });

  it("reports a violation when a command is added", () => {
    expect(preCommitViolations("#!/bin/sh\npnpm fix\nexec pnpm verify\n")).toHaveLength(1);
  });

  it("reports a violation for a different command", () => {
    expect(preCommitViolations("#!/bin/sh\nexec pnpm check\n")).toHaveLength(1);
  });

  it("reports a violation when there is no command", () => {
    expect(preCommitViolations("#!/bin/sh\n")).toHaveLength(1);
  });
});

describe("ciViolations", () => {
  const workflow = (...commands) =>
    `jobs:\n  verify:\n    steps:\n${commands.map((command) => `      - run: ${command}\n`).join("")}`;

  it("reports no violation when only allowed commands are used", () => {
    const text = workflow("rustup toolchain install", "pnpm install --frozen-lockfile", "pnpm verify");
    expect(ciViolations(text)).toEqual([]);
  });

  it("does not read a uses step or with as run:", () => {
    expect(ciViolations("steps:\n  - uses: actions/checkout@v7\n    with:\n      node-version: 24\n")).toEqual([]);
  });

  it("reports a violation for a command that is not allowed", () => {
    expect(ciViolations(workflow("pnpm verify", "cargo test"))).toEqual([
      expect.stringContaining("run: cargo test"),
    ]);
  });

  it("reports a violation for a block after run:", () => {
    expect(ciViolations("steps:\n  - name: x\n    run: |\n      pnpm verify\n")).toHaveLength(1);
  });
});
