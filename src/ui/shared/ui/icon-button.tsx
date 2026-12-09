import { cx } from "./cx";
import { SymbolIcon } from "./symbol-icon";

interface IconButtonProps {
  symbol: string;
  /** シンボルのフォントサイズ(pt) */
  symbolSize: number;
  weight?: "regular" | "medium";
  /** ボタンの一辺(px)。見出しのボタンは24、行内の小さな操作とアクティビティの開閉は22 */
  box: 22 | 24;
  /** 常に濃い(ink-secondary)か、ホバーで浮き上がる(ink-tertiary → ink-secondary)か */
  tone?: "raised" | "quiet";
  /** ホバーの面。行内の小さな操作は、行のホバーより半歩濃い */
  hoverFill?: "row" | "strong";
  title: string;
  onClick: () => void;
  className?: string;
}

/** アイコンだけのボタン。Swift版の FooterIconButton / RowIconButton / ActivityToggleButton に当たる */
export const IconButton = ({
  symbol,
  symbolSize,
  weight = "regular",
  box,
  tone = "quiet",
  hoverFill = "row",
  title,
  onClick,
  className,
}: IconButtonProps) => (
  <button
    aria-label={title}
    className={cx(
      "rounded-control flex shrink-0 items-center justify-center",
      box === 24 ? "size-6" : "size-[22px]",
      tone === "raised"
        ? "text-ink-secondary"
        : "text-ink-tertiary hover:text-ink-secondary",
      hoverFill === "row" ? "hover:bg-hover" : "hover:bg-hover-strong",
      className
    )}
    onClick={onClick}
    title={title}
    type="button"
  >
    <SymbolIcon name={symbol} size={symbolSize} weight={weight} />
  </button>
);
