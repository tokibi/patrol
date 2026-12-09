import type { LabelsView } from "../../shared/core";

/** GitHubのラベル色("d73a4a" 形式の6桁hex)。読めない色はグレー */
const labelColor = (hex: string) =>
  /^[0-9a-f]{6}$/iu.test(hex) ? `#${hex}` : "var(--muted)";

/** ラベルバッジ。背景色は塗らず透明の細枠＋色ドットで静かに示す */
export const LabelChips = ({ labels }: { labels: LabelsView }) => {
  if (labels.visible.length === 0) {
    return null;
  }
  return (
    <>
      {labels.visible.map((label) => (
        <span
          className="border-border text-caption text-ink-secondary rounded-nested inline-flex min-w-0 items-center gap-1 border px-1.5 py-px font-medium"
          key={label.name}
        >
          <span
            className="size-1.5 shrink-0 rounded-full"
            style={{ backgroundColor: labelColor(label.colorHex) }}
          />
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
          className="text-caption text-ink-tertiary font-medium tabular-nums"
          data-snap
        >
          +{labels.overflow}
        </span>
      )}
    </>
  );
};
