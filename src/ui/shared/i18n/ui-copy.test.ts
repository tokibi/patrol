import { describe, expect, it } from "vitest";

import { en } from "./messages/en";
import { ja } from "./messages/ja";

// Terms that were renamed, mapped to their current terms. UI copy uses only the current terms.
// Store keys and core type names keep the old names (`sections.v1`, `timeline.v1`, `workColumnWidth` and so on), and are not renamed, for compatibility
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

// Dummy arguments for the copy functions. Try three kinds: a string, a number and an array (such as a list of host names).
// They are digits, neither English nor Japanese, so JA_RULES checks only the catalog's own text
const PLACEHOLDERS: unknown[] = ["0", 1, ["0"]];

const JAPANESE = String.raw`[\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Han}ー]`;

// How Japanese copy is written. A parenthesis is half-width, and only for a short note such as "(例: …)"
const JA_RULES: [RegExp, string][] = [
  [
    /[（）]/u,
    "has a full-width parenthesis. Write the note as a sentence, or use ( and )",
  ],
  [
    new RegExp(`[A-Za-z] ${JAPANESE}|${JAPANESE} [A-Za-z]`, "u"),
    'has a space between English and Japanese. Write "APIホスト", not "API ホスト"',
  ],
];

/** Calls a function value with the dummy arguments and collects what it returns. Fails if no dummy works */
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
      `${path}: cannot be called with the dummy arguments. Add one to PLACEHOLDERS in ui-copy.test.ts`
    );
  }
  return results;
};

/** Walks the catalog and collects every string value (with its path) */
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
              `${path}: "${old}" is an old term. Use "${current}"`
          )
      )
    ),
  ].toSorted();

const breakingJaRules = () =>
  [
    ...new Set(
      collectStrings(ja, "messages").flatMap(([path, text]) =>
        JA_RULES.filter(([pattern]) => pattern.test(text)).map(
          ([, problem]) => `${path}: "${text}" ${problem}`
        )
      )
    ),
  ].toSorted();

describe("UI copy", () => {
  it("does not use an old term in ja.ts", () => {
    expect(containing(ja, OLD_TERMS.ja)).toEqual([]);
  });

  it("does not use an old term in en.ts", () => {
    expect(containing(en, OLD_TERMS.en)).toEqual([]);
  });

  it("writes ja.ts with half-width parentheses and no space between English and Japanese", () => {
    expect(breakingJaRules()).toEqual([]);
  });

  it("actually walks the strings in the catalog", () => {
    expect(collectStrings(ja, "messages").length).toBeGreaterThan(100);
    expect(collectStrings(en, "messages").length).toBeGreaterThan(100);
  });
});
