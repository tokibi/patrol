import { cx } from "./cx";

interface CountBadgeProps {
  count: number;
  className?: string;
}

/**
 * A count badge. Puts only the number in a round chip.
 * It looks the same for the unread count on a sidebar row, a collapsed query header and a channel header. The caller decides whether to show it at 0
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
