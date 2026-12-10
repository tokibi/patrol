import type { ReactNode } from "react";

interface PushButtonProps {
  /** Returnで押されるボタン。ダイアログの `DialogFrame` が、これを探して押す */
  isDefault?: boolean;
  /** 置き換えなど破壊的な操作のボタン */
  destructive?: boolean;
  disabled?: boolean;
  title?: string;
  onClick: () => void;
  children: ReactNode;
}

/** ボーダー付きのボタン。既定のボタンはアクセントカラー、破壊的なボタンは赤で塗る */
export const PushButton = ({
  isDefault,
  destructive,
  disabled,
  title,
  onClick,
  children,
}: PushButtonProps) => (
  <button
    className="push-button text-meta"
    data-default={isDefault || undefined}
    data-destructive={destructive || undefined}
    disabled={disabled}
    onClick={onClick}
    title={title}
    type="button"
  >
    {children}
  </button>
);
