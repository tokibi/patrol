import { useEffect, useRef } from "react";
import type { ReactNode } from "react";

import { cx } from "./cx";
import { IconButton } from "./icon-button";
import { ESCAPE_LAYER, useEscape } from "./use-escape";

interface DialogFrameProps {
  /** 見出し。なければ、見出しの行と区切り線を出さない(確認や通知) */
  title?: string;
  /** 内容の高さ(px)。なければ内容の高さになる */
  height?: number;
  width: number;
  /** 背景のクリック、閉じるボタン、Esc */
  onClose: () => void;
  /** 閉じる動き(150ms)の間。操作を受けない */
  closing?: boolean;
  children: ReactNode;
}

/**
 * パネルの中のモーダルの枠(Swift版の `PanelView.dialog`)。薄暗い背景、見出しの行と閉じるボタン、区切り線、内容。
 * Escで閉じ、Returnで、内容の既定のボタン(`data-default`)を押す(`keyboardShortcut` の `.cancelAction` / `.defaultAction`)
 */
export const DialogFrame = ({
  title,
  height,
  width,
  onClose,
  closing = false,
  children,
}: DialogFrameProps) => {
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
      // 既定でないボタンにフォーカスがあるときは、そのボタンを押す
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
      className="dialog-layer absolute inset-0 z-20 flex items-center justify-center"
      data-closing={closing || undefined}
    >
      {/* 背景。クリックで閉じる(キーはEscが受ける) */}
      <div
        aria-hidden="true"
        className="absolute inset-0 bg-black/25"
        onClick={onClose}
      />
      {/* ブラウザの既定の見た目(位置、枠、余白、色)は、すべて打ち消す */}
      <dialog
        aria-label={title}
        className="bg-panel rounded-dialog shadow-dialog relative m-0 border-0 p-0 text-inherit"
        open
        ref={frame}
        style={{ width }}
      >
        {title !== undefined && (
          <>
            <div className="flex h-10 items-center pr-2.5 pl-4">
              <span className="text-body text-ink-secondary font-semibold">
                {title}
              </span>
              <span className="min-w-0 flex-1" />
              <IconButton
                box={24}
                onClick={onClose}
                symbol="xmark"
                symbolSize={12}
                title="閉じる"
              />
            </div>
            <div className="bg-separator h-px" />
          </>
        )}
        <div
          className={cx(
            "relative overflow-hidden",
            title === undefined ? "rounded-dialog" : "rounded-b-dialog"
          )}
          style={height === undefined ? undefined : { height }}
        >
          {children}
        </div>
        <div className="rounded-dialog border-separator pointer-events-none absolute inset-0 border" />
      </dialog>
    </div>
  );
};
