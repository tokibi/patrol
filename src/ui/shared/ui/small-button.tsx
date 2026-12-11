import type { ReactNode } from "react";

import { cx } from "./cx";

interface SmallButtonProps {
  /** `label` is a text-only button. `content` is a button whose content, such as an icon, has its own text style */
  variant?: "label" | "content";
  title?: string;
  onClick: () => void;
  children: ReactNode;
}

/** A small white button placed on a status band (24px high). It floats with a panel-colored surface and a shadow so it does not blend into the band's color */
export const SmallButton = ({
  variant = "label",
  title,
  onClick,
  children,
}: SmallButtonProps) => (
  <button
    className={cx(
      "bg-panel text-ink shadow-button rounded-control hover:bg-hover inline-flex h-6 shrink-0 items-center transition-colors duration-150",
      variant === "label" ? "text-micro px-2.5 font-medium" : "gap-1.5 px-2"
    )}
    onClick={onClick}
    title={title}
    type="button"
  >
    {children}
  </button>
);
