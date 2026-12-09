/**
 * e2eのビルド(`vite --mode e2e`)とStorybookの開発サーバーで、`/__symbols/<name>?size&weight&scale` にSFシンボルのPNGを返す。
 * 本番は、Tauriのカスタムスキーム `patrol-symbol` が同じ画像を返す(src-tauri/src/symbol_scheme.rs)。
 * 画像はシステムから `e2e/scripts/render-symbol.swift` で作り、`e2e/.cache/` に置く(コミットしない)
 */
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, renameSync } from "node:fs";
import path from "node:path";

import type { Plugin } from "vite";

const ROOT = path.join(import.meta.dirname);
const CACHE = path.join(ROOT, ".cache");
const RENDERER = path.join(CACHE, "render-symbol");
const PREFIX = "/__symbols/";

/** 1x1の透明なPNG。描画できないシンボルは、これで代える */
const BLANK = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==",
  "base64"
);

/**
 * e2eとStorybookの2つの開発サーバーが、同時に初めてのシンボルを求めることがある。
 * 一時ファイルへコンパイルして置き換えるため、コンパイル中の未完成の実行ファイルを、もう一方が起動しない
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

/** シンボルを描画する。描画できない名前は、透明な画像にする */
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
