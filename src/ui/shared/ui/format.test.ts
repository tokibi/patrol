import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

import { dayBucketLabel, firstLine, relativeTime, shortTime } from "./format";
import type { DateParts } from "./format";

/**
 * The actual output of Apple's `Date.RelativeFormatStyle(presentation: .named, unitsStyle: .wide)`.
 * The columns are: time zone offset (seconds) / now (UNIX seconds) / lag from now (seconds) / output.
 * ja_JP has 570 samples, taken at even intervals from the roughly 40,000 collected in the investigation during the Tauri migration so that durations and time zone offsets are not skewed.
 * en_US uses the same 570 conditions, produced by `Date.AnchoredRelativeFormatStyle` (an API that can reproduce all 570 ja_JP outputs)
 */
const readSamples = (file: string) =>
  readFileSync(new URL(file, import.meta.url), "utf-8")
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

const samples = {
  ja: readSamples("relative-time.samples.tsv"),
  en: readSamples("relative-time.samples.en.tsv"),
} as const;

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
  it.each(["ja", "en"] as const)(
    "matches Apple's formatter on the sampled outputs (%s)",
    (locale) => {
      const mismatches = samples[locale]
        .map((sample) => ({
          sample,
          got: relativeTime(
            sample.now - sample.behind,
            sample.now,
            locale,
            partsAt(sample.offset)
          ),
        }))
        .filter(({ sample, got }) => got !== sample.text);
      expect(mismatches).toEqual([]);
    }
  );

  it("writes a space between the number and the unit", () => {
    const now = Date.UTC(2026, 11, 9, 12, 0, 0);
    expect(relativeTime(now - 3 * 3_600_000, now, "ja", partsAt(0))).toBe(
      "3 時間前"
    );
    expect(relativeTime(now - 2000, now, "ja", partsAt(0))).toBe("今");
    expect(relativeTime(now - 3 * 3_600_000, now, "en", partsAt(0))).toBe(
      "3 hours ago"
    );
    expect(relativeTime(now - 2000, now, "en", partsAt(0))).toBe("now");
  });
});

describe("dayBucketLabel", () => {
  it("labels today and yesterday", () => {
    expect(dayBucketLabel({ type: "today" }, "ja")).toBe("今日");
    expect(dayBucketLabel({ type: "yesterday" }, "ja")).toBe("昨日");
    expect(dayBucketLabel({ type: "today" }, "en")).toBe("Today");
    expect(dayBucketLabel({ type: "yesterday" }, "en")).toBe("Yesterday");
  });

  it("labels a weekday in full", () => {
    const thursday = { type: "weekday", weekday: "thursday" } as const;
    expect(dayBucketLabel(thursday, "ja")).toBe("木曜日");
    expect(dayBucketLabel(thursday, "en")).toBe("Thursday");
    expect(dayBucketLabel({ type: "weekday", weekday: "monday" }, "ja")).toBe(
      "月曜日"
    );
    expect(dayBucketLabel({ type: "weekday", weekday: "sunday" }, "en")).toBe(
      "Sunday"
    );
  });

  it("adds the year only when the core says so", () => {
    const date = { type: "date", year: 2025, month: 3, day: 5 } as const;
    expect(dayBucketLabel({ ...date, showsYear: false }, "ja")).toBe("3月5日");
    expect(dayBucketLabel({ ...date, showsYear: true }, "ja")).toBe(
      "2025年3月5日"
    );
    expect(dayBucketLabel({ ...date, showsYear: false }, "en")).toBe("March 5");
    expect(dayBucketLabel({ ...date, showsYear: true }, "en")).toBe(
      "March 5, 2025"
    );
  });
});

describe("shortTime", () => {
  it("writes the time of day for the locale", () => {
    const iso = "2026-12-09T14:30:00";
    expect(shortTime(iso, "ja")).toBe("14:30");
    // Newer ICU uses a narrow space before "午前" and "午後"
    expect(shortTime(iso, "en").replaceAll(/\s/gu, " ")).toBe("2:30 PM");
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
