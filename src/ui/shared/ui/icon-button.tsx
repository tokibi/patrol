import { cx } from "./cx";
import { SymbolIcon } from "./symbol-icon";

interface IconButtonProps {
  symbol: string;
  /** Symbol font size (pt) */
  symbolSize: number;
  weight?: "regular" | "medium";
  /** One side of the button (px) */
  box: 22 | 24 | 28;
  /** Always dark (ink-secondary), or rises on hover (ink-tertiary → ink-secondary) */
  tone?: "raised" | "quiet";
  /** The hover surface. A small in-row action is half a step darker than the row hover */
  hoverFill?: "row" | "strong";
  /** Selected/active state (for toolbar toggle buttons) */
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

/** An icon-only button */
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
