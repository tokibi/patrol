/** 要素の大きさの変化を、購読者へ配る。要素ごとにObserverを作らないよう、1つを共有する */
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

/** 要素の大きさが変わるたび(最初の1回を含む)に `onResize` を呼ぶ。戻り値は解除する関数 */
export const observeResize = (
  element: Element,
  onResize: () => void
): (() => void) => {
  const set = subscribers.get(element) ?? new Set();
  subscribers.set(element, set);
  set.add(onResize);
  // 観察を始め直すと、最初の1回の通知が来る。すでに観察中の要素にも、新しい購読者にも通知させる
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
