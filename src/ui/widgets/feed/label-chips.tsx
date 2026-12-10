import type { CSSProperties } from "react";

import type { LabelsView } from "../../shared/core";

/**
 * GitHubと同じ見た目のラベル。背景はラベル色で塗り、文字は白か黒にする。
 * 文字色の式もGitHubと同じで、ラベル色の知覚上の明るさ(sRGBの値をそのまま重み付けした和)が
 * 0.453を超えれば黒、以下なら白。読めない色("d73a4a" 形式の6桁hexでないもの)はチップの灰色で描く
 */
const labelStyle = (hex: string): CSSProperties | undefined => {
  if (!/^[0-9a-f]{6}$/iu.test(hex)) {
    return undefined;
  }
  const [r, g, b] = [0, 2, 4].map((at) =>
    Number.parseInt(hex.slice(at, at + 2), 16)
  );
  const lightness = (r * 0.2126 + g * 0.7152 + b * 0.0722) / 255;
  return {
    backgroundColor: `#${hex}`,
    color: lightness > 0.453 ? "#000" : "#fff",
  };
};

export const LabelChips = ({ labels }: { labels: LabelsView }) => {
  if (labels.visible.length === 0) {
    return null;
  }
  return (
    <>
      {labels.visible.map((label) => (
        <span
          className="bg-chip text-ink-secondary text-micro inline-flex min-w-0 items-center rounded-full px-1.5 py-0.5 font-medium"
          key={label.name}
          style={labelStyle(label.colorHex)}
        >
          <span
            className="max-w-[140px] overflow-hidden text-ellipsis whitespace-nowrap"
            data-snap
          >
            {label.name}
          </span>
        </span>
      ))}
      {labels.overflow > 0 && (
        <span
          className="text-micro text-ink-tertiary font-medium tabular-nums"
          data-snap
        >
          +{labels.overflow}
        </span>
      )}
    </>
  );
};
