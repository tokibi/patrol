import type { ActivityTab, ActivityView } from "../../shared/core";
import { cx } from "../../shared/ui/cx";
import { dayBucketLabel } from "../../shared/ui/format";
import { IconButton } from "../../shared/ui/icon-button";
import { ScrollArea } from "../../shared/ui/scroll-area";
import { ActivityRow } from "./activity-row";

interface ActivityProps {
  activity: ActivityView;
  /** 幅(px)。ペイン幅はコアが決める */
  width: number;
  onSetTab: (tab: ActivityTab) => void;
  onArchive: () => void;
  onToggleActivity: () => void;
}

interface TabButtonProps {
  title: string;
  count: number;
  selected: boolean;
  onClick: () => void;
}

/** 未読とアーカイブ済みの切り替え。選択は、面やアクセントカラーではなく、文字と下線で示す */
const TabButton = ({ title, count, selected, onClick }: TabButtonProps) => (
  <button
    aria-pressed={selected}
    className="group/tab text-meta relative flex h-5 shrink-0 items-center gap-1 font-medium whitespace-nowrap"
    onClick={onClick}
    type="button"
  >
    <span
      className={cx(
        "group-hover/tab:text-ink",
        selected ? "text-ink" : "text-ink-tertiary"
      )}
      data-snap
    >
      {title}
    </span>
    <span
      className={cx(
        "tabular-nums",
        selected ? "text-ink-tertiary" : "text-ink-faint"
      )}
      data-snap
    >
      {count}
    </span>
    {selected && (
      <span className="bg-ink-secondary absolute inset-x-0 bottom-0 h-px" />
    )}
  </button>
);

/**
 * アクティビティ（右ペイン）。固定の見出し（タイトル、未読とアーカイブのタブ、一括アーカイブ、開閉）と、
 * 発生日ごとに見出しを付けたイベントの履歴。選択中チャンネルにスコープされ、複数クエリが同時に検出した同じイベントは1行に畳まれている。
 * 一括アーカイブは履歴を消さないので確認は挟まず、ボタンの場所は常に確保して、ホバーしたときだけ見せる（レイアウトが動かない）
 */
export const Activity = ({
  activity,
  width,
  onSetTab,
  onArchive,
  onToggleActivity,
}: ActivityProps) => (
  <section
    className="group/col flex min-h-0 shrink-0 flex-col"
    style={{ width }}
  >
    <div className="h-[38px] shrink-0 px-3.5">
      {/* 見出しの内側の幅をコンテナクエリで測り、290px以上のときだけタイトルを出す（タイトル、2つのタブ、2つの操作を間隔8pxで並べられる広さ） */}
      <div className="@container h-full">
        <div className="flex h-full items-center gap-2">
          <span
            className="text-body text-ink-secondary hidden shrink-0 font-semibold whitespace-nowrap @min-[290px]:block"
            data-snap
          >
            アクティビティ
          </span>
          <span className="hidden min-w-2 flex-1 @min-[290px]:block" />
          <TabButton
            count={activity.unreadCount}
            onClick={() => onSetTab("unread")}
            selected={activity.tab === "unread"}
            title="未読"
          />
          <TabButton
            count={activity.archivedCount}
            onClick={() => onSetTab("archived")}
            selected={activity.tab === "archived"}
            title="アーカイブ"
          />
          <span className="min-w-2 flex-1 @min-[290px]:hidden" />
          <IconButton
            box={22}
            className={cx(
              "pointer-events-none opacity-0",
              activity.canArchive &&
                "group-hover/col:pointer-events-auto group-hover/col:opacity-100"
            )}
            hoverFill="strong"
            onClick={onArchive}
            symbol="archivebox"
            symbolSize={12}
            title="このチャンネルの未読をすべてアーカイブ"
            weight="medium"
          />
          <IconButton
            box={22}
            onClick={onToggleActivity}
            symbol="chevron.left.2"
            symbolSize={13}
            title="アクティビティを隠す"
            tone="raised"
          />
        </div>
      </div>
    </div>
    <ScrollArea>
      <div className="px-1.5 pb-3">
        {activity.groups.length === 0 ? (
          <div className="text-body text-ink-tertiary pt-2 pl-[38px]">なし</div>
        ) : (
          activity.groups.map((group) => (
            <div key={group.key}>
              <div className="flex items-center gap-1.5 px-2.5 pt-3.5 pb-1">
                <span
                  className="text-body text-ink font-semibold whitespace-nowrap"
                  data-snap
                >
                  {dayBucketLabel(group.day)}
                </span>
                <span className="bg-separator h-px min-w-0 flex-1" />
              </div>
              {group.entries.map((row) => (
                <ActivityRow key={row.id} row={row} />
              ))}
            </div>
          ))
        )}
      </div>
    </ScrollArea>
  </section>
);
