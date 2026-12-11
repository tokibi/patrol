import { describe, expect, it } from "vitest";

import { middleTruncated, pushOutStart } from "./typography";

/** Monospaced wrapping where `perLine` characters fit on one line. Returns the y coordinate of the top of each line */
const wrapAt = (perLine: number) => (index: number) =>
  Math.floor(index / perLine) * 17;

describe("pushOutStart", () => {
  it("moves the last two characters together when one character would be alone", () => {
    // Wrapping every 8 characters leaves only "け" on the second line
    expect(pushOutStart("あいうえおかきくけ", wrapAt(8), 17)).toBe(7);
  });

  it("does nothing when the second line already has several characters", () => {
    expect(pushOutStart("あいうえおかきくけこ", wrapAt(8), 17)).toBeNull();
  });

  it("does nothing for a title that fits on one line", () => {
    expect(pushOutStart("あいうえお", wrapAt(8), 17)).toBeNull();
  });

  it("does nothing for a title that needs more than two lines", () => {
    expect(
      pushOutStart("あいうえおかきくけこさしすせそたちつてと", wrapAt(8), 17)
    ).toBeNull();
  });

  it("moves a lone Latin word together with the word before it", () => {
    const text = "あいうえお foo bar";
    // A wrap where only the last word "bar" ends up on the second line
    const lineTop = (index: number) => (index >= text.indexOf("bar") ? 17 : 0);
    expect(pushOutStart(text, lineTop, 17)).toBe(text.indexOf("foo"));
  });
});

const fitsWithin = (limit: number) => (text: string) => text.length <= limit;

describe("middleTruncated", () => {
  it("keeps a text that fits", () => {
    expect(middleTruncated("build", fitsWithin(10))).toBe("build");
  });

  it("keeps the head and the tail around an ellipsis", () => {
    expect(middleTruncated("test / unit (ubuntu-latest)", fitsWithin(11))).toBe(
      "test …test)"
    );
  });

  it("gives the longer half to the head when the kept length is odd", () => {
    const result = middleTruncated("abcdefghijklmnop", fitsWithin(8));
    expect(result).toBe("abcd…nop");
  });

  it("falls back to the ellipsis alone when nothing fits", () => {
    expect(middleTruncated("abcdef", fitsWithin(0))).toBe("…");
  });
});
