import type { QueryGroupView } from "../../shared/core";
import { cx } from "../../shared/ui/cx";
import { IconButton } from "../../shared/ui/icon-button";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { IssueRow } from "./issue-row";
import { PullRequestRow } from "./pull-request-row";

interface QueryGroupProps {
  group: QueryGroupView;
  onToggleCollapsed: (queryId: string) => void;
  onJumpToFirstFailure: (queryId: string) => void;
  onToggleChecks: (prId: string) => void;
  onEditQuery: (queryId: string) => void;
}

/** 検索式エラー帯（不透明な赤系サーフェス＋修正ボタン） */
const QueryErrorStrip = ({
  message,
  onFix,
}: {
  message: string;
  onFix: () => void;
}) => (
  <div className="bg-notice-critical border-notice-critical-border flex items-center justify-between gap-2.5 border-b px-3.5 py-1.5 last:border-b-0">
    <div className="flex min-w-0 items-center gap-2">
      <span className="bg-notice-critical-badge text-critical rounded-nested flex size-5 shrink-0 items-center justify-center">
        <SymbolIcon name="exclamationmark.triangle.fill" size={11} />
      </span>
      <div className="text-micro flex min-w-0 items-baseline gap-1.5">
        <span className="text-critical shrink-0 font-semibold">
          検索式エラー
        </span>
        <span className="text-ink-secondary truncate" title={message}>
          {message}
        </span>
      </div>
    </div>
    <button
      className="bg-panel text-ink shadow-button rounded-control hover:bg-hover text-micro inline-flex h-6 shrink-0 items-center px-2.5 font-medium transition-colors duration-150"
      onClick={onFix}
      type="button"
    >
      修正
    </button>
  </div>
);

/** クエリカード上端のヘッダー帯 */
const QueryHeader = ({
  group,
  hasDivider,
  onToggleCollapsed,
  onJumpToFirstFailure,
  onEditQuery,
}: {
  group: QueryGroupView;
  hasDivider: boolean;
  onToggleCollapsed: () => void;
  onJumpToFirstFailure: () => void;
  onEditQuery: () => void;
}) => (
  <div
    className={cx(
      "bg-header-band relative flex items-center gap-2 px-3.5 py-2",
      hasDivider && "border-separator border-b"
    )}
  >
    <button
      aria-expanded={!group.collapsed}
      aria-label={`${group.name}を開閉`}
      className="absolute inset-0"
      onClick={onToggleCollapsed}
      title={group.searchQuery}
      type="button"
    />
    <span className="text-ink-tertiary flex size-4 shrink-0 items-center justify-center">
      <span
        className={cx(
          "transition-transform duration-150",
          !group.collapsed && "rotate-90"
        )}
      >
        <SymbolIcon name="chevron.right" size={10} weight="semibold" />
      </span>
    </span>
    <span
      className="text-body text-ink min-w-0 truncate font-semibold"
      data-snap
      title={group.searchQuery}
    >
      {group.name}
    </span>
    {group.hostLabel && (
      <span className="bg-chip text-ink-tertiary text-caption rounded-nested shrink-0 px-1.5 py-px font-medium">
        {group.hostLabel}
      </span>
    )}
    {group.error?.cause === "host" && (
      <span
        className="text-ink-tertiary text-micro relative inline-flex shrink-0 items-center gap-1"
        title={group.error.message}
      >
        <SymbolIcon name="wifi.slash" size={11} />
        <span>接続不可</span>
      </span>
    )}
    <span className="min-w-1 flex-1" />
    {group.collapsed && group.itemCount > 0 && (
      <span
        className="text-micro text-ink-tertiary shrink-0 tabular-nums"
        data-snap
      >
        {group.itemCount}件
      </span>
    )}
    {group.failureCount > 0 && (
      <button
        className="bg-notice-critical-badge text-critical text-micro hover:bg-critical/20 relative inline-flex h-5 shrink-0 items-center gap-1 rounded-full px-2 font-semibold tabular-nums transition-colors duration-150"
        onClick={onJumpToFirstFailure}
        title="チェック失敗中のPRへ移動"
        type="button"
      >
        <SymbolIcon name="xmark" size={9} weight="medium" />
        <span>{group.failureCount}</span>
      </button>
    )}
    <IconButton
      box={24}
      className="relative"
      onClick={onEditQuery}
      symbol="gearshape"
      symbolSize={12}
      title="クエリ設定"
    />
  </div>
);

/**
 * クエリカード。1つのクエリを角丸の枠で囲み、上端にヘッダー帯を統合する。
 * - 件数は折り畳み時のみ右端へ控えめに表示し、展開時は重複を避ける
 * - ホスト障害はヘッダー右側の静かなインライン表示に収め、検索式エラーはヘッダー直下に「修正」ボタン付きの帯を出す
 */
export const QueryGroup = ({
  group,
  onToggleCollapsed,
  onJumpToFirstFailure,
  onToggleChecks,
  onEditQuery,
}: QueryGroupProps) => {
  const queryError = group.error?.cause === "query" ? group.error : null;
  const showItems = !group.collapsed && group.items.length > 0;
  const showEmpty =
    !group.collapsed && group.items.length === 0 && !group.error;

  return (
    <div
      className="bg-panel rounded-surface shadow-card overflow-hidden"
      data-jump={`query:${group.id}`}
    >
      <QueryHeader
        group={group}
        hasDivider={Boolean(queryError || showItems || showEmpty)}
        onEditQuery={() => onEditQuery(group.id)}
        onJumpToFirstFailure={() => onJumpToFirstFailure(group.id)}
        onToggleCollapsed={() => onToggleCollapsed(group.id)}
      />
      {queryError && (
        <QueryErrorStrip
          message={queryError.message}
          onFix={() => onEditQuery(group.id)}
        />
      )}
      {showItems && (
        <div className="divide-separator divide-y">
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
      )}
      {showEmpty && (
        <div className="text-micro text-ink-tertiary px-3.5 py-3">
          一致する項目はありません
        </div>
      )}
    </div>
  );
};
