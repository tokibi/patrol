import { describe, expect, it } from "vitest";

import { dropEdge, headerRowId, moveOf, resolveReorder } from "./reorder";
import type { Reorder, RowBands } from "./reorder";

/** Two channels. a has a heading and two queries, b has a heading and one query. 30px rows lined up with 1px gaps */
const bands: RowBands = {
  headers: [
    { key: "a", top: 0, bottom: 30 },
    { key: "b", top: 125, bottom: 155 },
  ],
  queries: [
    { groupKey: "a", band: { key: "q1", top: 31, bottom: 61 } },
    { groupKey: "a", band: { key: "q2", top: 62, bottom: 92 } },
    { groupKey: "b", band: { key: "q3", top: 156, bottom: 186 } },
  ],
};

describe("resolveReorder", () => {
  it("drops a dragged query after the row whose lower half it is over", () => {
    expect(resolveReorder(bands, "q3", 85)).toEqual({
      kind: "query",
      draggedId: "q3",
      dropKey: "q2",
      after: true,
    });
  });

  it("drops a dragged query onto a group header", () => {
    expect(resolveReorder(bands, "q1", 10)).toMatchObject({
      kind: "query",
      dropKey: headerRowId("a"),
    });
  });

  it("drops a dragged channel before or after a whole group", () => {
    expect(resolveReorder(bands, headerRowId("b"), 40)).toEqual({
      kind: "channel",
      draggedKey: "b",
      dropKey: "a",
      after: false,
    });
    expect(resolveReorder(bands, headerRowId("a"), 180)).toEqual({
      kind: "channel",
      draggedKey: "a",
      dropKey: "b",
      after: true,
    });
  });
});

describe("dropEdge", () => {
  const over: Reorder = {
    kind: "query",
    draggedId: "q1",
    dropKey: "q2",
    after: true,
  };

  it("draws the line under the row when dropping after it", () => {
    expect(dropEdge(over, "query", "q2")).toBe("bottom");
    expect(dropEdge({ ...over, after: false }, "query", "q2")).toBe("top");
  });

  it("draws nothing on other rows, other kinds, or the dragged row itself", () => {
    expect(dropEdge(over, "query", "q3")).toBeNull();
    expect(dropEdge(over, "channel", "q2")).toBeNull();
    expect(dropEdge({ ...over, dropKey: "q1" }, "query", "q1")).toBeNull();
    expect(dropEdge(null, "query", "q2")).toBeNull();
  });
});

describe("moveOf", () => {
  it("sends a query dropped on a row as a position next to that row", () => {
    expect(
      moveOf({ kind: "query", draggedId: "q1", dropKey: "q3", after: false })
    ).toEqual({
      kind: "query",
      queryId: "q1",
      target: { type: "query", queryId: "q3", after: false },
    });
  });

  it("sends a query dropped on a header as the group", () => {
    expect(
      moveOf({
        kind: "query",
        draggedId: "q1",
        dropKey: headerRowId("b"),
        after: true,
      })
    ).toEqual({
      kind: "query",
      queryId: "q1",
      target: {
        type: "groupHeader",
        group: { type: "channel", channelId: "b" },
      },
    });
  });

  it("sends the unaffiliated group by its own type", () => {
    expect(
      moveOf({
        kind: "channel",
        draggedKey: "a",
        dropKey: "unaffiliated",
        after: true,
      })
    ).toEqual({
      kind: "channel",
      channelId: "a",
      target: { type: "unaffiliated" },
      after: true,
    });
  });

  it("does nothing when dropped on itself or nowhere", () => {
    expect(
      moveOf({ kind: "query", draggedId: "q1", dropKey: "q1", after: true })
    ).toBeNull();
    expect(
      moveOf({ kind: "channel", draggedKey: "a", dropKey: "a", after: false })
    ).toBeNull();
    expect(
      moveOf({ kind: "channel", draggedKey: "a", dropKey: null, after: false })
    ).toBeNull();
  });
});
