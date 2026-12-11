import { readdirSync, readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

// Text reaches WCAG AA (4.5:1) on both base surfaces, chrome and panel, in light and dark.
// The colors checked are the ones the UI uses as text: `text-<color>` classes and `color: var(--x)` in CSS
const MIN_CONTRAST = 4.5;
const SURFACES = ["chrome", "panel"];
// Colors used as text that may stay below 4.5, with the reason
const EXEMPT: Record<string, string> = {
  "ink-faint": "the icon of a check that did not run, a glyph rather than text",
  "ink-placeholder":
    "the input placeholder, one step lighter than entered text like the macOS one",
};

const UI = new URL("../../", import.meta.url);
const theme = readFileSync(new URL("theme.css", import.meta.url), "utf-8");

type Tokens = Record<string, string>;

const tokensIn = (block: string): Tokens =>
  Object.fromEntries(
    [...block.matchAll(/--(?<name>[\w-]+):\s*(?<value>[^;]+);/gu)].map(
      ({ groups }) => [groups?.name, groups?.value.trim()]
    )
  );

const darkStart = theme.indexOf("@media (prefers-color-scheme: dark)");
const light = tokensIn(theme.slice(0, darkStart));
const SCHEMES: Record<string, Tokens> = {
  dark: {
    ...light,
    ...tokensIn(theme.slice(darkStart, theme.indexOf("@theme", darkStart))),
  },
  light,
};

// Tailwind color name (`text-<name>`) → the token it reads, from `--color-<name>: var(--<token>)`
const classColors = new Map(
  [
    ...theme.matchAll(/--color-(?<name>[\w-]+):\s*var\(--(?<token>[\w-]+)\)/gu),
  ].map(({ groups }) => [groups?.name, groups?.token])
);

const sources = readdirSync(UI, { recursive: true, encoding: "utf-8" }).filter(
  (path) => !/\.(?:stories|test)\.tsx?$/u.test(path)
);
const read = (path: string) => readFileSync(new URL(path, UI), "utf-8");

const textTokens = new Set(
  [
    ...sources
      .filter((path) => /\.tsx?$/u.test(path))
      .flatMap((path) =>
        [...read(path).matchAll(/\btext-(?<name>[a-z-]+)\b/gu)].map(
          ({ groups }) => classColors.get(groups?.name)
        )
      ),
    ...sources
      .filter((path) => path.endsWith(".css"))
      .flatMap((path) =>
        [
          ...read(path).matchAll(
            /(?<![\w-])color:\s*var\(--(?<token>[\w-]+)\)/gu
          ),
        ].map(({ groups }) => groups?.token)
      ),
  ].filter((token): token is string => token !== undefined)
);

type Rgba = [number, number, number, number];

const hexChannel = (pair: string) => Number.parseInt(pair, 16);

const parse = (token: string, tokens: Tokens): Rgba => {
  const value = tokens[token].replace("var(--ink-rgb)", tokens["ink-rgb"]);
  const alias = /^var\(--(?<name>[\w-]+)\)$/u.exec(value)?.groups;
  if (alias) {
    return parse(alias.name, tokens);
  }
  const hex = /^#(?<r>[\da-f]{2})(?<g>[\da-f]{2})(?<b>[\da-f]{2})$/iu.exec(
    value
  )?.groups;
  if (hex) {
    return [hexChannel(hex.r), hexChannel(hex.g), hexChannel(hex.b), 1];
  }
  const rgb =
    /^rgb\((?<r>[\d.]+) (?<g>[\d.]+) (?<b>[\d.]+)(?: \/ (?<a>[\d.]+))?\)$/u.exec(
      value
    )?.groups;
  if (!rgb) {
    throw new Error(`--${token}: cannot read "${value}"`);
  }
  return [Number(rgb.r), Number(rgb.g), Number(rgb.b), Number(rgb.a ?? 1)];
};

const luminance = (rgb: number[]) => {
  const [r, g, b] = rgb.map((channel) => {
    const c = channel / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

const contrast = (text: Rgba, surface: Rgba) => {
  const shown = [0, 1, 2].map(
    (i) => text[i] * text[3] + surface[i] * (1 - text[3])
  );
  const [high, low] = [luminance(shown), luminance(surface)].toSorted(
    (a, b) => b - a
  );
  return (high + 0.05) / (low + 0.05);
};

describe("text contrast", () => {
  it("finds the colors the UI uses as text", () => {
    expect([...textTokens]).toEqual(
      expect.arrayContaining(["ink", "ink-tertiary", "critical"])
    );
  });

  it.each(Object.keys(SCHEMES))(
    "keeps text at 4.5:1 or more on chrome and panel in %s",
    (scheme) => {
      const tokens = SCHEMES[scheme];
      const failures = [...textTokens]
        .filter((token) => !(token in EXEMPT))
        .flatMap((token) =>
          SURFACES.map((surface) => ({
            ratio: contrast(parse(token, tokens), parse(surface, tokens)),
            surface,
            token,
          }))
        )
        .filter(({ ratio }) => ratio < MIN_CONTRAST)
        .map(
          ({ ratio, surface, token }) =>
            `--${token} on --${surface}: ${ratio.toFixed(2)}`
        );
      expect(failures).toEqual([]);
    }
  );
});
