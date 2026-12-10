import type { ReactNode } from "react";

import type { ChannelSummary } from "../../shared/core/generated/ChannelSummary";
import { cx } from "../../shared/ui/cx";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface ChannelRowProps {
  /** 未所属グループ（削除済みチャンネルを参照するクエリの受け皿）は null。選択・追加・設定はできない */
  channel: ChannelSummary | null;
  selected: boolean;
  collapsed: boolean;
  itemCount: number;
  hasFailure: boolean;
  canAddQuery: boolean;
  onSelect: () => void;
  onToggleCollapse: () => void;
  onAddQuery: () => void;
  onEdit: () => void;
}

/** 行内の小さな操作。行全体を覆う選択のボタンより手前に置く */
const InlineButton = ({
  title,
  onClick,
  className,
  children,
}: {
  title: string;
  onClick: () => void;
  className?: string;
  children: ReactNode;
}) => (
  <button
    aria-label={title}
    className={cx(
      "rounded-nested hover:text-ink relative items-center justify-center p-0.5 transition-colors duration-150",
      className
    )}
    onClick={onClick}
    title={title}
    type="button"
  >
    {children}
  </button>
);

/** ホバーで右端に出る操作。クエリ追加（+）、設定（⚙）、開閉のシェブロン */
const ChannelActions = ({
  collapsed,
  canEdit,
  canAddQuery,
  onToggleCollapse,
  onAddQuery,
  onEdit,
}: {
  collapsed: boolean;
  canEdit: boolean;
  canAddQuery: boolean;
  onToggleCollapse: () => void;
  onAddQuery: () => void;
  onEdit: () => void;
}) => (
  <>
    {canEdit && canAddQuery && (
      <InlineButton
        className="text-ink-tertiary hidden group-hover/row:flex"
        onClick={onAddQuery}
        title="このチャンネルにクエリを追加"
      >
        <SymbolIcon name="plus" size={12} weight="medium" />
      </InlineButton>
    )}
    {canEdit && (
      <InlineButton
        className="text-ink-tertiary hidden group-hover/row:flex"
        onClick={onEdit}
        title="チャンネル設定"
      >
        <SymbolIcon name="gearshape" size={12} />
      </InlineButton>
    )}
    <InlineButton
      className="text-ink-tertiary hidden w-4 group-hover/row:flex"
      onClick={onToggleCollapse}
      title={collapsed ? "クエリを表示" : "クエリを隠す"}
    >
      <span className={collapsed ? undefined : "-rotate-90"}>
        <SymbolIcon name="chevron.left" size={10} weight="semibold" />
      </span>
    </InlineButton>
  </>
);

/** 折り畳み時に右端へ表示する失敗赤丸＋件数 */
const CollapsedBadge = ({
  itemCount,
  hasFailure,
}: {
  itemCount: number;
  hasFailure: boolean;
}) => {
  if (itemCount === 0 && !hasFailure) {
    return null;
  }
  return (
    <span className="inline-flex shrink-0 items-center gap-1.5 group-hover/row:hidden">
      {hasFailure && (
        <span
          className="bg-critical size-[5.5px] shrink-0 rounded-full"
          title="チェック失敗あり"
        />
      )}
      {itemCount > 0 && (
        <span className="text-micro text-ink-tertiary tabular-nums" data-snap>
          {itemCount}
        </span>
      )}
    </span>
  );
};

/**
 * チャンネル行。選択中は浮き上がる白いピルで示し、折り畳み時のみ右端に
 * クエリ行と同じ「赤丸（失敗あり）＋控えめな件数」を揃えて表示する
 */
export const ChannelRow = ({
  channel,
  selected,
  collapsed,
  itemCount,
  hasFailure,
  canAddQuery,
  onSelect,
  onToggleCollapse,
  onAddQuery,
  onEdit,
}: ChannelRowProps) => {
  const name = channel?.name ?? "不明なチャンネル";
  const symbol = channel?.symbol ?? "questionmark.circle.dashed";

  return (
    <div
      className={cx(
        "group/row rounded-row relative flex items-center gap-2 px-2.5 py-[7px] transition-colors duration-150",
        selected
          ? "bg-selected text-ink shadow-pill"
          : "text-ink-secondary hover:bg-hover"
      )}
    >
      {/* 行全体を覆う選択のボタン。入れ子のボタンは作れないので、小さな操作はこの手前に重ねる */}
      {channel && (
        <button
          aria-current={selected || undefined}
          aria-label={`${channel.name}を選択`}
          className="rounded-row absolute inset-0"
          onClick={onSelect}
          type="button"
        />
      )}
      <span
        className={cx(
          "flex w-3.5 shrink-0 justify-center",
          selected ? "text-ink" : "text-ink-tertiary"
        )}
      >
        <SymbolIcon name={symbol} size={13} />
      </span>
      <span
        className={cx(
          "text-body min-w-0 flex-1 truncate tracking-[-0.005em]",
          selected ? "font-semibold" : "font-medium"
        )}
        data-snap
        title={name}
      >
        {name}
      </span>
      {collapsed && (
        <CollapsedBadge hasFailure={hasFailure} itemCount={itemCount} />
      )}
      <ChannelActions
        canAddQuery={canAddQuery}
        canEdit={channel !== null}
        collapsed={collapsed}
        onAddQuery={onAddQuery}
        onEdit={onEdit}
        onToggleCollapse={onToggleCollapse}
      />
    </div>
  );
};
