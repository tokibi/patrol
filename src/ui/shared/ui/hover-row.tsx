import type { ReactNode } from "react";

import { cx } from "./cx";

interface HoverRowProps {
  /** A marker for the jump target. The feed uses it to find where to scroll */
  jumpKey?: string;
  className?: string;
  children: ReactNode;
}

/**
 * A row with a surface on hover (HoverRow in the Swift version). The row is a `group/row`, so elements inside can react to hover.
 * Clicking the row does not open a URL (the explicit links, repository#number and title, handle that)
 */
export const HoverRow = ({ jumpKey, className, children }: HoverRowProps) => (
  <div
    className={cx("group/row rounded-row hover:bg-hover p-2.5", className)}
    data-jump={jumpKey}
  >
    {children}
  </div>
);
