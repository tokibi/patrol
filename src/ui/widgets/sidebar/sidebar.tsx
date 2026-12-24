import type {
  QueryDropTarget,
  SidebarGroup,
  SidebarGroupView,
  SidebarView,
} from "../../shared/core";
import { useLocale, useMessages } from "../../shared/i18n";
import { cx } from "../../shared/ui/cx";
import { relativeTime } from "../../shared/ui/format";
import { IconButton } from "../../shared/ui/icon-button";
import { ScrollArea } from "../../shared/ui/scroll-area";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { useNow } from "../../shared/ui/use-now";
import { ChannelRow } from "./channel-row";
import { QueryRow } from "./query-row";
import { dropEdge, headerRowId } from "./reorder";
import type { Reorder } from "./reorder";
import { useReorder } from "./use-reorder";

interface SidebarProps {
  view: SidebarView;
  /** The last update time (ISO 8601). Added to the tooltip of the sync button */
  lastUpdated: string | null;
  /** Width (px). The core decides the pane width */
  width: number;
  onRefresh: () => void;
  onAddChannel: (name: string) => void;
  onToggleSettings: () => void;
  onSelectChannel: (channelId: string) => void;
  /** Adds the channel to the displayed ones, or removes it */
  onToggleChannel: (channelId: string) => void;
  onToggleGroup: (group: SidebarGroup) => void;
  onAddQuery: (channelId: string, name: string) => void;
  onEditChannel: (channelId: string) => void;
  onEditQuery: (queryId: string) => void;
  onJumpToQuery: (queryId: string) => void;
  onMoveQuery: (queryId: string, target: QueryDropTarget) => void;
  onMoveChannel: (
    channelId: string,
    target: SidebarGroup,
    after: boolean
  ) => void;
}

/** The key that identifies a group (a channel id, or `unaffiliated`). Same as `SidebarGroup::key` in the core */
const groupKey = (group: SidebarGroup) =>
  group.type === "channel" ? group.channelId : "unaffiliated";

/** The insertion line at the drop position. Drawn in the accent color on the top or bottom edge of the target */
const DropLine = ({ edge }: { edge: "top" | "bottom" }) => (
  <span
    className={cx(
      "bg-accent pointer-events-none absolute inset-x-0 h-0.5 rounded-full",
      edge === "top" ? "top-0" : "bottom-0"
    )}
  />
);

/** Whether the group is drawn as a current one. While the settings row is selected, no group is */
const isCurrent = (group: SidebarGroupView, settingsSelected: boolean) =>
  group.selected && !settingsSelected;

type RowHandlers = Pick<
  SidebarProps,
  | "onSelectChannel"
  | "onToggleChannel"
  | "onToggleGroup"
  | "onAddQuery"
  | "onEditChannel"
  | "onEditQuery"
  | "onJumpToQuery"
>;

interface GroupProps extends RowHandlers {
  group: SidebarGroupView;
  canAddQuery: boolean;
  settingsSelected: boolean;
  reorder: Reorder | null;
}

/** The heading row of a channel. Grabbing a query and dropping it on the heading inserts at the head of the group, so the line is drawn on the bottom edge */
const GroupHeader = ({
  group,
  canAddQuery,
  settingsSelected,
  reorder,
  onSelectChannel,
  onToggleChannel,
  onToggleGroup,
  onAddQuery,
  onEditChannel,
}: GroupProps) => {
  const t = useMessages().sidebar;
  const { channel } = group;
  const rowId = headerRowId(groupKey(group.group));
  return (
    <div className="relative" data-row={rowId}>
      <ChannelRow
        canAddQuery={canAddQuery}
        channel={channel}
        collapsed={group.collapsed}
        displayed={group.selected}
        itemCount={group.itemCount}
        onAddQuery={() => channel && onAddQuery(channel.id, t.newQueryName)}
        onEdit={() => channel && onEditChannel(channel.id)}
        onSelect={() => channel && onSelectChannel(channel.id)}
        onToggleCollapse={() => onToggleGroup(group.group)}
        onToggleDisplayed={() => channel && onToggleChannel(channel.id)}
        selected={isCurrent(group, settingsSelected)}
      />
      {dropEdge(reorder, "query", rowId) && <DropLine edge="bottom" />}
    </div>
  );
};

/** The query rows under it and a tree rail that shows containment */
const QueryRows = ({
  group,
  settingsSelected,
  reorder,
  onEditQuery,
  onJumpToQuery,
}: Pick<
  GroupProps,
  "group" | "settingsSelected" | "reorder" | "onEditQuery" | "onJumpToQuery"
>) => {
  const key = groupKey(group.group);
  const draggedId = reorder?.kind === "query" ? reorder.draggedId : null;
  const highlighted = isCurrent(group, settingsSelected);
  return (
    <div className="border-border relative mt-1 ml-[17px] flex flex-col gap-0.5 border-l pl-1.5">
      {group.queries.map((query) => {
        const edge = dropEdge(reorder, "query", query.id);
        return (
          <div
            className={cx("relative", draggedId === query.id && "opacity-50")}
            data-group={key}
            data-row={query.id}
            key={query.id}
          >
            <QueryRow
              inDisplayedChannel={highlighted}
              onEdit={() => onEditQuery(query.id)}
              onJump={() => onJumpToQuery(query.id)}
              query={query}
            />
            {edge && <DropLine edge={edge} />}
          </div>
        );
      })}
    </div>
  );
};

/**
 * A channel group. A displayed channel's group floats on a white surface, heading and query rows together.
 * An expanded group keeps the same space below its rows whether it is displayed or not, so that toggling does not move the rows below.
 * When a channel is grabbed, the whole group fades, and the insertion line is drawn on the top or bottom edge of the group
 */
const ChannelGroup = (props: GroupProps) => {
  const { group, reorder, settingsSelected } = props;
  const key = groupKey(group.group);
  const groupEdge = dropEdge(reorder, "channel", key);
  const dragged = reorder?.kind === "channel" && reorder.draggedKey === key;
  const expanded = !group.collapsed && group.queries.length > 0;
  return (
    <div
      className={cx(
        "rounded-row relative flex flex-col transition-colors duration-150",
        expanded && "pb-1.5",
        isCurrent(group, settingsSelected) && "bg-selected shadow-pill",
        dragged && "opacity-50"
      )}
    >
      <GroupHeader {...props} />
      {expanded && <QueryRows {...props} />}
      {groupEdge && <DropLine edge={groupEdge} />}
    </div>
  );
};

/**
 * The sidebar. At the top it lines up the app name and app-wide actions (sync now, add channel, settings),
 * and below that places the tree of channels and their queries. The last update time is shown in the tooltip of the sync button
 */
export const Sidebar = ({
  view,
  lastUpdated,
  width,
  onRefresh,
  onAddChannel,
  onToggleSettings,
  onMoveQuery,
  onMoveChannel,
  ...rows
}: SidebarProps) => {
  const now = useNow();
  const locale = useLocale();
  const t = useMessages().sidebar;
  const { reorder, handlers } = useReorder({ onMoveQuery, onMoveChannel });
  const refreshTitle = lastUpdated
    ? t.syncNowWithLastUpdated(
        relativeTime(Date.parse(lastUpdated), now, locale)
      )
    : t.syncNow;

  return (
    <aside className="flex min-h-0 shrink-0 flex-col" style={{ width }}>
      <ScrollArea>
        {/* The 8px strip to the right of the sidebar completes the right padding, so a group has 12px on both sides */}
        <div className="flex flex-col gap-2 pt-1 pr-1 pb-3 pl-3" {...handlers}>
          {view.groups.map((group) => (
            <ChannelGroup
              canAddQuery={view.canAddQuery}
              group={group}
              key={groupKey(group.group)}
              reorder={reorder}
              settingsSelected={view.settingsSelected}
              {...rows}
            />
          ))}
        </div>
      </ScrollArea>
      {/* The bar at the bottom. When the label fits (it needs 220 px in Japanese), the add-channel button shows it at the left and the refresh and settings icons sit at the right.
          When it does not, the button shows only its icon and the three icons are spaced evenly */}
      <div className="@container shrink-0">
        <div className="h-header flex items-center justify-evenly pr-1 pl-3 @min-[232px]:justify-between">
          {/* Laid out like a channel row (10 px padding, a 14 px icon slot, an 8 px gap), so its icon and label line up with the channels above.
              Without the label, a 7 px padding makes it the 28 px square of the icon buttons */}
          <button
            aria-label={t.addChannel}
            className="rounded-control text-ink-secondary hover:bg-hover hover:text-ink flex h-7 min-w-0 items-center gap-2 px-[7px] transition-colors duration-150 @min-[232px]:px-2.5"
            onClick={() => onAddChannel(t.newChannelName)}
            title={t.addChannel}
            type="button"
          >
            <span className="flex w-3.5 shrink-0 justify-center">
              <SymbolIcon name="plus" size={13} />
            </span>
            <span className="text-body hidden truncate font-medium @min-[232px]:inline">
              {t.addChannel}
            </span>
          </button>
          {/* Without the label, the group dissolves so that its two icons are spaced like the button */}
          <div className="contents @min-[232px]:flex @min-[232px]:shrink-0 @min-[232px]:items-center @min-[232px]:gap-0.5">
            <IconButton
              box={28}
              onClick={onRefresh}
              symbol="arrow.clockwise"
              symbolSize={13}
              title={refreshTitle}
              tone="raised"
            />
            <IconButton
              active={view.settingsSelected}
              box={28}
              onClick={onToggleSettings}
              symbol="gearshape"
              symbolSize={13}
              title={t.settings}
              tone="raised"
            />
          </div>
        </div>
      </div>
    </aside>
  );
};
