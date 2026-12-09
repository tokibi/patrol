/**
 * サイドバーの並び替えで、ドラッグ中のY座標からドロップ先を決める。
 * 行は上から下へ並ぶ帯として扱い、行間の余白や上下のはみ出しは最寄りの行に丸める（端までドラッグしても反応が途切れない）。
 * ドロップ先は意味（どの行の前後か）で表し、座標はコアに渡さない
 */

/** 行（またはグループ）の帯。座標は同じ座標系で揃っていればよい */
export interface Band {
  key: string;
  top: number;
  bottom: number;
}

const middle = (band: Band) => (band.top + band.bottom) / 2;

/** Y座標が入る帯、なければ最寄りの帯 */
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

/** 帯の上半分なら前、下半分なら後ろに挿入する */
export const isAfter = (band: Band, y: number): boolean => y >= middle(band);

/** チャンネルのグループの帯。見出しと、展開中の配下のクエリ行をまとめた範囲 */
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
