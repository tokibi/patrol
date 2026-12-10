import type { Locale } from "../core";
import type { DayBucket } from "../core/generated/DayBucket";
import type { Weekday } from "../core/generated/Weekday";
import { messagesFor } from "../i18n";

const DAY_MS = 86_400_000;

/** 暦の日付の構成要素。月は0始まり、曜日は日曜が0 */
export interface DateParts {
  year: number;
  month: number;
  day: number;
  weekday: number;
}

/** ローカルのタイムゾーンでの暦の日付。テストでは固定のオフセットに差し替える */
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

/** 暦の週（日曜始まり）の通番。1970-01-01は木曜なので、日曜の日付の通算日は 4 ずれる */
const weekOf = (dayNumber: number) => Math.floor((dayNumber + 4) / 7);

const FORMAT_TAG: Record<Locale, string> = { en: "en-US", ja: "ja-JP" };

const formatters = new Map<Locale, Intl.RelativeTimeFormat>();

/** 「3 時間前」「昨日」「3 hours ago」「yesterday」。数字と単位の間の空白や「昨日」などの名前は、`Intl` のロケールデータが決める */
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

/** 経過時間が1日に満たないときの表現。1日以上なら null */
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

/** 「先月」「3 か月前」「昨年」など、暦の月と年の差で表す */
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

/** 暦の差で表す、日・週・月・年の単位。「昨日」「先週」のような名前になる回数は、ロケールごとに `Intl` が決める */
const byCalendar = (
  then: DateParts,
  now: DateParts,
  future: boolean,
  locale: Locale
): string => {
  const nowIndex = dayIndex(now);
  const thenIndex = dayIndex(then);
  // 23.5時間を過ぎていれば、暦の日が変わっていなくても「昨日」以上になる
  const days = Math.max(1, Math.abs(nowIndex - thenIndex));
  if (days < 7) {
    return phrase(locale, days, "day", future);
  }
  const weeks = Math.abs(weekOf(nowIndex) - weekOf(thenIndex));
  // 「N 週間前」は、今週の初めの24日前まで。それより前は「先月」などに替わる
  const weekStart = weekOf(nowIndex) * 7 - 4;
  if (Math.abs(weekStart - thenIndex) < 24 || (future && days < 28)) {
    return phrase(locale, weeks, "week", future);
  }
  return inMonthsOrYears(then, now, weeks, future, locale);
};

/**
 * `Text(date, format: .relative(presentation: .named))` の出力（wide）。
 * 単位の切り替わりの境界は、Appleのフォーマッタの約4万件の出力に合わせて決めたもの（ドキュメントの写しではない）。
 * 文字列は `Intl.RelativeTimeFormat`（`numeric: "auto"`）で作る。ja_JPでは、Appleの出力
 * （数字と単位の間に空白が入る「3 時間前」、「昨日」「先週」「昨年」）を、570件のサンプルで再現できる。
 * Swift版は行を描画した時点の文字列のまま更新しないが、こちらはタイマーで再計算するため古くならない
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

/** アクティビティの日付見出し。バケットの判定はコアが済ませていて、ここは文言にするだけ */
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

/** `Text.lineLimit(1)`。複数行の文字列は、最初の行だけを「…」付きで表示する */
export const firstLine = (text: string): string => {
  const [line = "", ...rest] = text.split(/\r?\n/u);
  return rest.length > 0 ? `${line}…` : line;
};

/** レート制限の再開時刻（`.formatted(date: .omitted, time: .shortened)`）。ja_JPでは「14:30」 */
export const shortTime = (iso: string, locale: Locale): string =>
  new Date(iso).toLocaleTimeString(FORMAT_TAG[locale], {
    hour: "numeric",
    minute: "2-digit",
  });
