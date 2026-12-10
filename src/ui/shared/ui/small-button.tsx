import type { ReactNode } from "react";

import { cx } from "./cx";

interface SmallButtonProps {
  /** `label` は文字だけのボタン。`content` は、アイコンなど中身が自分の文字スタイルを持つボタン */
  variant?: "label" | "content";
  title?: string;
  onClick: () => void;
  children: ReactNode;
}

/** 状況帯の上に置く、白い小さなボタン(高さ24px)。帯の色に埋もれないよう、パネル色の面と影で浮かせる */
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
