import type { ActivityTab, ActivityView } from "../../shared/core";
import { useLocale, useMessages } from "../../shared/i18n";
import { cx } from "../../shared/ui/cx";
import { dayBucketLabel } from "../../shared/ui/format";
import { ScrollArea } from "../../shared/ui/scroll-area";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { ActivityRow } from "./activity-row";

interface ActivityProps {
  activity: ActivityView;
  /** 幅(px)。ペイン幅はコアが決める */
  width: number;
  onSetTab: (tab: ActivityTab) => void;
  onArchive: () => void;
  /** 1行をアーカイブする。`id` は行のID */
  onArchiveRow: (id: string) => void;
}

interface TabButtonProps {
  title: string;
  count: number;
  selected: boolean;
  onClick: () => void;
}

/** 2分割セグメントコントロールの各タブ */
const TabButton = ({ title, count, selected, onClick }: TabButtonProps) => (
  <button
    aria-pressed={selected}
    className={cx(
      "rounded-control text-meta flex min-w-0 items-center justify-center gap-1 px-2.5 py-1 font-medium whitespace-nowrap transition-all duration-150",
      selected
        ? "bg-selected text-ink shadow-pill"
        : "text-ink-secondary hover:text-ink"
    )}
    onClick={onClick}
    type="button"
  >
    <span className="min-w-0 truncate" data-snap>
      {title}
    </span>
    <span
      className="text-micro text-ink-tertiary shrink-0 tabular-nums"
      data-snap
    >
      {count}
    </span>
  </button>
);

/**
 * アクティビティ（右ペイン）。共通のチャンネル見出しの下に収まる従属カラムとして、
 * 未読/アーカイブのセグメント切替と一括アーカイブを1行に、その下に日ごとのタイムラインを並べる。
 * ペインの名前はチャンネル見出しの「アクティビティ」ボタンが示すので、小見出しは置かない。
 * 1行に収まるよう、タブは残りの幅を分け合い、一括アーカイブはペインが380px未満ならアイコンだけにする
 * (最小の260pxでは文字付きのボタンとタブが並ばない)
 */
export const Activity = ({
  activity,
  width,
  onSetTab,
  onArchive,
  onArchiveRow,
}: ActivityProps) => {
  const locale = useLocale();
  const t = useMessages().activity;
  return (
    <section
      aria-label={t.label}
      className="@container flex min-h-0 shrink-0 flex-col"
      style={{ width }}
    >
      <div className="flex shrink-0 items-center gap-2 px-4 pt-3 pb-2">
        <div className="bg-chip rounded-row grid min-w-0 flex-1 grid-cols-2 p-[2.5px]">
          <TabButton
            count={activity.unreadCount}
            onClick={() => onSetTab("unread")}
            selected={activity.tab === "unread"}
            title={t.unread}
          />
          <TabButton
            count={activity.archivedCount}
            onClick={() => onSetTab("archived")}
            selected={activity.tab === "archived"}
            title={t.archive}
          />
        </div>
        {activity.canArchive && (
          <button
            aria-label={t.archiveAll}
            className="rounded-control text-meta text-ink-tertiary hover:bg-hover hover:text-ink inline-flex shrink-0 items-center gap-1 px-1.5 py-1 transition-colors duration-150"
            onClick={onArchive}
            title={t.archiveAllTitle}
            type="button"
          >
            <SymbolIcon name="archivebox" size={11} />
            <span className="hidden @min-[380px]:inline">{t.archiveAll}</span>
          </button>
        )}
      </div>
      <ScrollArea>
        <div className="px-4 pt-1 pb-4">
          {activity.groups.length === 0 ? (
            <div className="text-meta text-ink-tertiary py-10 text-center">
              {activity.tab === "unread" ? t.emptyUnread : t.emptyArchived}
            </div>
          ) : (
            activity.groups.map((group, groupIndex) => (
              <div
                className={groupIndex > 0 ? "mt-4" : undefined}
                key={group.key}
              >
                <div className="mb-1.5 flex items-center gap-2">
                  <span
                    className="text-micro text-ink-tertiary shrink-0 font-semibold whitespace-nowrap"
                    data-snap
                  >
                    {dayBucketLabel(group.day, locale)}
                  </span>
                  <span className="bg-separator h-px min-w-0 flex-1" />
                </div>
                <div className="relative flex flex-col gap-1">
                  {/* 最初のノードの中心から、最後の行の中身の下端まで(ホバーで太くなる線と同じ終わり) */}
                  <span className="bg-separator pointer-events-none absolute top-3.5 bottom-1.5 left-[9.5px] w-px" />
                  {group.entries.map((row) => (
                    <ActivityRow
                      key={row.id}
                      onArchive={
                        activity.canArchive
                          ? () => onArchiveRow(row.id)
                          : undefined
                      }
                      row={row}
                    />
                  ))}
                </div>
              </div>
            ))
          )}
        </div>
      </ScrollArea>
    </section>
  );
};
