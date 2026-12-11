import { useEffect, useRef } from "react";
import type { ReactNode } from "react";

import { useMessages } from "../i18n";
import { cx } from "./cx";
import { IconButton } from "./icon-button";
import { SymbolIcon } from "./symbol-icon";
import { ESCAPE_LAYER, useEscape } from "./use-escape";

interface DialogFrameProps {
  /** The heading. If absent, the heading row and divider are not shown (confirmations and notices) */
  title?: string;
  /** The icon badge to the left of the heading (SF Symbol) */
  symbol?: string;
  width: number;
  /** Background click, the close button, Esc */
  onClose: () => void;
  /** During the close animation (150ms). It accepts no input */
  closing?: boolean;
  children: ReactNode;
}

/**
 * A modal frame inside the panel. A dim background, a heading row with a close button, a divider and the content.
 * Esc closes it, and Return presses the content's default button (`data-default`)
 */
export const DialogFrame = ({
  title,
  symbol,
  width,
  onClose,
  closing = false,
  children,
}: DialogFrameProps) => {
  const t = useMessages();
  const frame = useRef<HTMLDialogElement>(null);
  useEscape(onClose, ESCAPE_LAYER.dialog, !closing);
  useEffect(() => {
    if (closing) {
      return;
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Enter" || event.isComposing) {
        return;
      }
      // When a non-default button has focus, the default button is not fired.
      // The value of the query input (textarea) is a one-line string, so Return presses the default button there too
      const target = event.target instanceof Element ? event.target : null;
      if (target?.closest("button:not([data-default])")) {
        return;
      }
      const button =
        frame.current?.querySelector<HTMLButtonElement>("[data-default]");
      if (button && !button.disabled) {
        event.preventDefault();
        button.click();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [closing]);

  return (
    <div
      className="dialog-layer absolute inset-0 z-20 flex items-center justify-center p-3"
      data-closing={closing || undefined}
    >
      {/* Backdrop. A click closes it (the keyboard uses Esc) */}
      <div
        aria-hidden="true"
        className="absolute inset-0 bg-black/25 backdrop-blur-[1.5px]"
        onClick={onClose}
      />
      {/* Cancel all of the browser's default look (position, border, margin, color) */}
      <dialog
        aria-label={title}
        className="bg-panel rounded-dialog shadow-dialog relative m-0 flex max-h-full max-w-full flex-col border-0 p-0 text-inherit"
        open
        ref={frame}
        style={{ width }}
      >
        {title !== undefined && (
          <>
            <div className="flex h-12 shrink-0 items-center gap-2 pr-3 pl-4">
              {symbol && (
                <span className="bg-chip text-ink rounded-control flex size-6 shrink-0 items-center justify-center">
                  <SymbolIcon name={symbol} size={13} />
                </span>
              )}
              <span className="text-title text-ink font-semibold">{title}</span>
              <span className="min-w-0 flex-1" />
              <IconButton
                box={28}
                onClick={onClose}
                symbol="xmark"
                symbolSize={12}
                title={t.common.close}
              />
            </div>
            <div className="bg-separator h-px shrink-0" />
          </>
        )}
        {/* The content uses the remaining height after the heading row. If the height is not enough, the body inside the content scrolls */}
        <div
          className={cx(
            "relative flex min-h-0 flex-1 flex-col overflow-hidden",
            title === undefined ? "rounded-dialog" : "rounded-b-dialog"
          )}
        >
          {children}
        </div>
      </dialog>
    </div>
  );
};
