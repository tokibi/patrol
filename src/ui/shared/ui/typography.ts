/**
 * Code that reproduces SwiftUI Text's typesetting in the WebView. Each function measures the DOM, so call it after rendering.
 * Without it, line wrap positions and the positions of neighbouring elements are off by a few px
 */

/**
 * To keep Core Text's line breaking (`pushOut`) from leaving only one character (or one English word) on the last line of a two-line title,
 * this returns the start of the range to push to the second line. null if nothing needs to be pushed.
 * WebKit has no equivalent (`text-wrap: pretty` balances whole lines, so it does not match), so this reproduces it by keeping the last two units together.
 * `lineTop(i)` is the y coordinate of the top of the line containing the i-th character. `lineHeight` is the line height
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
  // Only titles that end on the second line are affected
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

/** Applies `pushOutStart` to an element. The range pushed to the second line becomes an unbreakable chunk (nowrap) */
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
 * `Text.truncationMode(.middle)`. Keeps the start and the end and replaces the middle with "…".
 * `fits(text)` tells whether the text fits in the width. It binary-searches for the longest form that fits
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

/** Applies `middleTruncated` to an element. A canvas cannot resolve system fonts and measures too wide, so it measures in the DOM */
export const applyMiddleTruncation = (element: HTMLElement, full: string) => {
  const fits = (text: string) => {
    element.textContent = text;
    return element.scrollWidth <= element.clientWidth;
  };
  // It cannot measure before layout (width 0), so it leaves the full text in place
  element.textContent = full;
  if (element.clientWidth === 0) {
    return;
  }
  element.textContent = middleTruncated(full, fits);
};

/**
 * SwiftUI's Text rounds the width up to a whole number of device pixels. WebKit keeps fractions, so that adjacent elements
 * sit on that grid, it rounds up the `min-width` of one-line text that has `data-snap`.
 * Element layout changes, so styles are rewritten together after the measurement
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
