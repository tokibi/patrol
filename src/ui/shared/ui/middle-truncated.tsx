import { useLayoutEffect, useRef } from "react";

import { cx } from "./cx";
import { observeResize } from "./resize";
import { applyMiddleTruncation } from "./typography";

interface MiddleTruncatedProps {
  text: string;
  className?: string;
}

/** 1行に収まらないとき、中央を「…」にする（Swift版の `truncationMode(.middle)`）。文字列は測定の処理が書き込む */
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
