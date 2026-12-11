/**
 * In sidebar reordering, decides the drop target from the Y coordinate during a drag.
 * Rows are treated as bands lined up from top to bottom, and the gaps between rows and overshoot above or below are rounded to the nearest row (the response does not cut out even when dragged to the edge).
 * The drop target is expressed by meaning (before or after which row), and coordinates are not passed to the core
 */

/** The band of a row (or group). The coordinates only need to be in the same coordinate system */
export interface Band {
  key: string;
  top: number;
  bottom: number;
}

const middle = (band: Band) => (band.top + band.bottom) / 2;

/** The band that contains the Y coordinate, or the nearest band if none does */
export const bandAt = (bands: Band[], y: number): Band | null => {
  const ordered = bands.toSorted((a, b) => a.top - b.top);
  const first = ordered.at(0);
  const last = ordered.at(-1);
  if (!(first && last)) {
    return null;
  }
  if (y < first.top) {
    return first;
  }
  if (y >= last.bottom) {
    return last;
  }
  const hit = ordered.find((band) => y >= band.top && y < band.bottom);
  if (hit) {
    return hit;
  }
  return (
    ordered.toSorted(
      (a, b) => Math.abs(middle(a) - y) - Math.abs(middle(b) - y)
    )[0] ?? null
  );
};

/** In the upper half of a band, inserts before it; in the lower half, after it */
export const isAfter = (band: Band, y: number): boolean => y >= middle(band);

/** The band of a channel group. The range covering the heading and the expanded query rows under it */
export const groupBands = (
  headers: Band[],
  queryRows: { groupKey: string; band: Band }[]
): Band[] =>
  headers.map((header) => {
    let { top, bottom } = header;
    for (const { groupKey, band } of queryRows) {
      if (groupKey === header.key) {
        top = Math.min(top, band.top);
        bottom = Math.max(bottom, band.bottom);
      }
    }
    return { key: header.key, top, bottom };
  });
