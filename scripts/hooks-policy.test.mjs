import { describe, expect, it } from "vitest";

import { ciViolations, hookFileViolations, preCommitViolations } from "./hooks-policy.mjs";

describe("hookFileViolations", () => {
  it("pre-commit だけなら違反なし", () => {
    expect(hookFileViolations(["pre-commit"])).toEqual([]);
  });

  it("ほかのフックは違反にする", () => {
    expect(hookFileViolations(["pre-commit", "pre-push"])).toEqual([
      expect.stringContaining(".githooks/pre-push"),
    ]);
  });
});

describe("preCommitViolations", () => {
  it("シバンとコメントを除いて exec pnpm verify だけなら違反なし", () => {
    expect(preCommitViolations("#!/bin/sh\n# 検証\nexec pnpm verify\n")).toEqual([]);
  });

  it("命令が増えたら違反にする", () => {
    expect(preCommitViolations("#!/bin/sh\npnpm fix\nexec pnpm verify\n")).toHaveLength(1);
  });

  it("別のコマンドは違反にする", () => {
    expect(preCommitViolations("#!/bin/sh\nexec pnpm check\n")).toHaveLength(1);
  });

  it("命令が1行もなくても違反にする", () => {
    expect(preCommitViolations("#!/bin/sh\n")).toHaveLength(1);
  });
});

describe("ciViolations", () => {
  const workflow = (...commands) =>
    `jobs:\n  verify:\n    steps:\n${commands.map((command) => `      - run: ${command}\n`).join("")}`;

  it("許可したコマンドだけなら違反なし", () => {
    const text = workflow("rustup toolchain install", "pnpm install --frozen-lockfile", "pnpm verify");
    expect(ciViolations(text)).toEqual([]);
  });

  it("uses のステップや with は run: として読まない", () => {
    expect(ciViolations("steps:\n  - uses: actions/checkout@v7\n    with:\n      node-version: 24\n")).toEqual([]);
  });

  it("許可外のコマンドは違反にする", () => {
    expect(ciViolations(workflow("pnpm verify", "cargo test"))).toEqual([
      expect.stringContaining("run: cargo test"),
    ]);
  });

  it("run: に続くブロックは違反にする", () => {
    expect(ciViolations("steps:\n  - name: x\n    run: |\n      pnpm verify\n")).toHaveLength(1);
  });
});
