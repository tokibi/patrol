import type {
  QueryDropTarget,
  SidebarGroup,
  SidebarGroupView,
  SidebarView,
  StatusView,
} from "../../shared/core";
import { cx } from "../../shared/ui/cx";
import { IconButton } from "../../shared/ui/icon-button";
import { ScrollArea } from "../../shared/ui/scroll-area";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { ChannelRow } from "./channel-row";
import { NavRow } from "./nav-row";
import { QueryRow } from "./query-row";
import { dropEdge, headerRowId } from "./reorder";
import type { Reorder } from "./reorder";
import { StatusCard } from "./status-card";
import { useReorder } from "./use-reorder";

interface SidebarProps {
  view: SidebarView;
  status: StatusView;
  /** 幅(px)。ペイン幅はコアが決める */
  width: number;
  onRefresh: () => void;
  onAddChannel: () => void;
  onToggleSettings: () => void;
  onSelectChannel: (channelId: string) => void;
  onToggleGroup: (group: SidebarGroup) => void;
  onAddQuery: (channelId: string) => void;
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

/** ドロップ位置の挿入線。対象の上辺か下辺に、システムのアクセントカラーで引く */
const DropLine = ({ edge }: { edge: "top" | "bottom" }) => (
  <span
    className={cx(
      "rounded-full bg-accent pointer-events-none absolute inset-x-0 h-0.5",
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
  reorder: Reorder | null;
}

/** チャンネルの見出し行。クエリを掴んで見出しへ落とすと、グループ先頭への挿入になるので、線は下辺に引く */
const GroupHeader = ({
  group,
  canAddQuery,
  reorder,
  onSelectChannel,
  onToggleGroup,
  onAddQuery,
  onEditChannel,
}: GroupProps) => {
  const { channel } = group;
  const rowId = headerRowId(groupKey(group.group));
  return (
    <div className="relative" data-row={rowId}>
      <ChannelRow
        canAddQuery={canAddQuery}
        channel={channel}
        collapsed={group.collapsed}
        onAddQuery={() => channel && onAddQuery(channel.id)}
        onEdit={() => channel && onEditChannel(channel.id)}
        onSelect={() => channel && onSelectChannel(channel.id)}
        onToggleCollapse={() => onToggleGroup(group.group)}
        selected={group.selected}
      />
      {dropEdge(reorder, "query", rowId) && <DropLine edge="bottom" />}
    </div>
  );
};

/** 配下のクエリ行と、包含を示すツリーレール */
const QueryRows = ({
  group,
  reorder,
  onEditQuery,
  onJumpToQuery,
}: Pick<GroupProps, "group" | "reorder" | "onEditQuery" | "onJumpToQuery">) => {
  const key = groupKey(group.group);
  const draggedId = reorder?.kind === "query" ? reorder.draggedId : null;
  return (
    <div className="relative flex flex-col gap-px">
      {group.queries.map((query) => {
        const edge = dropEdge(reorder, "query", query.id);
        return (
          <div
            className={cx(
              "relative pl-5",
              draggedId === query.id && "opacity-50"
            )}
            data-group={key}
            data-row={query.id}
            key={query.id}
          >
            <QueryRow
              inSelectedChannel={group.selected}
              onEdit={() => onEditQuery(query.id)}
              onJump={() => onJumpToQuery(query.id)}
              query={query}
            />
            {edge && <DropLine edge={edge} />}
          </div>
        );
      })}
      {/* ツリーレール。親アイコンの中心から下ろす。選択中は濃く、わずかに太くする(背景色は使わない) */}
      <span
        className={cx(
          "rounded-full pointer-events-none absolute inset-y-[3px]",
          group.selected
            ? "bg-ink-secondary left-[13.5px] w-[3px]"
            : "bg-ink-faint left-3.5 w-0.5"
        )}
      />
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
    <div
      className={cx("relative flex flex-col gap-px", dragged && "opacity-50")}
    >
      <GroupHeader {...props} />
      {!group.collapsed && <QueryRows {...props} />}
      {groupEdge && <DropLine edge={groupEdge} />}
    </div>
  );
};

/**
 * サイドバー。チャンネルを最上位とするツリーに、配下のクエリ行を束ねる。
 * 見出しの右端に手動同期とチャンネル追加、下部に状況カードと設定への入口を置く。
 * チャンネル行とクエリ行は、ドラッグで並び替える（並び順はコアが決める）
 */
export const Sidebar = ({
  view,
  status,
  width,
  onRefresh,
  onAddChannel,
  onToggleSettings,
  onMoveQuery,
  onMoveChannel,
  ...rows
}: SidebarProps) => {
  const { reorder, handlers } = useReorder({ onMoveQuery, onMoveChannel });
  return (
    <aside className="flex min-h-0 shrink-0 flex-col" style={{ width }}>
      <div className="flex h-[38px] shrink-0 items-center gap-1.5 pr-1.5 pl-3.5">
        <span className="text-ink-secondary flex w-[18px] justify-center">
          <SymbolIcon name="line.3.horizontal.decrease" size={12} />
        </span>
        <span className="text-title text-ink whitespace-nowrap" data-snap>
          クエリ
        </span>
        <span className="min-w-0 flex-1" />
        <IconButton
          box={24}
          onClick={onRefresh}
          symbol="arrow.clockwise"
          symbolSize={12}
          title="今すぐ同期"
        />
        <IconButton
          box={24}
          onClick={onAddChannel}
          symbol="plus"
          symbolSize={12}
          title="チャンネルを追加"
        />
      </div>
      <ScrollArea>
        <div className="flex flex-col gap-2 p-1.5" {...handlers}>
          {view.groups.map((group) => (
            <ChannelGroup
              canAddQuery={view.canAddQuery}
              group={group}
              key={groupKey(group.group)}
              reorder={reorder}
              {...rows}
            />
          ))}
        </div>
      </ScrollArea>
      <StatusCard status={status} />
      <NavRow
        onClick={onToggleSettings}
        selected={view.settingsSelected}
        symbol="gearshape"
        title="設定"
      />
    </aside>
  );
};
