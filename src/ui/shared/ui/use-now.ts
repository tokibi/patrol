import { useSyncExternalStore } from "react";

/** 相対時刻を計算し直す間隔。「5秒前」の単位の変わり目に追いつく程度でよい */
const TICK_MS = 15_000;

let now = Date.now();
const listeners = new Set<() => void>();
let timer: ReturnType<typeof setInterval> | undefined;

const refresh = () => {
  now = Date.now();
  for (const listener of listeners) {
    listener();
  }
};

/** タブが再び見えたとき、次のtickまで古い時刻を見せない */
const onVisible = () => {
  if (document.visibilityState === "visible") {
    refresh();
  }
};

const subscribe = (listener: () => void) => {
  if (listeners.size === 0) {
    now = Date.now();
    timer = setInterval(refresh, TICK_MS);
    document.addEventListener("visibilitychange", onVisible);
    window.addEventListener("focus", refresh);
  }
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisible);
      window.removeEventListener("focus", refresh);
    }
  };
};

/**
 * 現在時刻(ms)。相対時刻の表示が古くならないよう、一定間隔で更新される。
 * Swift版の `Text(date, format: .relative)` は描画した時点の文字列のままだが、こちらは再計算する
 */
export const useNow = (): number =>
  useSyncExternalStore(
    subscribe,
    () => now,
    () => now
  );
