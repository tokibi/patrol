import { useEffect, useRef } from "react";
import type { ReactNode } from "react";

import { useMessages } from "../i18n";
import { cx } from "./cx";
import { IconButton } from "./icon-button";
import { SymbolIcon } from "./symbol-icon";
import { ESCAPE_LAYER, useEscape } from "./use-escape";

interface DialogFrameProps {
  /** 見出し。なければ、見出しの行と区切り線を出さない(確認や通知) */
  title?: string;
  /** 見出し左のアイコンバッジ(SF Symbol) */
  symbol?: string;
  width: number;
  /** 背景のクリック、閉じるボタン、Esc */
  onClose: () => void;
  /** 閉じる動き(150ms)の間。操作を受けない */
  closing?: boolean;
  children: ReactNode;
}

/**
 * パネルの中のモーダルの枠。薄暗い背景、見出しの行と閉じるボタン、区切り線、内容。
 * Escで閉じ、Returnで内容の既定のボタン(`data-default`)を押す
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
      // 既定でないボタンにフォーカスがあるときは、既定ボタンを発火しない。
      // 検索式の入力欄(textarea)の値は1行の文字列なので、そこでもReturnは既定ボタンを押す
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
      {/* 背景。クリックで閉じる(キーはEscが受ける) */}
      <div
        aria-hidden="true"
        className="absolute inset-0 bg-black/25 backdrop-blur-[1.5px]"
        onClick={onClose}
      />
      {/* ブラウザの既定の見た目(位置、枠、余白、色)は、すべて打ち消す */}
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
        {/* 内容は、見出しの行を除いた残りの高さを使う。高さが足りなければ、内容の中の本文がスクロールする */}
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
