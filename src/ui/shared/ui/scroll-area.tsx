import { useImperativeHandle, useLayoutEffect, useRef } from "react";
import type { ReactNode, Ref } from "react";

import { cx } from "./cx";

interface ScrollAreaProps {
  /** スクロールする要素。スクロール位置の操作に使う */
  ref?: Ref<HTMLDivElement>;
  className?: string;
  /** 高さが収まらないとき、末尾までスクロールした状態で開く(SwiftUIのFormをダイアログに入れたときの挙動) */
  startAtEnd?: boolean;
  children: ReactNode;
}

/** つまみを隠すまでの時間(ms) */
const FADE_DELAY = 700;

/**
 * 縦にスクロールする領域。ネイティブのスクロールバーは隠し、スクロール中だけ出るつまみを自前で描く。
 * SwiftUIのScrollViewはオーバーレイ表示だが、WKWebViewは設定がオーバーレイでも従来型のスクロールバー用に
 * 17px の幅を確保するため、そのままではカードの内側がずれる
 */
export const ScrollArea = ({
  ref,
  className,
  startAtEnd = false,
  children,
}: ScrollAreaProps) => {
  const scrollerRef = useRef<HTMLDivElement>(null);
  const thumbRef = useRef<HTMLDivElement>(null);
  const hideTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useImperativeHandle(ref, () => scrollerRef.current as HTMLDivElement);
  // 開いた位置はユーザーのスクロールではないため、つまみは出さない
  const quiet = useRef(false);
  useLayoutEffect(() => {
    const scroller = scrollerRef.current;
    if (!(startAtEnd && scroller)) {
      return;
    }
    quiet.current = true;
    scroller.scrollTop = scroller.scrollHeight;
    const timer = setTimeout(() => {
      quiet.current = false;
    }, 100);
    return () => clearTimeout(timer);
  }, [startAtEnd]);

  const showThumb = () => {
    const scroller = scrollerRef.current;
    const thumb = thumbRef.current;
    if (!(scroller && thumb) || quiet.current) {
      return;
    }
    const { scrollTop, scrollHeight, clientHeight } = scroller;
    if (scrollHeight <= clientHeight) {
      return;
    }
    const height = Math.max(
      18,
      (clientHeight * clientHeight) / scrollHeight - 4
    );
    const top =
      2 +
      ((clientHeight - 4 - height) * scrollTop) / (scrollHeight - clientHeight);
    thumb.style.height = `${height}px`;
    thumb.style.top = `${top}px`;
    thumb.dataset.on = "true";
    clearTimeout(hideTimer.current);
    hideTimer.current = setTimeout(() => {
      delete thumb.dataset.on;
    }, FADE_DELAY);
  };

  return (
    <div className={cx("relative min-h-0 flex-1", className)}>
      <div
        className="h-full [scrollbar-width:none] overflow-x-hidden overflow-y-auto [&::-webkit-scrollbar]:hidden"
        onScroll={showThumb}
        ref={scrollerRef}
      >
        {children}
      </div>
      <div
        className="bg-scroll-thumb pointer-events-none absolute right-0.5 z-10 w-[7px] rounded-full opacity-0 transition-opacity duration-300 ease-out data-[on=true]:opacity-100 data-[on=true]:transition-none"
        ref={thumbRef}
      />
    </div>
  );
};
