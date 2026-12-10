import { cx } from "./cx";
import { SymbolIcon } from "./symbol-icon";

interface IconButtonProps {
  symbol: string;
  /** シンボルのフォントサイズ(pt) */
  symbolSize: number;
  weight?: "regular" | "medium";
  /** ボタンの一辺(px) */
  box: 22 | 24 | 28;
  /** 常に濃い(ink-secondary)か、ホバーで浮き上がる(ink-tertiary → ink-secondary)か */
  tone?: "raised" | "quiet";
  /** ホバーの面。行内の小さな操作は、行のホバーより半歩濃い */
  hoverFill?: "row" | "strong";
  /** 選択・アクティブ状態(ツールバーのトグルボタン用) */
  active?: boolean;
  title: string;
  onClick: () => void;
  className?: string;
}

const BOX_CLASS = {
  22: "size-[22px]",
  24: "size-6",
  28: "size-7",
} as const;

/** アイコンだけのボタン */
export const IconButton = ({
  symbol,
  symbolSize,
  weight = "regular",
  box,
  tone = "quiet",
  hoverFill = "row",
  active = false,
  title,
  onClick,
  className,
}: IconButtonProps) => (
  <button
    aria-label={title}
    aria-pressed={active || undefined}
    className={cx(
      "rounded-control flex shrink-0 items-center justify-center transition-colors duration-150",
      BOX_CLASS[box],
      active
        ? "bg-selected text-ink shadow-pill"
        : cx(
            tone === "raised"
              ? "text-ink-secondary hover:text-ink"
              : "text-ink-tertiary hover:text-ink",
            hoverFill === "row" ? "hover:bg-hover" : "hover:bg-hover-strong"
          ),
      className
    )}
    onClick={onClick}
    title={title}
    type="button"
  >
    <SymbolIcon name={symbol} size={symbolSize} weight={weight} />
  </button>
);
