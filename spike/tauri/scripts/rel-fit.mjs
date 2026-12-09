// Fits ui/format.js relativeTime() against samples of Apple's formatter.
// Samples come from a scratch Swift script (Date.RelativeFormatStyle, .named, .wide, ja_JP, many
// time zones); see the report. Usage: node scripts/rel-fit.mjs samples.tsv
import fs from "node:fs";
import vm from "node:vm";
const ctx = {};
vm.createContext(ctx);
vm.runInContext(fs.readFileSync(new URL("../ui/format.js", import.meta.url), "utf8"), ctx);
const { relativeTime } = ctx.PatrolFormat;

const rows = fs.readFileSync(process.argv[2], "utf8").trim().split("\n").map((l) => {
  const [tz, now, off, s] = l.split("\t");
  return { tz: +tz, now: +now * 1000, off: +off, s };
});
let bad = 0, total = 0;
const seen = new Map();
for (const r of rows) {
  const parts = (ms) => {
    const d = new Date(ms + r.tz * 1000);
    return { y: d.getUTCFullYear(), m: d.getUTCMonth(), d: d.getUTCDate(), wd: d.getUTCDay() };
  };
  const got = relativeTime(r.now - r.off * 1000, r.now, parts);
  total++;
  if (got !== r.s) {
    bad++;
    const k = `${r.s} <- ${got}`;
    if (!seen.has(k)) seen.set(k, []);
    seen.get(k).push(`tz${r.tz / 3600} off${(r.off / 3600).toFixed(2)}h`);
  }
}
console.log(`${total - bad}/${total} match`);
for (const [k, v] of [...seen].slice(0, 40)) console.log(k, v.length, v.slice(0, 3).join(" | "));
