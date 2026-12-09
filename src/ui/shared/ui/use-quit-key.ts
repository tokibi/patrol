import { useEffect, useRef } from "react";

/** ⌘Q(ほかの修飾キーなし)。Swift版の `.keyboardShortcut("q", modifiers: .command)` と同じ */
export const isQuitKey = (
  event: Pick<
    KeyboardEvent,
    "key" | "metaKey" | "shiftKey" | "altKey" | "ctrlKey" | "isComposing"
  >
) =>
  event.key.toLowerCase() === "q" &&
  event.metaKey &&
  !(event.shiftKey || event.altKey || event.ctrlKey) &&
  !event.isComposing;

/**
 * ⌘Qが押されたとき、`onQuit` を呼ぶ。パネルが前面にあるときだけ届く(アプリのメニューがないため、OSは終了しない)。
 * ショートカットのレコーダーは押されたキーを自分で受けて止めるため、記録中の⌘Qでは終了しない
 */
export const useQuitKey = (onQuit: () => void) => {
  const latest = useRef(onQuit);
  useEffect(() => {
    latest.current = onQuit;
  });
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!event.defaultPrevented && isQuitKey(event)) {
        event.preventDefault();
        latest.current();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
};
