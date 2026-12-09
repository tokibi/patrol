import type { ReactNode } from "react";

import { cx } from "./cx";

interface HoverRowProps {
  /** ジャンプ先の目印。フィードがスクロール先を探すのに使う */
  jumpKey?: string;
  className?: string;
  children: ReactNode;
}

/**
 * ホバーで面が出る行（Swift版の HoverRow）。行を `group/row` にするので、中の要素はホバーに反応できる。
 * 行をクリックしてもURLは開かない（明示的なリンクはリポジトリ#番号とタイトルが受け持つ）
 */
export const HoverRow = ({ jumpKey, className, children }: HoverRowProps) => (
  <div
    className={cx("group/row rounded-row hover:bg-hover p-2.5", className)}
    data-jump={jumpKey}
  >
    {children}
  </div>
);
