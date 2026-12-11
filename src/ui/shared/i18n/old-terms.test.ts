import { describe, expect, it } from "vitest";

import { en } from "./messages/en";
import { ja } from "./messages/ja";

// 改名済みの用語と、その現行の用語。UI の文言には現行の用語だけを使う。
// 保存キーとコアの型名には旧名が残る(`sections.v1`、`timeline.v1`、`workColumnWidth` など)が、互換のため改名しない
const OLD_TERMS: Record<"ja" | "en", Record<string, string>> = {
  ja: {
    タイムライン: "アクティビティ",
    ポップオーバー: "パネル",
    セクション: "クエリ",
    フィルタ: "クエリ",
    作業列: "フィード",
    通知列: "アクティビティ",
    未読通知: "アクティビティ",
  },
  en: {
    Timeline: "Activity",
    Popover: "Panel",
    Section: "Query",
    Filter: "Query",
    "Work column": "Feed",
    "Notification column": "Activity",
    "Unread notification": "Activity",
  },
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

const containing = (catalog: unknown, terms: Record<string, string>) =>
  [
    ...new Set(
      collectStrings(catalog, "messages").flatMap(([path, text]) =>
        Object.entries(terms)
          .filter(([old]) => text.toLowerCase().includes(old.toLowerCase()))
          .map(
            ([old, current]) =>
              `${path}: 「${old}」は旧称。「${current}」にする`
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
