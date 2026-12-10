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
/** 右端からこの幅(px)にポインタが来たら、つまみを出す。つまみを掴める幅も同じ */
const EDGE = 14;

/** つまみの高さと、動ける距離(px) */
const thumbGeometry = (scroller: HTMLElement) => {
  const { scrollHeight, clientHeight } = scroller;
  const height = Math.max(18, (clientHeight * clientHeight) / scrollHeight - 4);
  return { height, travel: clientHeight - 4 - height };
};

/**
 * 縦にスクロールする領域。ネイティブのスクロールバーは隠し、つまみを自前で描く。
 * SwiftUIのScrollViewはオーバーレイ表示だが、WKWebViewは設定がオーバーレイでも従来型のスクロールバー用に
 * 17px の幅を確保するため、そのままではカードの内側がずれる。
 * つまみは macOS のオーバーレイのスクロールバーと同じく、スクロール中と、ポインタが右端に来たときに出て、
 * 出ている間はドラッグで動かせる。ホバー中とドラッグ中は消さない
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

  // つまみにポインタが乗っているか、ドラッグ中か。この間は消さない
  const held = useRef(false);
  // ドラッグを始めたときのポインタの位置とスクロール位置
  const drag = useRef<{ y: number; scrollTop: number } | null>(null);

  const scheduleHide = () => {
    const thumb = thumbRef.current;
    clearTimeout(hideTimer.current);
    if (!thumb || held.current) {
      return;
    }
    hideTimer.current = setTimeout(() => {
      delete thumb.dataset.on;
    }, FADE_DELAY);
  };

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
    const { height, travel } = thumbGeometry(scroller);
    const top = 2 + (travel * scrollTop) / (scrollHeight - clientHeight);
    thumb.style.height = `${height}px`;
    thumb.style.top = `${top}px`;
    thumb.dataset.on = "true";
    scheduleHide();
  };

  const release = () => {
    drag.current = null;
    held.current = false;
    scheduleHide();
  };

  return (
    <div className={cx("relative min-h-0 flex-1", className)} data-scroll-area>
      <div
        className="h-full [scrollbar-width:none] overflow-x-hidden overflow-y-auto [&::-webkit-scrollbar]:hidden"
        onPointerMove={(event) => {
          const { right } = event.currentTarget.getBoundingClientRect();
          if (event.clientX >= right - EDGE) {
            showThumb();
          }
        }}
        onScroll={showThumb}
        ref={scrollerRef}
      >
        {children}
      </div>
      {/* 掴める幅は EDGE。見えるつまみは、その右寄りの7px */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute right-0 z-10 flex justify-end pr-0.5 opacity-0 transition-opacity duration-300 ease-out data-[on=true]:pointer-events-auto data-[on=true]:opacity-100 data-[on=true]:transition-none"
        onLostPointerCapture={release}
        onPointerDown={(event) => {
          const scroller = scrollerRef.current;
          if (event.button !== 0 || !scroller) {
            return;
          }
          event.preventDefault();
          event.currentTarget.setPointerCapture(event.pointerId);
          held.current = true;
          drag.current = { y: event.clientY, scrollTop: scroller.scrollTop };
        }}
        onPointerEnter={() => {
          held.current = true;
          clearTimeout(hideTimer.current);
        }}
        onPointerLeave={() => {
          if (!drag.current) {
            release();
          }
        }}
        onPointerMove={(event) => {
          const scroller = scrollerRef.current;
          if (!(drag.current && scroller)) {
            return;
          }
          const { travel } = thumbGeometry(scroller);
          const range = scroller.scrollHeight - scroller.clientHeight;
          scroller.scrollTop =
            drag.current.scrollTop +
            ((event.clientY - drag.current.y) * range) / travel;
        }}
        onPointerUp={release}
        onWheel={(event) => {
          // つまみはスクロールする要素の外にあるので、ホイールを渡す
          const scroller = scrollerRef.current;
          if (scroller) {
            scroller.scrollTop += event.deltaY;
          }
        }}
        data-scroll-thumb
        ref={thumbRef}
        style={{ width: EDGE }}
      >
        <div className="bg-scroll-thumb h-full w-[7px] rounded-full" />
      </div>
    </div>
  );
};
