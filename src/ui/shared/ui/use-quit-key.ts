import { useEffect, useRef } from "react";

/** ⌘Q (with no other modifier). Same as `.keyboardShortcut("q", modifiers: .command)` in the Swift version */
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
 * Calls `onQuit` when ⌘Q is pressed. It arrives only when the panel is in front (there is no app menu, so the OS does not quit).
 * The shortcut recorder receives the pressed key itself and stops it, so ⌘Q while recording does not quit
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
