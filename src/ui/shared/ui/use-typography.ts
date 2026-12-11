import { useLayoutEffect } from "react";
import type { RefObject } from "react";

import { observeResize } from "./resize";
import { snapTextWidths } from "./typography";

/**
 * Rounds the width of text with `data-snap` up to device pixels (`snapTextWidths`).
 * It measures after the children have rendered (title wrapping and so on), so it is called on every render and whenever the area size changes
 */
export const useSnappedText = (root: RefObject<HTMLElement | null>) => {
  // Re-measures on every render (it has no dependencies)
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
