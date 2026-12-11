import { useRef, useState } from "react";

import { cx } from "../../shared/ui/cx";

interface PaneResizeHandleProps {
  /** The accumulated movement since the drag started (px, right is positive). The core decides the pane width */
  onDrag: (dx: number) => void;
  /** The drag ended. The width is persisted at this point */
  onEnd: () => void;
  /** The name of the handle. A marker for e2e to find the element */
  name: string;
  className?: string;
}

/**
 * An invisible handle for changing the pane width by dragging. Movement is measured in screen coordinates.
 * When the width changes the window position also moves, so coordinates inside the window are not a reference.
 * The movement is passed once per render frame, batched.
 * During a drag, a layer covering the whole screen is placed. Even if the pointer leaves the handle (when the width reaches the limit, or
 * when the handle's movement lags by one frame), it keeps the cursor as resize and does not show hover on the rows below.
 * So the layer does not stay blocking the panel, the drag ends for any reason when the pointer capture is lost
 */
export const PaneResizeHandle = ({
  onDrag,
  onEnd,
  name,
  className,
}: PaneResizeHandleProps) => {
  const start = useRef<number | null>(null);
  const [dragging, setDragging] = useState(false);
  const latest = useRef(0);
  const frame = useRef<number | null>(null);

  const flush = () => {
    if (frame.current !== null) {
      cancelAnimationFrame(frame.current);
      frame.current = null;
    }
    onDrag(latest.current);
  };

  const end = () => {
    if (start.current === null) {
      return;
    }
    flush();
    start.current = null;
    setDragging(false);
    onEnd();
  };

  return (
    <>
      <div
        className={cx("cursor-ew-resize touch-none", className)}
        data-pane-handle={name}
        onLostPointerCapture={end}
        onPointerCancel={end}
        onPointerDown={(event) => {
          if (event.button !== 0) {
            return;
          }
          event.preventDefault();
          event.currentTarget.setPointerCapture(event.pointerId);
          start.current = event.screenX;
          latest.current = 0;
          setDragging(true);
        }}
        onPointerMove={(event) => {
          if (start.current === null) {
            return;
          }
          latest.current = event.screenX - start.current;
          frame.current ??= requestAnimationFrame(() => {
            frame.current = null;
            onDrag(latest.current);
          });
        }}
        onPointerUp={end}
      />
      {dragging && <div className="fixed inset-0 z-50 cursor-ew-resize" />}
    </>
  );
};
