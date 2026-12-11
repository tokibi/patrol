import { describe, expect, it } from "vitest";

import { en } from "./messages/en";
import { ja } from "./messages/ja";

// docs/ubiquitous-language.md の「旧称」の表にある、改名済みの用語。UI の文言には現行の用語だけを使う。
// 表に旧称を足したら、ここにも足す
const OLD_TERMS = {
  ja: [
    "タイムライン",
    "ポップオーバー",
    "セクション",
    "フィルタ",
    "作業列",
    "通知列",
    "未読通知",
  ],
  en: [
    "Timeline",
    "Popover",
    "Section",
    "Filter",
    "Work column",
    "Notification column",
    "Unread notification",
  ],
};

// 文言の関数に渡すダミーの引数。文字列・数値・配列（ホスト名の一覧など）の3通りを試す
const PLACEHOLDERS: unknown[] = ["x", 1, ["x"]];

/** 関数の値を、ダミーの引数で呼び出して、返った値を集める。どのダミーでも呼び出せなければ失敗にする */
const call = (fn: (...args: unknown[]) => unknown, path: string): unknown[] => {
  const results = PLACEHOLDERS.flatMap((placeholder) => {
    try {
      return [fn(...Array.from({ length: fn.length }, () => placeholder))];
    } catch {
      return [];
    }
  });
  if (results.length === 0) {
    throw new Error(
      `${path}: ダミーの引数では呼び出せない。old-terms.test.ts の PLACEHOLDERS に足す`
    );
  }
  return results;
};

/** カタログをたどり、文字列の値を（パスつきで）すべて集める */
const collectStrings = (node: unknown, path: string): [string, string][] => {
  if (typeof node === "string") {
    return [[path, node]];
  }
  if (typeof node === "function") {
    return call(node as (...args: unknown[]) => unknown, path).flatMap(
      (value) => collectStrings(value, `${path}()`)
    );
  }
  if (typeof node === "object" && node !== null) {
    return Object.entries(node).flatMap(([key, value]) =>
      collectStrings(value, `${path}.${key}`)
    );
  }
  return [];
};

const containing = (catalog: unknown, terms: string[]) =>
  [
    ...new Set(
      collectStrings(catalog, "messages").flatMap(([path, text]) =>
        terms
          .filter((term) => text.toLowerCase().includes(term.toLowerCase()))
          .map(
            (term) =>
              `${path}: 「${term}」は旧称。docs/ubiquitous-language.md の現行の用語にする`
          )
      )
    ),
  ].toSorted();

describe("UI の文言", () => {
  it("ja.ts に旧称を使わない", () => {
    expect(containing(ja, OLD_TERMS.ja)).toEqual([]);
  });

  it("en.ts に旧称を使わない", () => {
    expect(containing(en, OLD_TERMS.en)).toEqual([]);
  });

  it("カタログの文字列を実際にたどれている", () => {
    expect(collectStrings(ja, "messages").length).toBeGreaterThan(100);
    expect(collectStrings(en, "messages").length).toBeGreaterThan(100);
  });
});
