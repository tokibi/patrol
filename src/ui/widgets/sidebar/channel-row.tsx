import type { ReactNode } from "react";

import type { ChannelSummary } from "../../shared/core/generated/ChannelSummary";
import { useMessages } from "../../shared/i18n";
import { CountBadge } from "../../shared/ui/count-badge";
import { cx } from "../../shared/ui/cx";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface ChannelRowProps {
  /** null for the unassigned group (the catch-all for queries that refer to a deleted channel). It cannot be selected, added to, or configured */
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

/** A small in-row action. Placed in front of the selection button that covers the whole row */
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

/** Actions that appear at the right end on hover. Add a query (+), settings (⚙), and the expand/collapse chevron */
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
 * A channel row. The selected one is shown as a floating white pill, and only when collapsed,
 * it shows the same count badge as the query row at the right end. On hover it is replaced by the action buttons.
 * The row height is fixed. If it were decided by the content height, the row height would change per symbol, and when the action buttons appear on hover the row would grow and shift the rows below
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
      {/* The selection button that covers the whole row. Nested buttons cannot be made, so the small actions are layered in front of it */}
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
