// Formatters that reproduce what the SwiftUI panel prints for ja_JP.
//
// relativeTime(): Date.RelativeFormatStyle(presentation: .named, unitsStyle: .wide) as used by
//   `Text(date, format: .relative(presentation: .named))` in App/SharedViews.swift. Apple writes a
//   space between number and unit ("3 時間前"). The unit ladder and its thresholds were fitted against
//   ~40k samples of the real formatter (scripts/rel-fit.mjs), not copied from documentation.
// dayBucket(): ActivityView.dayBucket (今日 / 昨日 / 曜日 / M月D日 / YYYY年M月D日).
(function (root) {
  "use strict";

  const DAY = 86400000;
  const WEEKDAYS = ["日曜日", "月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日"];

  /** Local calendar parts of an instant. Overridable so the fitting script can use fixed offsets. */
  function localParts(ms) {
    const d = new Date(ms);
    return { y: d.getFullYear(), m: d.getMonth(), d: d.getDate(), wd: d.getDay() };
  }
  function dayIndex(p) { return Math.floor(Date.UTC(p.y, p.m, p.d) / DAY); }

  function relativeTime(dateMs, nowMs, parts = localParts) {
    const secs = (nowMs - dateMs) / 1000;
    const future = secs < 0;
    const s = Math.abs(secs);
    const word = (n, unit) => `${n} ${unit}${future ? "後" : "前"}`;
    if (s < 5.5) return "今";
    if (s < 59.5) return word(Math.round(s), "秒");
    const minutes = s / 60;
    if (minutes < 59.5) return word(Math.round(minutes), "分");
    const hours = s / 3600;
    if (hours < 23.5) return word(Math.round(hours), "時間");

    const a = parts(dateMs), b = parts(nowMs);
    // Past 23.5h it is at least "yesterday" even when the calendar day has not changed yet.
    const days = Math.max(1, Math.abs(dayIndex(b) - dayIndex(a)));
    const named = (n, one, two) => (n === 1 ? one : n === 2 && two ? two : null);
    if (days < 7) {
      const w = named(days, future ? "明日" : "昨日", future ? "明後日" : "一昨日");
      return w ?? word(days, "日");
    }
    // calendar weeks (Sunday first)
    const weeks = Math.abs(Math.floor((dayIndex(b) + 4) / 7) - Math.floor((dayIndex(a) + 4) / 7));
    // Fitted: "N 週間前" stops 24 days before the start of the current week; "先月" etc. take over.
    const weekStart = Math.floor((dayIndex(b) + 4) / 7) * 7 - 4;
    if (Math.abs(weekStart - dayIndex(a)) < 24 || (future && days < 28)) {
      return named(weeks, future ? "来週" : "先週") ?? word(weeks, "週間");
    }
    const months = Math.abs((b.y * 12 + b.m) - (a.y * 12 + a.m));
    const years = Math.abs(b.y - a.y);
    if (years === 0 || months < 12) {
      if (months === 0) return word(weeks, "週間");
      return named(months, future ? "来月" : "先月") ?? word(months, "か月");
    }
    return named(years, future ? "来年" : "昨年") ?? word(years, "年");
  }

  /** ActivityView.dayBucket, with the same boundaries (calendar days, not 24h). */
  function dayBucket(dateMs, nowMs, parts = localParts) {
    const a = parts(dateMs), b = parts(nowMs);
    const daysAgo = dayIndex(b) - dayIndex(a);
    if (daysAgo === 0) return "今日";
    if (daysAgo === 1) return "昨日";
    if (daysAgo < 7) return WEEKDAYS[a.wd];
    return a.y === b.y ? `${a.m + 1}月${a.d}日` : `${a.y}年${a.m + 1}月${a.d}日`;
  }

  root.PatrolFormat = { relativeTime, dayBucket, localParts, WEEKDAYS };
})(typeof window !== "undefined" ? window : globalThis);
