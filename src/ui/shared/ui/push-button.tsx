import type { ReactNode } from "react";

interface PushButtonProps {
  /** A button that Return presses. `DialogFrame` of the dialog finds it and presses it */
  isDefault?: boolean;
  /** A button for a destructive action such as replace */
  destructive?: boolean;
  disabled?: boolean;
  title?: string;
  onClick: () => void;
  children: ReactNode;
}

/** A bordered button. The default button is filled with the accent color, and a destructive button with red */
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
