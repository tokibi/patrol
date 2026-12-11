import { describe, expect, it } from "vitest";

import { extractComments, extractHashComments, hasJapanese } from "./comment-language.mjs";

const texts = (source, ext) => extractComments(source, ext).map((comment) => comment.text.trim());

describe("extractComments", () => {
  it("returns line comments and doc comments without their prefix, with line numbers", () => {
    const source = "let a = 1;\n// plain\n/// doc\n//! inner\n";
    expect(extractComments(source, ".rs")).toEqual([
      { line: 2, text: " plain" },
      { line: 3, text: " doc" },
      { line: 4, text: " inner" },
    ]);
  });

  it("splits a block comment into lines and drops the leading *", () => {
    const source = "/**\n * first line\n * second line\n */\nconst a = 1;";
    expect(extractComments(source, ".ts")).toEqual([
      { line: 1, text: "" },
      { line: 2, text: " first line" },
      { line: 3, text: " second line" },
      { line: 4, text: " " },
    ]);
  });

  it("does not treat // inside a string literal as a comment", () => {
    expect(texts('const url = "https://example.com"; // after', ".ts")).toEqual(["after"]);
    expect(texts("const s = `a // b`;\n// after", ".ts")).toEqual(["after"]);
  });

  it("skips Rust raw strings, char literals and lifetimes", () => {
    expect(texts('let s = r#"// not a comment"#; // after', ".rs")).toEqual(["after"]);
    expect(texts("let q = '\"'; // after", ".rs")).toEqual(["after"]);
    expect(texts("fn f<'a>(x: &'a str) {} // after", ".rs")).toEqual(["after"]);
  });

  it("does not treat // as a comment in CSS", () => {
    expect(texts("a { background: url(//cdn/x.png); } /* real */", ".css")).toEqual(["real"]);
  });

  it("counts line breaks inside strings so later line numbers stay right", () => {
    const source = 'const s = "a\\\nb";\n// after';
    expect(extractComments(source, ".ts").at(-1)?.line).toBe(3);
  });
});

describe("extractHashComments", () => {
  it("returns full-line and trailing # comments, and skips the shebang", () => {
    const source = '#!/bin/sh\n# first\nset -eu # second\necho "a # b"\n';
    expect(extractHashComments(source)).toEqual([
      { line: 2, text: " first" },
      { line: 3, text: " second" },
    ]);
  });

  it("does not treat # inside a word or quotes as a comment", () => {
    expect(extractHashComments("x=$#\nname = 'a#b'\n")).toEqual([]);
  });
});

describe("hasJapanese", () => {
  it("finds Japanese in a comment", () => {
    expect(hasJapanese(" 値を返す")).toBe(true);
    expect(hasJapanese(" Returns the value. 値を返す")).toBe(true);
  });

  it("allows Japanese quoted in backticks or double quotes", () => {
    expect(hasJapanese(" Rows of the `未読` tab")).toBe(false);
    expect(hasJapanese(' The button reads "未読に戻す"')).toBe(false);
    expect(hasJapanese(" The button reads “未読に戻す”")).toBe(false);
  });

  it("passes English comments", () => {
    expect(hasJapanese(" Returns the value when it is set.")).toBe(false);
  });
});
