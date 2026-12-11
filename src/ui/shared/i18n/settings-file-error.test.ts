import { describe, expect, it } from "vitest";

import type { SettingsFileError, SettingsFileErrorKind } from "../core";
import { settingsFileErrorText } from "./index";

const CASES: {
  kind: SettingsFileErrorKind;
  ja: string;
  en: string;
}[] = [
  {
    kind: { type: "writeFailed", detail: "boom" },
    ja: "YAMLの生成に失敗しました(boom)",
    en: "Couldn't generate the YAML (boom)",
  },
  {
    kind: { type: "notUtf8" },
    ja: "YAMLの生成に失敗しました(UTF-8ではありません)",
    en: "Couldn't generate the YAML (it isn't valid UTF-8)",
  },
  {
    kind: { type: "queryHostMissing", query: "q" },
    ja: "クエリ「q」の取得先ホストが、ホスト一覧に登録されていません",
    en: "The host of the query “q” isn't in the host list",
  },
  { kind: { type: "empty" }, ja: "ファイルが空です", en: "The file is empty" },
  {
    kind: { type: "syntax", problem: "p" },
    ja: "YAMLとして解析できません(p)",
    en: "Couldn't parse the file as YAML (p)",
  },
  {
    kind: { type: "duplicateKeys", keys: ["a", "b"] },
    ja: "キー「a」「b」が重複しています",
    en: "Duplicate keys: “a”, “b”",
  },
  {
    kind: { type: "duplicateKeys", keys: ["a"] },
    ja: "キー「a」が重複しています",
    en: "Duplicate key: “a”",
  },
  {
    kind: { type: "notMapping", context: "root" },
    ja: "ファイルの最上位は「キー: 値」の形式で記述してください",
    en: "Write the top level of the file as “key: value” pairs",
  },
  {
    kind: { type: "notMapping", context: "channel" },
    ja: "チャンネルは「キー: 値」の形式で記述してください",
    en: "Write a channel as “key: value” pairs",
  },
  {
    kind: {
      type: "unknownKey",
      context: "notify",
      key: "k",
      allowed: ["a", "b"],
    },
    ja: "notifyに不明なキー「k」があります(使用できるキー: a b)",
    en: "Unknown key “k” in notify (allowed keys: a, b)",
  },
  {
    kind: { type: "missingKey", context: "query", key: "k" },
    ja: "クエリに必須のキー「k」がありません",
    en: "The required key “k” is missing from a query",
  },
  {
    kind: { type: "notList", key: "k" },
    ja: "「k」にはリストを指定してください",
    en: "“k” must be a list",
  },
  {
    kind: { type: "notString", key: "k" },
    ja: "「k」には文字列を指定してください",
    en: "“k” must be a string",
  },
  {
    kind: { type: "emptyValue", key: "k" },
    ja: "「k」は空にできません",
    en: "“k” can't be empty",
  },
  {
    kind: { type: "notBool", key: "k" },
    ja: "「k」には true または false を指定してください",
    en: "“k” must be true or false",
  },
  {
    kind: { type: "notUuid", key: "k" },
    ja: "「k」にはUUID形式の値を指定してください",
    en: "“k” must be a UUID",
  },
  {
    kind: { type: "duplicateId", key: "k", id: "i" },
    ja: "k「i」が重複しています",
    en: "Duplicate k: “i”",
  },
  {
    kind: { type: "versionNotInteger" },
    ja: "「version」には整数を指定してください",
    en: "“version” must be an integer",
  },
  {
    kind: { type: "unsupportedVersion", version: 2, supported: 1 },
    ja: "version 2 には対応していません(対応しているバージョン: 1)",
    en: "Version 2 isn't supported (supported version: 1)",
  },
  {
    kind: { type: "tooManyQueries", max: 50 },
    ja: "クエリは合計50件まで登録できます",
    en: "You can register up to 50 queries in total",
  },
  {
    kind: { type: "invalidHostname", hostname: "h" },
    ja: "ホスト名「h」は無効です(例: ghes.example.com)",
    en: "The host name “h” isn't valid (example: ghes.example.com)",
  },
];

describe("settingsFileErrorText", () => {
  it.each(CASES)("writes $kind.type in both languages", ({ kind, ja, en }) => {
    const error: SettingsFileError = { line: null, kind };
    expect(settingsFileErrorText(error, "ja")).toBe(ja);
    expect(settingsFileErrorText(error, "en")).toBe(en);
  });

  it("puts the line number first", () => {
    const error: SettingsFileError = { line: 3, kind: { type: "empty" } };
    expect(settingsFileErrorText(error, "ja")).toBe("3行目: ファイルが空です");
    expect(settingsFileErrorText(error, "en")).toBe(
      "Line 3: The file is empty"
    );
  });
});
