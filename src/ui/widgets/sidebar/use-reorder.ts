import { useRef, useState } from "react";
import type { MouseEvent, PointerEvent } from "react";

import type { QueryDropTarget, SidebarGroup } from "../../shared/core";
import type { Band } from "./drop-target";
import { headerRowId, moveOf, resolveReorder, UNAFFILIATED } from "./reorder";
import type { Reorder, RowBands } from "./reorder";

/** ドラッグを始めたと見なす移動量(px) */
const DRAG_THRESHOLD = 4;
const HEADER_PREFIX = headerRowId("");

interface Callbacks {
  onMoveQuery: (queryId: string, target: QueryDropTarget) => void;
  onMoveChannel: (
    channelId: string,
    target: SidebarGroup,
    after: boolean
  ) => void;
}

interface Press {
  rowId: string;
  x: number;
  y: number;
  started: boolean;
}

/** 行ごとの帯を、DOMから読む。座標はビューポート */
const readBands = (container: HTMLElement): RowBands => {
  const bands: RowBands = { headers: [], queries: [] };
  for (const row of container.querySelectorAll<HTMLElement>("[data-row]")) {
    const { top, bottom } = row.getBoundingClientRect();
    const key = row.dataset.row ?? "";
    const band: Band = { key, top, bottom };
    if (key.startsWith(HEADER_PREFIX)) {
      bands.headers.push({ ...band, key: key.slice(HEADER_PREFIX.length) });
    } else {
      bands.queries.push({ groupKey: row.dataset.group ?? "", band });
    }
  }
  return bands;
};

/**
 * サイドバーの行のドラッグ並び替え。システムのドラッグ&ドロップは使わず、ポインタの動きから、
 * どの行の前後に置くかを決める（Swift版の SidebarReorderHandle）。クリックは行のジャンプなどが受け持つので、
 * 4px動くまでは並び替えを始めず、ドラッグが終わった直後のクリックは捨てる。
 * 未所属グループの見出しは動かせない
 */
export const useReorder = ({ onMoveQuery, onMoveChannel }: Callbacks) => {
  const [reorder, setReorder] = useState<Reorder | null>(null);
  const press = useRef<Press | null>(null);
  const swallowClick = useRef(false);

  const onPointerDown = (event: PointerEvent<HTMLElement>) => {
    const row = (event.target as Element).closest<HTMLElement>("[data-row]");
    if (event.button !== 0 || !row?.dataset.row) {
      return;
    }
    press.current = {
      rowId: row.dataset.row,
      x: event.clientX,
      y: event.clientY,
      started: false,
    };
  };

  const onPointerMove = (event: PointerEvent<HTMLElement>) => {
    const { current } = press;
    if (!current) {
      return;
    }
    const moved = Math.hypot(
      event.clientX - current.x,
      event.clientY - current.y
    );
    if (!current.started && moved < DRAG_THRESHOLD) {
      return;
    }
    if (current.rowId === headerRowId(UNAFFILIATED)) {
      press.current = null;
      return;
    }
    if (!current.started) {
      current.started = true;
      event.currentTarget.setPointerCapture(event.pointerId);
    }
    setReorder(
      resolveReorder(
        readBands(event.currentTarget),
        current.rowId,
        event.clientY
      )
    );
  };

  const onPointerEnd = (event: PointerEvent<HTMLElement>, commit: boolean) => {
    const { current } = press;
    press.current = null;
    if (!current?.started) {
      return;
    }
    const move = commit
      ? moveOf(
          resolveReorder(
            readBands(event.currentTarget),
            current.rowId,
            event.clientY
          )
        )
      : null;
    setReorder(null);
    swallowClick.current = true;
    setTimeout(() => {
      swallowClick.current = false;
    }, 0);
    if (move?.kind === "channel") {
      onMoveChannel(move.channelId, move.target, move.after);
    } else if (move) {
      onMoveQuery(move.queryId, move.target);
    }
  };

  return {
    reorder,
    handlers: {
      onPointerDown,
      onPointerMove,
      onPointerUp: (event: PointerEvent<HTMLElement>) =>
        onPointerEnd(event, true),
      onPointerCancel: (event: PointerEvent<HTMLElement>) =>
        onPointerEnd(event, false),
      onClickCapture: (event: MouseEvent) => {
        if (swallowClick.current) {
          event.stopPropagation();
          event.preventDefault();
        }
      },
    },
  };
};
