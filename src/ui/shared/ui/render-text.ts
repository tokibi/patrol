import type { ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";

/** For tests. Returns an element as HTML. Side effects such as `useLayoutEffect` do not run */
export const renderHtml = (element: ReactElement): string =>
  renderToStaticMarkup(element);

/** For tests. The displayed string with the HTML tags removed. Element boundaries are separated by a space */
export const textOf = (html: string): string =>
  html
    .replaceAll(/<[^>]*>/gu, " ")
    .replaceAll("&amp;", "&")
    .replaceAll(/\s+/gu, " ")
    .trim();
