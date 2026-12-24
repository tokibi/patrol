import type { ReactNode } from "react";

import type { ChannelSummary } from "../../shared/core/generated/ChannelSummary";
import { useMessages } from "../../shared/i18n";
import { CountBadge } from "../../shared/ui/count-badge";
import { cx } from "../../shared/ui/cx";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface ChannelRowProps {
  /** null for the unassigned group (the catch-all for queries that refer to a deleted channel). It cannot be selected, added to, or configured */
  channel: ChannelSummary | null;
  /** Drawn as a current channel, on a floating white pill */
  selected: boolean;
  /** Whether the panel shows this channel (the state of the checkbox) */
  displayed: boolean;
  collapsed: boolean;
  itemCount: number;
  canAddQuery: boolean;
  onSelect: () => void;
  onToggleDisplayed: () => void;
  onToggleCollapse: () => void;
  onAddQuery: () => void;
  onEdit: () => void;
}

/**
 * The checkbox that takes the icon's place while the row is hovered or it has the keyboard focus.
 * The label is its hit area, from the left edge of the row through the icon slot, over the full height of the row.
 * It is hidden by opacity, so the keyboard reaches it even while hidden
 */
const DisplayCheckbox = ({
  title,
  checked,
  onToggle,
}: {
  title: string;
  checked: boolean;
  onToggle: () => void;
}) => (
  <label
    className="peer absolute inset-y-0 left-0 flex w-6 items-center justify-center pl-2.5 opacity-0 group-hover/row:opacity-100 has-focus-visible:opacity-100"
    title={title}
  >
    <span className="relative flex">
      <input
        aria-label={title}
        checked={checked}
        className="border-ink-tertiary bg-selected checked:border-accent checked:bg-accent rounded-check focus-visible:outline-accent/60 m-0 size-[13px] appearance-none border-[1.5px] focus-visible:outline-2 focus-visible:outline-offset-1"
        onChange={onToggle}
        type="checkbox"
      />
      {checked && (
        <span className="pointer-events-none absolute inset-0 flex items-center justify-center text-white">
          <SymbolIcon name="checkmark" size={8} weight="bold" />
        </span>
      )}
    </span>
  </label>
);

/** The icon slot of the row. A channel's icon gives way to the checkbox; the unassigned group only has its icon */
const RowIcon = ({
  channel,
  selected,
  displayed,
  onToggleDisplayed,
}: {
  channel: ChannelSummary | null;
  selected: boolean;
  displayed: boolean;
  onToggleDisplayed: () => void;
}) => {
  const t = useMessages().sidebar;
  return (
    <>
      {channel && (
        <DisplayCheckbox
          checked={displayed}
          onToggle={onToggleDisplayed}
          title={t.displayChannel(channel.name)}
        />
      )}
      <span
        className={cx(
          // The faded icon would otherwise take the clicks meant for the checkbox under it
          "pointer-events-none flex w-3.5 shrink-0 justify-center",
          selected ? "text-ink" : "text-ink-tertiary",
          channel &&
            "peer-has-focus-visible:opacity-0 group-hover/row:opacity-0"
        )}
      >
        <SymbolIcon
          name={channel?.symbol ?? "questionmark.circle.dashed"}
          size={13}
        />
      </span>
    </>
  );
};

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
 * A channel row. A displayed channel is shown as a floating white pill. Only when collapsed, it shows the same count badge as the query row at the right end.
 * On hover the badge is replaced by the action buttons, and the icon by the checkbox.
 * The row height is fixed. If it were decided by the content height, the row height would change per symbol, and when the action buttons appear on hover the row would grow and shift the rows below
 */
export const ChannelRow = ({
  channel,
  selected,
  displayed,
  collapsed,
  itemCount,
  canAddQuery,
  onSelect,
  onToggleDisplayed,
  onToggleCollapse,
  onAddQuery,
  onEdit,
}: ChannelRowProps) => {
  const t = useMessages().sidebar;
  const name = channel?.name ?? t.unknownChannel;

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
      <RowIcon
        channel={channel}
        displayed={displayed}
        onToggleDisplayed={onToggleDisplayed}
        selected={selected}
      />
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
