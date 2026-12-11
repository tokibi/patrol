import { useImperativeHandle, useLayoutEffect, useRef } from "react";
import type { ReactNode, Ref } from "react";

import { cx } from "./cx";

interface ScrollAreaProps {
  /** The scrolling element. Used to control the scroll position */
  ref?: Ref<HTMLDivElement>;
  className?: string;
  /** When the height does not fit, it opens scrolled to the end (the behavior of a SwiftUI Form inside a dialog) */
  startAtEnd?: boolean;
  children: ReactNode;
}

/** How long (ms) before the thumb hides */
const FADE_DELAY = 700;
/** When the pointer comes within this width (px) of the right edge, the thumb appears. The width where the thumb can be grabbed is the same */
const EDGE = 14;

/** The thumb's height and the distance it can move (px) */
const thumbGeometry = (scroller: HTMLElement) => {
  const { scrollHeight, clientHeight } = scroller;
  const height = Math.max(18, (clientHeight * clientHeight) / scrollHeight - 4);
  return { height, travel: clientHeight - 4 - height };
};

/**
 * A vertically scrolling area. It hides the native scrollbar and draws the thumb itself.
 * SwiftUI's ScrollView uses overlay scrollbars, but WKWebView reserves 17px for a legacy scrollbar even when the setting is overlay,
 * so the inside of the card would shift as it is.
 * Like the macOS overlay scrollbar, the thumb appears while scrolling and when the pointer reaches the right edge,
 * and can be dragged while shown. It does not disappear during hover or drag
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
  // The opened position is not a user scroll, so the thumb does not appear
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

  // Whether the pointer is on the thumb or dragging. It does not disappear during this
  const held = useRef(false);
  // The pointer position and scroll position when the drag started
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
      {/* The grabbable width is EDGE. The visible thumb is the right 7px of it */}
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
          // The thumb is outside the scrolling element, so it forwards the wheel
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
