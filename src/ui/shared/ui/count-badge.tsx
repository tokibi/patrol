import { cx } from "./cx";

interface CountBadgeProps {
  count: number;
  className?: string;
}

/**
 * 件数のバッジ。数字だけを丸いチップに入れる。
 * サイドバーの行、折りたたんだクエリの見出し、チャンネルの見出しの未読数で同じ見た目にする。0のときに出すかどうかは使う側が決める
 */
export const CountBadge = ({ count, className }: CountBadgeProps) => (
  <span
    className={cx(
      "bg-chip text-ink-secondary text-micro rounded-full px-1.5 font-medium tabular-nums",
      className
    )}
    data-snap
  >
    {count}
  </span>
);
