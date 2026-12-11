import type { Locale } from "../core";
import type { DayBucket } from "../core/generated/DayBucket";
import type { Weekday } from "../core/generated/Weekday";
import { messagesFor } from "../i18n";

const DAY_MS = 86_400_000;

/** Components of a calendar date. The month starts at 0, and Sunday is 0 for the weekday */
export interface DateParts {
  year: number;
  month: number;
  day: number;
  weekday: number;
}

/** The calendar date in the local time zone. Tests replace it with a fixed offset */
const localParts = (ms: number): DateParts => {
  const date = new Date(ms);
  return {
    year: date.getFullYear(),
    month: date.getMonth(),
    day: date.getDate(),
    weekday: date.getDay(),
  };
};

const dayIndex = (parts: DateParts) =>
  Math.floor(Date.UTC(parts.year, parts.month, parts.day) / DAY_MS);

/** The serial number of the calendar week (starting on Sunday). 1970-01-01 was a Thursday, so the day count of a Sunday date is off by 4 */
const weekOf = (dayNumber: number) => Math.floor((dayNumber + 4) / 7);

const FORMAT_TAG: Record<Locale, string> = { en: "en-US", ja: "ja-JP" };

const formatters = new Map<Locale, Intl.RelativeTimeFormat>();

/** "3 時間前", "昨日", "3 hours ago", "yesterday". The space between the number and the unit and names such as "昨日" come from the `Intl` locale data */
const phrase = (
  locale: Locale,
  count: number,
  unit: Intl.RelativeTimeFormatUnit,
  future: boolean
): string => {
  let formatter = formatters.get(locale);
  if (!formatter) {
    formatter = new Intl.RelativeTimeFormat(FORMAT_TAG[locale], {
      numeric: "auto",
    });
    formatters.set(locale, formatter);
  }
  return formatter.format(future ? count : -count, unit);
};

/** The expression when less than one day has elapsed. null for one day or more */
const withinDay = (
  abs: number,
  future: boolean,
  locale: Locale
): string | null => {
  if (abs < 5.5) {
    return phrase(locale, 0, "second", future);
  }
  if (abs < 59.5) {
    return phrase(locale, Math.round(abs), "second", future);
  }
  if (abs / 60 < 59.5) {
    return phrase(locale, Math.round(abs / 60), "minute", future);
  }
  if (abs / 3600 < 23.5) {
    return phrase(locale, Math.round(abs / 3600), "hour", future);
  }
  return null;
};

/** Expressed by the difference in calendar months and years, such as "先月", "3 か月前" and "昨年" */
const inMonthsOrYears = (
  then: DateParts,
  now: DateParts,
  weeks: number,
  future: boolean,
  locale: Locale
): string => {
  const months = Math.abs(
    now.year * 12 + now.month - (then.year * 12 + then.month)
  );
  const years = Math.abs(now.year - then.year);
  if (years === 0 || months < 12) {
    if (months === 0) {
      return phrase(locale, weeks, "week", future);
    }
    return phrase(locale, months, "month", future);
  }
  return phrase(locale, years, "year", future);
};

/** The units for day, week, month and year by calendar difference. How many counts get a name such as "昨日" or "先週" is decided by `Intl` for each locale */
const byCalendar = (
  then: DateParts,
  now: DateParts,
  future: boolean,
  locale: Locale
): string => {
  const nowIndex = dayIndex(now);
  const thenIndex = dayIndex(then);
  // Past 23.5 hours, it is at least "昨日" even if the calendar day has not changed
  const days = Math.max(1, Math.abs(nowIndex - thenIndex));
  if (days < 7) {
    return phrase(locale, days, "day", future);
  }
  const weeks = Math.abs(weekOf(nowIndex) - weekOf(thenIndex));
  // "N 週間前" runs up to 24 days before the start of this week. Before that it changes to "先月" and so on
  const weekStart = weekOf(nowIndex) * 7 - 4;
  if (Math.abs(weekStart - thenIndex) < 24 || (future && days < 28)) {
    return phrase(locale, weeks, "week", future);
  }
  return inMonthsOrYears(then, now, weeks, future, locale);
};

/**
 * The output (wide) of `Text(date, format: .relative(presentation: .named))`.
 * The unit switching boundaries were decided to match about 40,000 outputs of Apple's formatter (not a copy of the documentation).
 * The string is built with `Intl.RelativeTimeFormat` (`numeric: "auto"`). In ja_JP, it reproduces Apple's output
 * ("3 時間前" with a space between the number and the unit, "昨日", "先週", "昨年") on the 570 samples.
 * The Swift version keeps the string from when the row was drawn and never updates it, but this one recalculates on a timer, so it does not go stale
 */
export const relativeTime = (
  dateMs: number,
  nowMs: number,
  locale: Locale,
  parts: (ms: number) => DateParts = localParts
): string => {
  const seconds = (nowMs - dateMs) / 1000;
  const future = seconds < 0;
  return (
    withinDay(Math.abs(seconds), future, locale) ??
    byCalendar(parts(dateMs), parts(nowMs), future, locale)
  );
};

const WEEKDAY_OFFSET: Record<Weekday, number> = {
  monday: 0,
  tuesday: 1,
  wednesday: 2,
  thursday: 3,
  friday: 4,
  saturday: 5,
  sunday: 6,
};

/** Date headings of the activity. The core has already decided the bucket; this only turns it into text */
export const dayBucketLabel = (bucket: DayBucket, locale: Locale): string => {
  switch (bucket.type) {
    case "today": {
      return messagesFor(locale).time.today;
    }
    case "yesterday": {
      return messagesFor(locale).time.yesterday;
    }
    case "weekday": {
      return new Intl.DateTimeFormat(FORMAT_TAG[locale], {
        weekday: "long",
        timeZone: "UTC",
      }).format(Date.UTC(2024, 0, 1 + WEEKDAY_OFFSET[bucket.weekday]));
    }
    case "date": {
      return new Intl.DateTimeFormat(FORMAT_TAG[locale], {
        ...(bucket.showsYear && { year: "numeric" }),
        month: "long",
        day: "numeric",
        timeZone: "UTC",
      }).format(Date.UTC(bucket.year, bucket.month - 1, bucket.day));
    }
    default: {
      return bucket satisfies never;
    }
  }
};

/** `Text.lineLimit(1)`. A multi-line string shows only the first line, followed by "…" */
export const firstLine = (text: string): string => {
  const [line = "", ...rest] = text.split(/\r?\n/u);
  return rest.length > 0 ? `${line}…` : line;
};

/** The rate limit resume time (`.formatted(date: .omitted, time: .shortened)`). "14:30" in ja_JP */
export const shortTime = (iso: string, locale: Locale): string =>
  new Date(iso).toLocaleTimeString(FORMAT_TAG[locale], {
    hour: "numeric",
    minute: "2-digit",
  });
