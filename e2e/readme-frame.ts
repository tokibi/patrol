/**
 * The outer frame of the README screenshots. Takes the panel image again and places it over a desktop background and menu bar.
 * The menu bar segments are decided by the core (`coreMenuBar`). The dimensions match the shell's `menu_bar_label.rs`
 */
import { execFileSync } from "node:child_process";

import type { Page } from "@playwright/test";

import type { MenuBarSegment } from "./core-state.ts";

type ColorScheme = "light" | "dark";

interface FramedPanel {
  /** The panel captured with `page.screenshot()`. Its size is the current viewport */
  panel: Buffer;
  scheme: ColorScheme;
  segments: MenuBarSegment[];
  /** The WebP to write */
  path: string;
}

/** Background color. A gradient from the same accent blue as the diagrams (`docs/images/*.svg`) to light purple */
const WALLPAPER: Record<ColorScheme, string> = {
  light: `radial-gradient(120% 90% at 0% 0%, #c9d9ff 0%, transparent 60%),
    radial-gradient(110% 90% at 100% 100%, #e6d9ff 0%, transparent 60%),
    linear-gradient(135deg, #e8eefc, #f1ecfb)`,
  dark: `radial-gradient(120% 90% at 0% 0%, #1d3a7a 0%, transparent 60%),
    radial-gradient(110% 90% at 100% 100%, #3a2466 0%, transparent 60%),
    linear-gradient(135deg, #0f1629, #171329)`,
};

/** A menu bar item that is not Patrol. It has no text, so it can go in an image for any language */
const SYSTEM_ITEMS = ["wifi", "switch.2"];

/**
 * WebP settings. Quality 90; the difference from the original PNG is about 45dB PSNR (indistinguishable to the eye), and the size is about 15%.
 * `-sharp_yuv` keeps the edges of colored text from bleeding, and `-alpha_q 100` keeps the transparency at the frame's corners from degrading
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

/** Places the panel inside the frame, captures it, and writes it to `path` as WebP. The area outside the frame's corners is transparent. Needs `cwebp` */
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
  // The symbol PNG has twice the resolution, so the display width is halved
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
