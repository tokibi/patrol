import { useLayoutEffect, useRef } from "react";

import { cx } from "./cx";
import { openInBrowser } from "./link-text";
import { observeResize } from "./resize";
import { applyPushOut } from "./typography";

interface TitleLinkProps {
  text: string;
  url: string;
  /** Draft PRなど、タイトルを一段沈める */
  dimmed?: boolean;
  className?: string;
}

/**
 * 行タイトル（PR・issue・アクティビティ）。2行まで表示し、日本語の文末に要点が来ても読めるようにする。
 * 2行目が1文字だけにならないよう、折り返しをCore Textに合わせる（`applyPushOut`）。
 * 文字列はReactではなく測定の処理が書き込む。タイトルを描き直すとDOMが食い違うため、子は持たない
 */
export const TitleLink = ({ text, url, dimmed, className }: TitleLinkProps) => {
  const ref = useRef<HTMLAnchorElement>(null);
  useLayoutEffect(() => {
    const link = ref.current;
    if (!link) {
      return;
    }
    return observeResize(link.parentElement ?? link, () =>
      applyPushOut(link, text)
    );
  }, [text]);

  return (
    <span
      // 2行のタイトルだけが、Core Textの和欧文の自動間隔を受ける。1行のTextは受けない
      className={cx(
        "text-title relative line-clamp-2 min-w-0 font-medium [text-autospace:normal]",
        dimmed ? "text-ink-secondary" : "text-ink",
        className
      )}
    >
      <a
        aria-label={text}
        className="cursor-pointer hover:underline"
        href={url}
        onClick={(event) => openInBrowser(event, url)}
        ref={ref}
      />
    </span>
  );
};
