/**
 * In the e2e build (`vite --mode e2e`) and the Storybook dev server, returns an SF symbol PNG at `/__symbols/<name>?size&weight&scale`.
 * In production, the Tauri custom scheme `patrol-symbol` returns the same image (src-tauri/src/symbol_scheme.rs).
 * The image is made from the system by `e2e/scripts/render-symbol.swift` and stored in `e2e/.cache/` (not committed)
 */
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, renameSync } from "node:fs";
import path from "node:path";

import type { Plugin } from "vite";

const ROOT = path.join(import.meta.dirname);
const CACHE = path.join(ROOT, ".cache");
const RENDERER = path.join(CACHE, "render-symbol");
const PREFIX = "/__symbols/";

/** A 1x1 transparent PNG. It replaces symbols that cannot be rendered */
const BLANK = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==",
  "base64"
);

/**
 * The e2e and Storybook dev servers can ask for the first symbol at the same time.
 * The compile goes to a temporary file that is then renamed into place, so one server never launches the other's half-written executable
 */
const ensureRenderer = () => {
  if (!existsSync(RENDERER)) {
    mkdirSync(CACHE, { recursive: true });
    const temporary = `${RENDERER}.${process.pid}`;
    execFileSync("swiftc", [
      "-O",
      path.join(ROOT, "scripts", "render-symbol.swift"),
      "-o",
      temporary,
    ]);
    renameSync(temporary, RENDERER);
  }
};

/** Renders a symbol. A name that cannot be rendered becomes a transparent image */
const generate = (args: string[], out: string): Buffer => {
  ensureRenderer();
  try {
    execFileSync(RENDERER, [...args, out]);
    return readFileSync(out);
  } catch {
    return BLANK;
  }
};

const param = (url: URL, key: string, fallback: string) =>
  url.searchParams.get(key) ?? fallback;

const render = (url: URL): Buffer => {
  const name = decodeURIComponent(url.pathname.slice(PREFIX.length));
  const size = param(url, "size", "13");
  const weight = param(url, "weight", "regular");
  const scale = param(url, "scale", "2");
  const out = path.join(CACHE, `${name}_${size}_${weight}_${scale}.png`);
  return existsSync(out)
    ? readFileSync(out)
    : generate([name, size, weight, scale], out);
};

export const e2eSymbols = (): Plugin => ({
  name: "patrol-e2e-symbols",
  configureServer(server) {
    server.middlewares.use((request, response, next) => {
      if (!request.url?.startsWith(PREFIX)) {
        next();
        return;
      }
      response.setHeader("Content-Type", "image/png");
      response.end(render(new URL(request.url, "http://localhost")));
    });
  },
});
