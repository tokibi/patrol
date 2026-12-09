import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

import { dayBucketLabel, firstLine, relativeTime } from "./format";
import type { DateParts } from "./format";

/**
 * Apple の `Date.RelativeFormatStyle(presentation: .named, unitsStyle: .wide)`（ja_JP）の実際の出力。
 * 列は「タイムゾーンのオフセット(秒) / 現在(UNIX秒) / 現在からの遅れ(秒) / 出力」。
 * Tauri移行時の調査で集めた約4万件から、時間幅と時差が偏らないよう等間隔に抜き出した
 */
const samples = readFileSync(
  new URL("relative-time.samples.tsv", import.meta.url),
  "utf-8"
)
  .trim()
  .split("\n")
  .map((line) => {
    const [offset, now, behind, text] = line.split("\t");
    return {
      offset: Number(offset),
      now: Number(now) * 1000,
      behind: Number(behind) * 1000,
      text: text ?? "",
    };
  });

const partsAt =
  (offsetSeconds: number) =>
  (ms: number): DateParts => {
    const date = new Date(ms + offsetSeconds * 1000);
    return {
      year: date.getUTCFullYear(),
      month: date.getUTCMonth(),
      day: date.getUTCDate(),
      weekday: date.getUTCDay(),
    };
  };

describe("relativeTime", () => {
  it("matches Apple's formatter on the sampled outputs", () => {
    const mismatches = samples
      .map((sample) => ({
        sample,
        got: relativeTime(
          sample.now - sample.behind,
          sample.now,
          partsAt(sample.offset)
        ),
      }))
      .filter(({ sample, got }) => got !== sample.text);
    expect(mismatches).toEqual([]);
  });

  it("writes a space between the number and the unit", () => {
    const now = Date.UTC(2026, 11, 9, 12, 0, 0);
    expect(relativeTime(now - 3 * 3_600_000, now, partsAt(0))).toBe("3 時間前");
    expect(relativeTime(now - 2000, now, partsAt(0))).toBe("今");
  });
});

describe("dayBucketLabel", () => {
  it("labels today and yesterday", () => {
    expect(dayBucketLabel({ type: "today" })).toBe("今日");
    expect(dayBucketLabel({ type: "yesterday" })).toBe("昨日");
  });

  it("labels a weekday in full", () => {
    expect(dayBucketLabel({ type: "weekday", weekday: "thursday" })).toBe(
      "木曜日"
    );
  });

  it("adds the year only when the core says so", () => {
    const date = { type: "date", year: 2025, month: 12, day: 3 } as const;
    expect(dayBucketLabel({ ...date, showsYear: false })).toBe("12月3日");
    expect(dayBucketLabel({ ...date, showsYear: true })).toBe("2025年12月3日");
  });
});

describe("firstLine", () => {
  it("keeps a single line as it is", () => {
    expect(firstLine("one line")).toBe("one line");
  });

  it("ends a multi-line text with an ellipsis after the first line", () => {
    expect(firstLine("first\nsecond")).toBe("first…");
    expect(firstLine("first\r\nsecond")).toBe("first…");
  });
});
