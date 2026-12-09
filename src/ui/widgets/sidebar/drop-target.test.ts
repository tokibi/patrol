import { describe, expect, it } from "vitest";

import { bandAt, groupBands, isAfter } from "./drop-target";

const rows = [
  { key: "a", top: 0, bottom: 30 },
  { key: "b", top: 31, bottom: 61 },
  { key: "c", top: 70, bottom: 100 },
];

describe("bandAt", () => {
  it("returns the band that contains the position", () => {
    expect(bandAt(rows, 45)?.key).toBe("b");
  });

  it("rounds a position above the first band to the first band", () => {
    expect(bandAt(rows, -40)?.key).toBe("a");
  });

  it("rounds a position below the last band to the last band", () => {
    expect(bandAt(rows, 400)?.key).toBe("c");
  });

  it("rounds a gap between bands to the nearer band", () => {
    expect(bandAt(rows, 63)?.key).toBe("b");
    expect(bandAt(rows, 68)?.key).toBe("c");
  });

  it("finds nothing when there are no bands", () => {
    expect(bandAt([], 10)).toBeNull();
  });
});

describe("isAfter", () => {
  it("inserts before in the upper half and after in the lower half", () => {
    const band = { key: "a", top: 0, bottom: 30 };
    expect(isAfter(band, 10)).toBe(false);
    expect(isAfter(band, 15)).toBe(true);
    expect(isAfter(band, 29)).toBe(true);
  });
});

describe("groupBands", () => {
  it("spans the header and the query rows of the same group", () => {
    const headers = [
      { key: "x", top: 0, bottom: 20 },
      { key: "y", top: 60, bottom: 80 },
    ];
    const queries = [
      { groupKey: "x", band: { key: "q1", top: 21, bottom: 41 } },
      { groupKey: "x", band: { key: "q2", top: 42, bottom: 58 } },
      { groupKey: "y", band: { key: "q3", top: 81, bottom: 101 } },
    ];
    expect(groupBands(headers, queries)).toEqual([
      { key: "x", top: 0, bottom: 58 },
      { key: "y", top: 60, bottom: 101 },
    ]);
  });

  it("is just the header for a collapsed group", () => {
    expect(groupBands([{ key: "x", top: 0, bottom: 20 }], [])).toEqual([
      { key: "x", top: 0, bottom: 20 },
    ]);
  });
});
