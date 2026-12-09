import { describe, expect, it } from "vitest";

import { isQuitKey } from "./use-quit-key";

const key = (init: Partial<Parameters<typeof isQuitKey>[0]>) => ({
  key: "",
  metaKey: false,
  shiftKey: false,
  altKey: false,
  ctrlKey: false,
  isComposing: false,
  ...init,
});

describe("isQuitKey", () => {
  it("accepts command-Q only", () => {
    expect(isQuitKey(key({ key: "q", metaKey: true }))).toBe(true);
    expect(isQuitKey(key({ key: "Q", metaKey: true }))).toBe(true);
    expect(isQuitKey(key({ key: "q" }))).toBe(false);
    expect(isQuitKey(key({ key: "w", metaKey: true }))).toBe(false);
    expect(isQuitKey(key({ key: "q", metaKey: true, shiftKey: true }))).toBe(
      false
    );
    expect(isQuitKey(key({ key: "q", metaKey: true, altKey: true }))).toBe(
      false
    );
    expect(isQuitKey(key({ key: "q", metaKey: true, ctrlKey: true }))).toBe(
      false
    );
  });

  it("ignores a key pressed while composing text", () => {
    expect(isQuitKey(key({ key: "q", metaKey: true, isComposing: true }))).toBe(
      false
    );
  });
});
