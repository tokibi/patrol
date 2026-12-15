import { describe, expect, it } from "vitest";

import { ciViolations, hookFileViolations, isDocsOnly, preCommitViolations } from "./hooks-policy.mjs";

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
  it("reports no violation when, without the shebang and comments, only exec pnpm verify:staged remains", () => {
    expect(preCommitViolations("#!/bin/sh\n# verify\nexec pnpm verify:staged\n")).toEqual([]);
  });

  it("reports a violation when a command is added", () => {
    expect(preCommitViolations("#!/bin/sh\npnpm fix\nexec pnpm verify:staged\n")).toHaveLength(1);
  });

  it("reports a violation for a different command", () => {
    expect(preCommitViolations("#!/bin/sh\nexec pnpm check\n")).toHaveLength(1);
  });

  it("reports a violation for the old command that always runs everything", () => {
    expect(preCommitViolations("#!/bin/sh\nexec pnpm verify\n")).toHaveLength(1);
  });

  it("reports a violation when there is no command", () => {
    expect(preCommitViolations("#!/bin/sh\n")).toHaveLength(1);
  });
});

describe("isDocsOnly", () => {
  it("is true for a README and an image under docs/", () => {
    expect(isDocsOnly(["README.md", "docs/images/x.webp"])).toBe(true);
  });

  it("is true for LICENSE", () => {
    expect(isDocsOnly(["LICENSE"])).toBe(true);
  });

  it("is false when a source file is mixed in", () => {
    expect(isDocsOnly(["README.md", "src/ui/app.tsx"])).toBe(false);
  });

  it("is false for a README below the root, because *.md matches the root only", () => {
    expect(isDocsOnly(["crates/core/README.md"])).toBe(false);
  });

  it("is true for an empty list, so an amend that only edits the message has nothing new to verify", () => {
    expect(isDocsOnly([])).toBe(true);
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
