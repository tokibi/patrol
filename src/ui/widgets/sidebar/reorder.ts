import type { QueryDropTarget, SidebarGroup } from "../../shared/core";
import { bandAt, groupBands, isAfter } from "./drop-target";
import type { Band } from "./drop-target";

/** The prefix of the marker for heading rows. The marker of a query row is the query's id itself */
const HEADER_PREFIX = "header:";
/** The key of the unassigned group (same as the core's group key) */
export const UNAFFILIATED = "unaffiliated";

export const headerRowId = (groupKey: string) => `${HEADER_PREFIX}${groupKey}`;

/** The state during a drag. The drop target is held as before or after a row */
export type Reorder =
  | { kind: "query"; draggedId: string; dropKey: string | null; after: boolean }
  | {
      kind: "channel";
      draggedKey: string;
      dropKey: string | null;
      after: boolean;
    };

/** Turns a group key (a channel id, or `unaffiliated`) into the core's type */
const groupOf = (key: string): SidebarGroup =>
  key === UNAFFILIATED
    ? { type: "unaffiliated" }
    : { type: "channel", channelId: key };

/** The band of each row. The headings and the expanded query rows */
export interface RowBands {
  headers: Band[];
  queries: { groupKey: string; band: Band }[];
}

/** Decides the state from the Y coordinate during a drag. If the grabbed row is a heading, it reorders channels; if it is a query row, it reorders queries */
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
 * The edge of that row (or group) where the insertion line is drawn during reordering. The top edge if the drop target is before the row, the bottom edge if after.
 * It is not drawn on the dragged row itself (dropping would not move it)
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

/** The move passed to the core on drop. If there is no drop target, or it is over the row itself, nothing happens */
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
