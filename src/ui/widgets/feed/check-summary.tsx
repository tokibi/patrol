import type { CheckState } from "../../shared/core";
import type { CheckSummarySegment } from "../../shared/core/generated/CheckSummarySegment";
import { cx } from "../../shared/ui/cx";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

const BAR_TONE: Record<CheckState, string> = {
  failure: "bg-critical",
  pending: "bg-caution",
  success: "bg-positive",
  cancelled: "bg-muted/60",
  skipped: "bg-muted/40",
};

interface CheckSummaryProps {
  segments: CheckSummarySegment[];
  expanded?: boolean;
  hasChecks?: boolean;
}

/**
 * マイクロCIセグメントバー。全checkの割合を36pxの細いバーで示し、
 * 右側に固定幅の数値（失敗ありは赤の `✕ N`、それ以外は `pass/total`）と開閉シェブロンを並べる
 */
export const CheckSummary = ({
  segments,
  expanded = false,
  hasChecks = false,
}: CheckSummaryProps) => {
  const total = segments.reduce((sum, segment) => sum + segment.count, 0);
  const failure =
    segments.find((segment) => segment.state === "failure")?.count ?? 0;
  const success =
    segments.find((segment) => segment.state === "success")?.count ?? 0;

  return (
    <span className="inline-flex shrink-0 items-center gap-1.5">
      <span className="bg-chip flex h-[5px] w-9 overflow-hidden rounded-full">
        {segments.map((segment) => (
          <span
            className={cx("h-full not-first:ml-px", BAR_TONE[segment.state])}
            key={segment.state}
            style={{ flexGrow: segment.count }}
          />
        ))}
      </span>
      <span
        className={cx(
          "text-micro inline-flex w-[34px] items-center justify-end gap-0.5 tabular-nums",
          failure > 0 ? "text-critical font-semibold" : "text-ink-tertiary"
        )}
        data-snap
      >
        {failure > 0 ? (
          <>
            <SymbolIcon name="xmark" size={8} weight="medium" />
            <span>{failure}</span>
          </>
        ) : (
          <span>{`${success}/${total}`}</span>
        )}
      </span>
      {hasChecks && (
        <span className="text-ink-tertiary flex size-3 items-center justify-center">
          <span
            className={cx(
              "transition-transform duration-150",
              expanded && "rotate-90"
            )}
          >
            <SymbolIcon name="chevron.right" size={9} weight="semibold" />
          </span>
        </span>
      )}
    </span>
  );
};
