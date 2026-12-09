import type { QueryDropTarget, SidebarGroup } from "../../shared/core";
import { bandAt, groupBands, isAfter } from "./drop-target";
import type { Band } from "./drop-target";

/** 見出し行の目印の接頭辞。クエリ行の目印はクエリのidそのもの */
const HEADER_PREFIX = "header:";
/** 未所属グループのキー（コアのグループキーと同じ） */
export const UNAFFILIATED = "unaffiliated";

export const headerRowId = (groupKey: string) => `${HEADER_PREFIX}${groupKey}`;

/** ドラッグ中の状態。ドロップ先は、行の前後という意味で持つ */
export type Reorder =
  | { kind: "query"; draggedId: string; dropKey: string | null; after: boolean }
  | {
      kind: "channel";
      draggedKey: string;
      dropKey: string | null;
      after: boolean;
    };

/** グループのキー（チャンネルのid、または `unaffiliated`）をコアの型にする */
const groupOf = (key: string): SidebarGroup =>
  key === UNAFFILIATED
    ? { type: "unaffiliated" }
    : { type: "channel", channelId: key };

/** 行ごとの帯。見出しと、展開中のクエリ行 */
export interface RowBands {
  headers: Band[];
  queries: { groupKey: string; band: Band }[];
}

/** ドラッグ中のY座標から、状態を決める。掴んだ行が見出しならチャンネルの並び替え、クエリ行ならクエリの並び替え */
export const resolveReorder = (
  { headers, queries }: RowBands,
  rowId: string,
  y: number
): Reorder => {
  if (rowId.startsWith(HEADER_PREFIX)) {
    const target = bandAt(groupBands(headers, queries), y);
    return {
      kind: "channel",
      draggedKey: rowId.slice(HEADER_PREFIX.length),
      dropKey: target?.key ?? null,
      after: target ? isAfter(target, y) : false,
    };
  }
  const rows = [
    ...headers.map((band) => ({ ...band, key: headerRowId(band.key) })),
    ...queries.map(({ band }) => band),
  ];
  const target = bandAt(rows, y);
  return {
    kind: "query",
    draggedId: rowId,
    dropKey: target?.key ?? null,
    after: target ? isAfter(target, y) : false,
  };
};

/**
 * 並び替え中、その行（またはグループ）に挿入線を引く辺。ドロップ先の行の前なら上辺、後ろなら下辺。
 * ドラッグ中の行自身には引かない（ドロップしても移動しないため）
 */
export const dropEdge = (
  reorder: Reorder | null,
  kind: Reorder["kind"],
  key: string
): "top" | "bottom" | null => {
  if (reorder?.kind !== kind || reorder.dropKey !== key) {
    return null;
  }
  const dragged =
    reorder.kind === "channel" ? reorder.draggedKey : reorder.draggedId;
  if (dragged === key) {
    return null;
  }
  return reorder.after ? "bottom" : "top";
};

/** ドロップで、コアに渡す移動。ドロップ先がない、または自分自身の上なら、何も起きない */
type Move =
  | { kind: "query"; queryId: string; target: QueryDropTarget }
  | {
      kind: "channel";
      channelId: string;
      target: SidebarGroup;
      after: boolean;
    };

export const moveOf = (reorder: Reorder): Move | null => {
  const { dropKey } = reorder;
  if (!dropKey) {
    return null;
  }
  if (reorder.kind === "channel") {
    return dropKey === reorder.draggedKey
      ? null
      : {
          kind: "channel",
          channelId: reorder.draggedKey,
          target: groupOf(dropKey),
          after: reorder.after,
        };
  }
  if (dropKey === reorder.draggedId) {
    return null;
  }
  const target: QueryDropTarget = dropKey.startsWith(HEADER_PREFIX)
    ? {
        type: "groupHeader",
        group: groupOf(dropKey.slice(HEADER_PREFIX.length)),
      }
    : { type: "query", queryId: dropKey, after: reorder.after };
  return { kind: "query", queryId: reorder.draggedId, target };
};
