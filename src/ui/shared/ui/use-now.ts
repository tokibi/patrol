import { useSyncExternalStore } from "react";

/** The interval for recomputing relative times. It only needs to catch up with the unit changes of "5秒前" */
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

/** When the tab becomes visible again, do not show the old time until the next tick */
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
 * The current time (ms). Updated at a fixed interval so relative time displays do not go stale.
 * The Swift version's `Text(date, format: .relative)` keeps the string from when it was drawn, but this one recomputes
 */
export const useNow = (): number =>
  useSyncExternalStore(
    subscribe,
    () => now,
    () => now
  );
