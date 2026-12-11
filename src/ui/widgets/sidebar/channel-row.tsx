import type { ReactNode } from "react";

import type { ChannelSummary } from "../../shared/core/generated/ChannelSummary";
import { useMessages } from "../../shared/i18n";
import { CountBadge } from "../../shared/ui/count-badge";
import { cx } from "../../shared/ui/cx";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface ChannelRowProps {
  /** 未所属グループ（削除済みチャンネルを参照するクエリの受け皿）は null。選択・追加・設定はできない */
  channel: ChannelSummary | null;
  selected: boolean;
  collapsed: boolean;
  itemCount: number;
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
      "rounded-nested hover:text-ink relative size-5 shrink-0 items-center justify-center transition-colors duration-150",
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
}) => {
  const t = useMessages().sidebar;
  return (
    <>
      {canEdit && canAddQuery && (
        <InlineButton
          className="text-ink-tertiary hidden group-hover/row:flex"
          onClick={onAddQuery}
          title={t.addQueryToChannel}
        >
          <SymbolIcon name="plus" size={12} weight="medium" />
        </InlineButton>
      )}
      {canEdit && (
        <InlineButton
          className="text-ink-tertiary hidden group-hover/row:flex"
          onClick={onEdit}
          title={t.channelSettings}
        >
          <SymbolIcon name="gearshape" size={12} />
        </InlineButton>
      )}
      <InlineButton
        className="text-ink-tertiary hidden group-hover/row:flex"
        onClick={onToggleCollapse}
        title={collapsed ? t.showQueries : t.hideQueries}
      >
        <span className={collapsed ? undefined : "-rotate-90"}>
          <SymbolIcon name="chevron.left" size={10} weight="semibold" />
        </span>
      </InlineButton>
    </>
  );
};

/**
 * チャンネル行。選択中は浮き上がる白いピルで示し、折り畳み時のみ右端に
 * クエリ行と同じ件数のバッジを表示する。ホバー中は操作のボタンに替わる。
 * 行の高さは固定する。中身の高さで決めると、シンボルごとに行の高さが変わり、ホバーで操作のボタンが出たときに行が伸びて下の行がずれる
 */
export const ChannelRow = ({
  channel,
  selected,
  collapsed,
  itemCount,
  canAddQuery,
  onSelect,
  onToggleCollapse,
  onAddQuery,
  onEdit,
}: ChannelRowProps) => {
  const t = useMessages().sidebar;
  const name = channel?.name ?? t.unknownChannel;
  const symbol = channel?.symbol ?? "questionmark.circle.dashed";

  return (
    <div
      className={cx(
        "group/row rounded-row relative flex h-[30px] items-center gap-2 px-2.5 transition-colors duration-150",
        selected
          ? "bg-selected text-ink shadow-pill"
          : "text-ink-secondary hover:bg-hover"
      )}
    >
      {/* 行全体を覆う選択のボタン。入れ子のボタンは作れないので、小さな操作はこの手前に重ねる */}
      {channel && (
        <button
          aria-current={selected || undefined}
          aria-label={t.selectChannel(channel.name)}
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
      {collapsed && itemCount > 0 && (
        <CountBadge
          className="shrink-0 group-hover/row:hidden"
          count={itemCount}
        />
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
