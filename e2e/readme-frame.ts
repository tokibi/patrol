/**
 * READMEのスクリーンショットの外枠。パネルの画像を、デスクトップの背景とメニューバーの上に置いて撮り直す。
 * メニューバーのセグメントはコアが決めたもの(`coreMenuBar`)。寸法はシェルの `menu_bar_label.rs` に合わせる
 */
import { execFileSync } from "node:child_process";

import type { Page } from "@playwright/test";

import type { MenuBarSegment } from "./core-state.ts";

type ColorScheme = "light" | "dark";

interface FramedPanel {
  /** `page.screenshot()` で撮ったパネル。大きさは、いまのビューポート */
  panel: Buffer;
  scheme: ColorScheme;
  segments: MenuBarSegment[];
  /** 書き出すWebP */
  path: string;
}

/** 背景の色。図(`docs/images/*.svg`)と同じアクセントの青から、薄紫へ流す */
const WALLPAPER: Record<ColorScheme, string> = {
  light: `radial-gradient(120% 90% at 0% 0%, #c9d9ff 0%, transparent 60%),
    radial-gradient(110% 90% at 100% 100%, #e6d9ff 0%, transparent 60%),
    linear-gradient(135deg, #e8eefc, #f1ecfb)`,
  dark: `radial-gradient(120% 90% at 0% 0%, #1d3a7a 0%, transparent 60%),
    radial-gradient(110% 90% at 100% 100%, #3a2466 0%, transparent 60%),
    linear-gradient(135deg, #0f1629, #171329)`,
};

/** メニューバーの、Patrol以外の項目。文字を持たないので、どの言語の画像にも置ける */
const SYSTEM_ITEMS = ["wifi", "switch.2"];

/**
 * WebPの設定。品質90で、元のPNGとの差はPSNRで約45dB(目では区別できない)、大きさは約15%になる。
 * `-sharp_yuv` は色のついた文字の縁をにじませないため、`-alpha_q 100` は外枠の角の透明を劣化させないため
 */
const CWEBP_OPTIONS = [
  "-quiet",
  "-q",
  "90",
  "-m",
  "6",
  "-sharp_yuv",
  "-alpha_q",
  "100",
];

const symbolUrl = (name: string) =>
  `/__symbols/${name}?size=13&weight=medium&scale=2`;

const stageHtml = (
  panel: string,
  scheme: ColorScheme,
  segments: MenuBarSegment[],
  width: number
) => {
  const dark = scheme === "dark";
  const patrol = segments
    .map(
      (segment) =>
        `<span class="segment"><img src="${symbolUrl(segment.symbol)}"><span>${segment.count}</span></span>`
    )
    .join("");
  const system = SYSTEM_ITEMS.map(
    (name) => `<span class="item"><img src="${symbolUrl(name)}"></span>`
  ).join("");
  return `<!doctype html><html><head><style>
    html, body { margin: 0; background: transparent; }
    .stage {
      display: inline-flex; flex-direction: column; padding: 0 64px 64px;
      background: ${WALLPAPER[scheme]}; border-radius: 18px; overflow: hidden;
      font: 500 13px -apple-system, BlinkMacSystemFont, sans-serif;
      color: ${dark ? "#fff" : "#000"};
    }
    .bar {
      display: flex; justify-content: flex-end; align-items: center; gap: 4px;
      height: 26px; margin: 0 -64px 36px; padding: 0 12px;
      background: ${dark ? "rgb(0 0 0 / 0.28)" : "rgb(255 255 255 / 0.55)"};
    }
    .item { display: inline-flex; align-items: center; gap: 6px; height: 22px; padding: 0 8px; border-radius: 6px; }
    .item img { opacity: 0.85; ${dark ? "filter: invert(1);" : ""} }
    .pressed { background: ${dark ? "rgb(255 255 255 / 0.2)" : "rgb(0 0 0 / 0.1)"}; }
    .segment { display: inline-flex; align-items: center; gap: 2px; }
    .panel {
      display: block; width: ${width}px; border-radius: 12px;
      box-shadow: 0 0 0 0.5px ${dark ? "rgb(255 255 255 / 0.14)" : "rgb(15 23 42 / 0.14)"},
        0 30px 60px -18px rgb(15 23 42 / ${dark ? "0.7" : "0.38"}),
        0 10px 22px -10px rgb(15 23 42 / ${dark ? "0.5" : "0.22"});
    }
  </style></head><body><div class="stage">
    <div class="bar"><span class="item pressed">${patrol}</span>${system}</div>
    <img class="panel" src="data:image/png;base64,${panel}">
  </div></body></html>`;
};

/** パネルを外枠の中に置いて撮り、`path` にWebPで書き出す。外枠の角の外は透明。`cwebp` が要る */
export const writeFramedPanel = async (
  page: Page,
  { panel, scheme, segments, path }: FramedPanel
) => {
  const width = page.viewportSize()?.width ?? 0;
  await page.setViewportSize({ width: width + 400, height: 1000 });
  await page.setContent(
    stageHtml(panel.toString("base64"), scheme, segments, width),
    { waitUntil: "load" }
  );
  // シンボルのPNGは2倍の解像度なので、表示の幅を半分にする
  await page.evaluate(() => {
    for (const image of document.querySelectorAll<HTMLImageElement>(
      ".bar img"
    )) {
      image.style.width = `${image.naturalWidth / 2}px`;
    }
  });
  const png = await page.locator(".stage").screenshot({ omitBackground: true });
  execFileSync("cwebp", [...CWEBP_OPTIONS, "-o", path, "--", "-"], {
    input: png,
  });
};
