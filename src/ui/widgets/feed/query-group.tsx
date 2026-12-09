import type { QueryGroupView } from "../../shared/core";
import { cx } from "../../shared/ui/cx";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { IssueRow } from "./issue-row";
import { PullRequestRow } from "./pull-request-row";

interface QueryGroupProps {
  group: QueryGroupView;
  onToggleCollapsed: (queryId: string) => void;
  onJumpToFirstFailure: (queryId: string) => void;
  onToggleChecks: (prId: string) => void;
}

/** クエリ見出しの小さなカプセル。ラベルチップと同じ服で、状態は文字色だけで表す */
const HeaderBadge = ({
  tone,
  children,
}: {
  tone: string;
  children: React.ReactNode;
}) => (
  <span
    className={cx(
      "bg-chip text-meta flex shrink-0 items-center gap-0.5 rounded-full px-1.5 py-0.5 font-medium tabular-nums",
      tone
    )}
    data-snap
  >
    {children}
  </span>
);

/**
 * クエリグループ。フィード内の1クエリ分のまとまり（クエリ見出しとアイテム行の束）。
 * 見出しの右端まで伸びる罫線がグループの始まりを示す。見出しのクリックで折りたたみ（見出しと罫線だけが残る）、
 * 失敗件数のクリックでCI失敗中の先頭PRへジャンプする。行間に区切りの線は引かない（線の意味を、グループの境界に一対一にするため）
 */
export const QueryGroup = ({
  group,
  onToggleCollapsed,
  onJumpToFirstFailure,
  onToggleChecks,
}: QueryGroupProps) => (
  <div data-jump={`query:${group.id}`}>
    <div className="relative flex items-center gap-1.5 px-2.5 pt-3.5 pb-1">
      {/* 見出し全体を覆う折りたたみのボタン。失敗件数のボタンはこの手前に重ねる */}
      <button
        aria-expanded={!group.collapsed}
        aria-label={`${group.name}を開閉`}
        className="absolute inset-x-0 top-3.5 bottom-1"
        onClick={() => onToggleCollapsed(group.id)}
        type="button"
      />
      <span className="text-ink-tertiary flex w-[18px] shrink-0 justify-center">
        <span className={group.collapsed ? undefined : "rotate-90"}>
          <SymbolIcon name="chevron.right" size={11} weight="semibold" />
        </span>
      </span>
      <span
        className="text-body text-ink mt-px font-semibold whitespace-nowrap"
        data-snap
      >
        {group.name}
      </span>
      <HeaderBadge tone="text-ink-secondary">{group.itemCount}</HeaderBadge>
      {group.failureCount > 0 && (
        <button
          className="relative shrink-0"
          onClick={() => onJumpToFirstFailure(group.id)}
          title="チェック失敗中のPRへ移動"
          type="button"
        >
          <HeaderBadge tone="text-critical-strong">
            <SymbolIcon name="xmark" size={12} weight="medium" />
            {group.failureCount}
          </HeaderBadge>
        </button>
      )}
      <span className="bg-separator h-px min-w-0 flex-1" />
    </div>
    {group.error && (
      <div
        className={cx(
          "text-meta line-clamp-2 pr-2.5 pb-1 pl-[38px]",
          // ホスト障害は行動できない継続状態なので灯さない。検索式の不正はユーザーが直すものなので赤で示す
          group.error.cause === "host" ? "text-ink-tertiary" : "text-critical"
        )}
      >
        {group.error.message}
      </div>
    )}
    {group.items.map((item) =>
      item.type === "pullRequest" ? (
        <PullRequestRow
          key={item.id}
          onToggleChecks={onToggleChecks}
          pr={item}
        />
      ) : (
        <IssueRow issue={item} key={item.id} />
      )
    )}
  </div>
);
