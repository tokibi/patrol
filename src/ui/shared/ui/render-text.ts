import type { ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";

/** テスト用。要素をHTMLにして返す。`useLayoutEffect` などの副作用は走らない */
export const renderHtml = (element: ReactElement): string =>
  renderToStaticMarkup(element);

/** テスト用。HTMLのタグを除いた、表示される文字列。要素の境目は空白で区切る */
export const textOf = (html: string): string =>
  html
    .replaceAll(/<[^>]*>/gu, " ")
    .replaceAll("&amp;", "&")
    .replaceAll(/\s+/gu, " ")
    .trim();
