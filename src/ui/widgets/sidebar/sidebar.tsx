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
import { useNow } from "../../shared/ui/use-now";
import { ChannelRow } from "./channel-row";
import { QueryRow } from "./query-row";
import { dropEdge, headerRowId } from "./reorder";
import type { Reorder } from "./reorder";
import { useReorder } from "./use-reorder";

interface SidebarProps {
  view: SidebarView;
  /** 最終更新時刻(ISO 8601)。同期ボタンのツールチップに添える */
  lastUpdated: string | null;
  /** 幅(px)。ペイン幅はコアが決める */
  width: number;
  onRefresh: () => void;
  onAddChannel: (name: string) => void;
  onToggleSettings: () => void;
  onSelectChannel: (channelId: string) => void;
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

/** グループを識別するキー（チャンネルのid、または `unaffiliated`）。コアの `SidebarGroup::key` と同じ */
const groupKey = (group: SidebarGroup) =>
  group.type === "channel" ? group.channelId : "unaffiliated";

/** ドロップ位置の挿入線。対象の上辺か下辺にアクセントカラーで引く */
const DropLine = ({ edge }: { edge: "top" | "bottom" }) => (
  <span
    className={cx(
      "bg-accent pointer-events-none absolute inset-x-0 h-0.5 rounded-full",
      edge === "top" ? "top-0" : "bottom-0"
    )}
  />
);

type RowHandlers = Pick<
  SidebarProps,
  | "onSelectChannel"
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

/** チャンネルの見出し行。クエリを掴んで見出しへ落とすと、グループ先頭への挿入になるので、線は下辺に引く */
const GroupHeader = ({
  group,
  canAddQuery,
  settingsSelected,
  reorder,
  onSelectChannel,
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
        itemCount={group.itemCount}
        onAddQuery={() => channel && onAddQuery(channel.id, t.newQueryName)}
        onEdit={() => channel && onEditChannel(channel.id)}
        onSelect={() => channel && onSelectChannel(channel.id)}
        onToggleCollapse={() => onToggleGroup(group.group)}
        selected={group.selected && !settingsSelected}
      />
      {dropEdge(reorder, "query", rowId) && <DropLine edge="bottom" />}
    </div>
  );
};

/** 配下のクエリ行と、包含を示すツリーレール */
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
  const highlighted = group.selected && !settingsSelected;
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
              inSelectedChannel={highlighted}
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

/** チャンネルのグループ。チャンネルを掴むと、グループごと薄くなり、挿入線はグループの上辺か下辺に引く */
const ChannelGroup = (props: GroupProps) => {
  const { group, reorder } = props;
  const key = groupKey(group.group);
  const groupEdge = dropEdge(reorder, "channel", key);
  const dragged = reorder?.kind === "channel" && reorder.draggedKey === key;
  return (
    <div className={cx("relative flex flex-col", dragged && "opacity-50")}>
      <GroupHeader {...props} />
      {!group.collapsed && group.queries.length > 0 && <QueryRows {...props} />}
      {groupEdge && <DropLine edge={groupEdge} />}
    </div>
  );
};

/**
 * サイドバー。最上部にアプリ名と全体操作（今すぐ同期・チャンネル追加・設定）を並べ、
 * その下にチャンネルと配下クエリのツリーを配置する。最終更新時刻は同期ボタンのツールチップに示す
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
      <div className="h-header flex shrink-0 items-center justify-between gap-2 pr-3 pl-4">
        <span
          className="text-title text-ink tracking-heading font-semibold whitespace-nowrap"
          data-snap
        >
          Patrol
        </span>
        <div className="flex shrink-0 items-center gap-0.5">
          <IconButton
            box={28}
            onClick={onRefresh}
            symbol="arrow.clockwise"
            symbolSize={13}
            title={refreshTitle}
            tone="raised"
          />
          <IconButton
            box={28}
            onClick={() => onAddChannel(t.newChannelName)}
            symbol="plus"
            symbolSize={13}
            title={t.addChannel}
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
      <ScrollArea>
        <div className="flex flex-col gap-2 px-3 pt-1 pb-3" {...handlers}>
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
    </aside>
  );
};
