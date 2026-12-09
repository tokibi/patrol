import type { DayBucket } from "../core/generated/DayBucket";
import type { Weekday } from "../core/generated/Weekday";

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

const named = (count: number, one: string, two?: string) => {
  if (count === 1) {
    return one;
  }
  return count === 2 && two ? two : null;
};

/** 暦の週（日曜始まり）の通番。1970-01-01は木曜なので、日曜の日付の通算日は 4 ずれる */
const weekOf = (dayNumber: number) => Math.floor((dayNumber + 4) / 7);

/** 「3 時間前」のように、数字と単位の間に空白を入れる */
const counted = (count: number, unit: string, future: boolean) =>
  `${count} ${unit}${future ? "後" : "前"}`;

/** 経過時間が1日に満たないときの表現。1日以上なら null */
const withinDay = (abs: number, future: boolean): string | null => {
  if (abs < 5.5) {
    return "今";
  }
  if (abs < 59.5) {
    return counted(Math.round(abs), "秒", future);
  }
  if (abs / 60 < 59.5) {
    return counted(Math.round(abs / 60), "分", future);
  }
  if (abs / 3600 < 23.5) {
    return counted(Math.round(abs / 3600), "時間", future);
  }
  return null;
};

/** 「昨日」「3 日前」など、暦の日の差で表す（7日未満） */
const inDays = (days: number, future: boolean): string =>
  named(days, future ? "明日" : "昨日", future ? "明後日" : "一昨日") ??
  counted(days, "日", future);

/** 「先週」「3 週間前」など、暦の週の差で表す */
const inWeeks = (weeks: number, future: boolean): string =>
  named(weeks, future ? "来週" : "先週") ?? counted(weeks, "週間", future);

/** 「先月」「3 か月前」「昨年」など、暦の月と年の差で表す */
const inMonthsOrYears = (
  then: DateParts,
  now: DateParts,
  weeks: number,
  future: boolean
): string => {
  const months = Math.abs(
    now.year * 12 + now.month - (then.year * 12 + then.month)
  );
  const years = Math.abs(now.year - then.year);
  if (years === 0 || months < 12) {
    if (months === 0) {
      return counted(weeks, "週間", future);
    }
    return (
      named(months, future ? "来月" : "先月") ?? counted(months, "か月", future)
    );
  }
  return named(years, future ? "来年" : "昨年") ?? counted(years, "年", future);
};

/** 暦の差で表す、日・週・月・年の単位 */
const byCalendar = (
  then: DateParts,
  now: DateParts,
  future: boolean
): string => {
  const nowIndex = dayIndex(now);
  const thenIndex = dayIndex(then);
  // 23.5時間を過ぎていれば、暦の日が変わっていなくても「昨日」以上になる
  const days = Math.max(1, Math.abs(nowIndex - thenIndex));
  if (days < 7) {
    return inDays(days, future);
  }
  const weeks = Math.abs(weekOf(nowIndex) - weekOf(thenIndex));
  // 「N 週間前」は、今週の初めの24日前まで。それより前は「先月」などに替わる
  const weekStart = weekOf(nowIndex) * 7 - 4;
  if (Math.abs(weekStart - thenIndex) < 24 || (future && days < 28)) {
    return inWeeks(weeks, future);
  }
  return inMonthsOrYears(then, now, weeks, future);
};

/**
 * `Text(date, format: .relative(presentation: .named))` の出力（ja_JP、wide）。
 * 数字と単位の間に空白が入る（「3 時間前」）。単位の切り替わりの境界は、Appleのフォーマッタの
 * 約4万件の出力に合わせて決めたもの（ドキュメントの写しではない）。
 * Swift版は行を描画した時点の文字列のまま更新しないが、こちらはタイマーで再計算するため古くならない
 */
export const relativeTime = (
  dateMs: number,
  nowMs: number,
  parts: (ms: number) => DateParts = localParts
): string => {
  const seconds = (nowMs - dateMs) / 1000;
  const future = seconds < 0;
  return (
    withinDay(Math.abs(seconds), future) ??
    byCalendar(parts(dateMs), parts(nowMs), future)
  );
};

const WEEKDAY_NAMES: Record<Weekday, string> = {
  monday: "月曜日",
  tuesday: "火曜日",
  wednesday: "水曜日",
  thursday: "木曜日",
  friday: "金曜日",
  saturday: "土曜日",
  sunday: "日曜日",
};

/** アクティビティの日付見出し。バケットの判定はコアが済ませていて、ここは文言にするだけ */
export const dayBucketLabel = (bucket: DayBucket): string => {
  switch (bucket.type) {
    case "today": {
      return "今日";
    }
    case "yesterday": {
      return "昨日";
    }
    case "weekday": {
      return WEEKDAY_NAMES[bucket.weekday];
    }
    case "date": {
      const monthDay = `${bucket.month}月${bucket.day}日`;
      return bucket.showsYear ? `${bucket.year}年${monthDay}` : monthDay;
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

/** レート制限の再開時刻（`.formatted(date: .omitted, time: .shortened)`、ja_JP）。「14:30」 */
export const shortTime = (iso: string): string =>
  new Date(iso).toLocaleTimeString("ja-JP", {
    hour: "numeric",
    minute: "2-digit",
  });
