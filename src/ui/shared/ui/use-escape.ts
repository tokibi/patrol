import { useEffect, useLayoutEffect, useRef } from "react";

/**
 * Escで閉じるものの重なり。`priority` の大きいものが先に受け、同じなら後から開いたものが受ける
 * (SwiftUIで、重なりの手前の `.cancelAction` が効くのと同じ)。
 * ダイアログの上で設定画面は閉じず、ホスト追加の入力欄が開いていれば、画面より先にそれが閉じる。
 * 親と子では効果が子から先に登録されるため、開いた順では決まらない。重なりの層で決める
 */
interface Entry {
  priority: number;
  handler: () => void;
}

const entries: Entry[] = [];

/** 重なりの層。大きいほど手前 */
export const ESCAPE_LAYER = { screen: 0, field: 1, dialog: 2 } as const;

const onKeyDown = (event: KeyboardEvent) => {
  if (event.key !== "Escape" || event.isComposing) {
    return;
  }
  // 同じ層なら、後ろ(後から登録されたもの)を取る
  let top: Entry | undefined;
  for (const entry of entries) {
    if (!top || entry.priority >= top.priority) {
      top = entry;
    }
  }
  if (top) {
    event.preventDefault();
    top.handler();
  }
};

/** Escが押されたとき、`handler` を呼ぶ。`enabled` が偽の間は重なりに加わらない */
export const useEscape = (
  handler: () => void,
  priority: number,
  enabled = true
) => {
  const latest = useRef(handler);
  useLayoutEffect(() => {
    latest.current = handler;
  });
  useEffect(() => {
    if (!enabled) {
      return;
    }
    const entry = { priority, handler: () => latest.current() };
    if (entries.length === 0) {
      window.addEventListener("keydown", onKeyDown);
    }
    entries.push(entry);
    return () => {
      entries.splice(entries.indexOf(entry), 1);
      if (entries.length === 0) {
        window.removeEventListener("keydown", onKeyDown);
      }
    };
  }, [enabled, priority]);
};
