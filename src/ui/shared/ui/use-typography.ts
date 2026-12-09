import { useLayoutEffect } from "react";
import type { RefObject } from "react";

import { observeResize } from "./resize";
import { snapTextWidths } from "./typography";

/**
 * `data-snap` の付いたテキストの幅を、デバイスピクセルに切り上げる（`snapTextWidths`）。
 * 子の描画（タイトルの折り返しなど）が済んだ後に測るため、描画のたびと、領域の大きさが変わるたびに呼ぶ
 */
export const useSnappedText = (root: RefObject<HTMLElement | null>) => {
  // 描画のたびに測り直す（依存を持たない）
  useLayoutEffect(() => {
    if (root.current) {
      snapTextWidths(root.current);
    }
  });
  useLayoutEffect(() => {
    const element = root.current;
    if (!element) {
      return;
    }
    return observeResize(element, () => snapTextWidths(element));
  }, [root]);
};
