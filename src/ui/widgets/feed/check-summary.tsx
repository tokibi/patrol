import type { CheckSummarySegment } from "../../shared/core/generated/CheckSummarySegment";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { CHECK_STATE } from "./check-state";

/**
 * checkサマリ。PR行のメタ行の右端に常設する、状態の記号と件数の対の列（✗2 ◌1 ✓8）。
 * 数字の意味は隣の記号が示し、合計は全状態の和として読めるので、ラベルは持たない。
 * 赤いビーコンは行頭のCI記号に一本化するため、ここはすべてグレー。クリック操作はなく、展開はPR行全体のクリックで行う
 */
export const CheckSummary = ({
  segments,
}: {
  segments: CheckSummarySegment[];
}) => (
  <span className="flex shrink-0 items-center gap-1">
    {segments.map((segment) => (
      <span
        className="text-ink-secondary flex items-center gap-px"
        key={segment.state}
      >
        <SymbolIcon
          name={CHECK_STATE[segment.state].summarySymbol}
          size={9}
          weight="medium"
        />
        <span className="text-meta font-medium tabular-nums" data-snap>
          {segment.count}
        </span>
      </span>
    ))}
  </span>
);
