import { useLayoutEffect, useRef } from "react";

import { cx } from "./cx";
import { observeResize } from "./resize";
import { applyMiddleTruncation } from "./typography";

interface MiddleTruncatedProps {
  text: string;
  className?: string;
}

/** When it does not fit on one line, the middle becomes "…" (`truncationMode(.middle)` in the Swift version). The measuring code writes the string */
export const MiddleTruncated = ({ text, className }: MiddleTruncatedProps) => {
  const ref = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) {
      return;
    }
    return observeResize(element.parentElement ?? element, () =>
      applyMiddleTruncation(element, text)
    );
  }, [text]);

  return (
    <span
      className={cx("min-w-0 overflow-hidden whitespace-nowrap", className)}
      ref={ref}
    />
  );
};
