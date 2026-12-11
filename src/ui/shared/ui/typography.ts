/**
 * Code that reproduces SwiftUI Text's typesetting in the WebView. Each function measures the DOM, so call it after rendering.
 * Without it, line wrap positions and the positions of neighbouring elements are off by a few px
 */

/**
 * Core Textの行分割（`pushOut`）が、2行のタイトルの最後の行を1文字（または英単語1語）だけにしないために、
 * 2行目へ送る範囲の先頭を返す。送る必要がなければ null。
 * WebKitに同等の機能はない（`text-wrap: pretty` は行全体を均すため一致しない）ので、最後の2単位を離さないことで再現する。
 * `lineTop(i)` は、i文字目の行の上端のy座標。`lineHeight` は行の高さ
 */
export const pushOutStart = (
  text: string,
  lineTop: (index: number) => number,
  lineHeight: number
): number | null => {
  const { length } = text;
  if (length < 3) {
    return null;
  }
  const lastTop = lineTop(length - 1);
  // 2行目で終わるタイトルだけが対象
  if (Math.round((lastTop - lineTop(0)) / lineHeight) !== 1) {
    return null;
  }
  let start = length - 1;
  while (start > 0 && Math.abs(lineTop(start - 1) - lastTop) < 1) {
    start -= 1;
  }
  const tail = text.slice(start);
  const isLatinWord = /^[!-~]+$/u.test(tail);
  if (tail.length > 1 && !isLatinWord) {
    return null;
  }
  let from = start - 1;
  if (isLatinWord) {
    while (from > 0 && text[from] === " ") {
      from -= 1;
    }
    while (from > 0 && text[from - 1] !== " ") {
      from -= 1;
    }
  }
  return Math.max(from, 0);
};

/** `pushOutStart` を要素に適用する。2行目へ送る範囲は、折り返さない塊（nowrap）にする */
export const applyPushOut = (element: HTMLElement, text: string) => {
  element.textContent = text;
  const node = element.firstChild;
  if (!node) {
    return;
  }
  const range = document.createRange();
  const lineTop = (index: number) => {
    range.setStart(node, index);
    range.setEnd(node, index + 1);
    return range.getBoundingClientRect().top;
  };
  const lineHeight = Number(getComputedStyle(element).lineHeight);
  const from = pushOutStart(text, lineTop, lineHeight || 17);
  if (from === null) {
    return;
  }
  const tail = document.createElement("span");
  tail.className = "whitespace-nowrap";
  tail.textContent = text.slice(from);
  element.replaceChildren(text.slice(0, from), tail);
};

/**
 * `Text.truncationMode(.middle)`。先頭と末尾を残して、間を「…」にする。
 * `fits(text)` は、そのテキストが幅に収まるかどうか。収まる最も長い形を二分探索で探す
 */
export const middleTruncated = (
  full: string,
  fits: (text: string) => boolean
): string => {
  const shown = (kept: number) => {
    if (kept >= full.length) {
      return full;
    }
    const head = Math.ceil(kept / 2);
    const tail = Math.floor(kept / 2);
    return `${full.slice(0, head)}…${full.slice(full.length - tail)}`;
  };
  if (fits(full)) {
    return full;
  }
  let low = 0;
  let high = full.length - 1;
  while (low < high) {
    const mid = Math.ceil((low + high) / 2);
    if (fits(shown(mid))) {
      low = mid;
    } else {
      high = mid - 1;
    }
  }
  return shown(low);
};

/** `middleTruncated` を要素に適用する。canvasはシステムフォントを解決できず広く測るため、DOMで測る */
export const applyMiddleTruncation = (element: HTMLElement, full: string) => {
  const fits = (text: string) => {
    element.textContent = text;
    return element.scrollWidth <= element.clientWidth;
  };
  // 配置前（幅0）は測れないので、全文を置いておく
  element.textContent = full;
  if (element.clientWidth === 0) {
    return;
  }
  element.textContent = middleTruncated(full, fits);
};

/**
 * SwiftUIのTextは、幅をデバイスピクセルの整数に切り上げる。WebKitは小数のままなので、隣り合う要素が
 * その格子に載るよう、`data-snap` の付いた1行のテキストの `min-width` を切り上げる。
 * 要素のレイアウトは変わるので、スタイルは測定の後にまとめて書き換える
 */
export const snapTextWidths = (root: ParentNode) => {
  const dpr = window.devicePixelRatio || 1;
  const elements = [...root.querySelectorAll<HTMLElement>("[data-snap]")];
  for (const element of elements) {
    element.style.minWidth = "";
  }
  const widths = elements.map(
    (element) => element.getBoundingClientRect().width
  );
  for (const [index, element] of elements.entries()) {
    const width = widths[index] ?? 0;
    const snapped = Math.ceil(width * dpr - 0.01) / dpr;
    if (snapped > width + 0.001) {
      element.style.minWidth = `${snapped}px`;
    }
  }
};
