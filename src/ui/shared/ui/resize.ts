/** Distributes size changes of elements to subscribers. It shares one Observer instead of creating one per element */
const subscribers = new WeakMap<Element, Set<() => void>>();

const shared =
  typeof ResizeObserver === "undefined"
    ? null
    : new ResizeObserver((entries) => {
        for (const entry of entries) {
          for (const notify of subscribers.get(entry.target) ?? []) {
            notify();
          }
        }
      });

/** Calls `onResize` every time the element's size changes (including the first time). The return value is a function that cancels */
export const observeResize = (
  element: Element,
  onResize: () => void
): (() => void) => {
  const set = subscribers.get(element) ?? new Set();
  subscribers.set(element, set);
  set.add(onResize);
  // Restarting the observation sends the first notification again. Both an element already being observed and a new subscriber get notified
  shared?.unobserve(element);
  shared?.observe(element);
  return () => {
    set.delete(onResize);
    if (set.size === 0) {
      shared?.unobserve(element);
      subscribers.delete(element);
    }
  };
};
