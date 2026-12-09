import { useRef } from "react";

import { cx } from "../../shared/ui/cx";

interface PaneResizeHandleProps {
  /** ドラッグ開始からの累積移動量(px、右が正)。ペインの幅はコアが決める */
  onDrag: (dx: number) => void;
  /** ドラッグが終わった。幅はこの時点で永続化される */
  onEnd: () => void;
  /** ハンドルの名前。e2eが要素を見つけるための目印 */
  name: string;
  className?: string;
}

/**
 * ペインの幅をドラッグで変えるための、見えないハンドル。移動量はスクリーン座標で測る。
 * 幅が変わるとウィンドウの位置も動くため、ウィンドウ内の座標は基準にならない。
 * 移動量は描画のフレームごとに1回にまとめて渡す
 */
export const PaneResizeHandle = ({
  onDrag,
  onEnd,
  name,
  className,
}: PaneResizeHandleProps) => {
  const start = useRef<number | null>(null);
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
    onEnd();
  };

  return (
    <div
      className={cx("cursor-ew-resize touch-none", className)}
      data-pane-handle={name}
      onPointerCancel={end}
      onPointerDown={(event) => {
        if (event.button !== 0) {
          return;
        }
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);
        start.current = event.screenX;
        latest.current = 0;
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
  );
};
