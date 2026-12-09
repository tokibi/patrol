import type { ReactNode } from "react";

interface PushButtonProps {
  /** Returnで押されるボタン。ダイアログの `DialogFrame` が、これを探して押す */
  isDefault?: boolean;
  disabled?: boolean;
  title?: string;
  onClick: () => void;
  children: ReactNode;
}

/** ボーダー付きのボタン(SwiftUIの既定のButton)。既定のボタンはアクセントカラー */
export const PushButton = ({
  isDefault,
  disabled,
  title,
  onClick,
  children,
}: PushButtonProps) => (
  <button
    className="push-button text-body"
    data-default={isDefault || undefined}
    disabled={disabled}
    onClick={onClick}
    title={title}
    type="button"
  >
    {children}
  </button>
);
