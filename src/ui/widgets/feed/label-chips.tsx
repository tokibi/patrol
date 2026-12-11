import type { CSSProperties } from "react";

import type { LabelsView } from "../../shared/core";

/**
 * A label that looks the same as on GitHub. The background is filled with the label color, and the text is white or black.
 * The text color formula is also the same as GitHub's. If the perceived lightness of the label color (the sum of sRGB values weighted as they are)
 * is above 0.453, the text is black; otherwise white. A color that cannot be read (not a 6-digit hex such as "d73a4a") is drawn in the chip's gray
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
