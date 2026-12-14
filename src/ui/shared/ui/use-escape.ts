import { useEffect, useLayoutEffect, useRef } from "react";

/**
 * A stack of things that close on Esc. The one with the larger `priority` receives it first; for equal priority, the one opened later does
 * (the same as `.cancelAction` of the front layer taking effect in SwiftUI).
 * The settings screen does not close over a dialog, and if the host-add input is open, it closes before the screen.
 * Between a parent and a child, effects register child first, so open order does not decide it. The stacking layer decides
 */
interface Entry {
  priority: number;
  handler: () => void;
}

const entries: Entry[] = [];

/** The stacking layer. The larger, the closer to the front. `app` is the back of all: it gets Esc only when nothing else takes it */
export const ESCAPE_LAYER = {
  app: -1,
  screen: 0,
  field: 1,
  dialog: 2,
} as const;

const onKeyDown = (event: KeyboardEvent) => {
  if (event.key !== "Escape" || event.isComposing) {
    return;
  }
  // For the same layer, takes the last one (registered later)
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

/** Calls `handler` when Esc is pressed. While `enabled` is false, it does not join the stack */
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
