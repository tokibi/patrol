import type { LabelsView } from "../../shared/core";

/** GitHubのラベル色("d73a4a" 形式の6桁hex)。読めない色はグレー（Swift版と同じ） */
const labelColor = (hex: string) =>
  /^[0-9a-f]{6}$/iu.test(hex) ? `#${hex}` : "var(--muted)";

/** ラベルチップ。PR・issue行の2行目に出すラベルの一覧。色はドットで示し、チップ自体は静かに保つ */
export const LabelChips = ({ labels }: { labels: LabelsView }) => {
  if (labels.visible.length === 0) {
    return null;
  }
  return (
    <span className="flex min-w-0 items-center gap-1">
      {labels.visible.map((label) => (
        <span
          className="bg-chip text-meta text-ink-secondary flex min-w-0 items-center gap-[3px] rounded-full px-1.5 py-0.5 font-medium"
          key={label.name}
        >
          <span
            className="size-[7px] shrink-0 rounded-full"
            style={{ backgroundColor: labelColor(label.colorHex) }}
          />
          <span
            className="overflow-hidden text-ellipsis whitespace-nowrap"
            data-snap
          >
            {label.name}
          </span>
        </span>
      ))}
      {labels.overflow > 0 && (
        <span
          className="text-meta text-ink-tertiary font-medium tabular-nums"
          data-snap
        >
          +{labels.overflow}
        </span>
      )}
    </span>
  );
};
