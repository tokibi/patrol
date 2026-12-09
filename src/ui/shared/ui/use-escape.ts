import { useEffect, useLayoutEffect, useRef } from "react";

/**
 * Escで閉じるものの重なり。後から開いたものが先に受ける(SwiftUIで、最後に置いた `.cancelAction` が効くのと同じ)。
 * ダイアログの上で設定画面は閉じず、ホスト追加の入力欄が開いていれば、画面より先にそれが閉じる
 */
const handlers: (() => void)[] = [];

const onKeyDown = (event: KeyboardEvent) => {
  if (event.key !== "Escape" || event.isComposing) {
    return;
  }
  const top = handlers.at(-1);
  if (top) {
    event.preventDefault();
    top();
  }
};

/** Escが押されたとき、`handler` を呼ぶ。`enabled` が偽の間は重なりに加わらない */
export const useEscape = (handler: () => void, enabled = true) => {
  const latest = useRef(handler);
  useLayoutEffect(() => {
    latest.current = handler;
  });
  useEffect(() => {
    if (!enabled) {
      return;
    }
    const entry = () => latest.current();
    if (handlers.length === 0) {
      window.addEventListener("keydown", onKeyDown);
    }
    handlers.push(entry);
    return () => {
      handlers.splice(handlers.indexOf(entry), 1);
      if (handlers.length === 0) {
        window.removeEventListener("keydown", onKeyDown);
      }
    };
  }, [enabled]);
};
