import type { ActivityTab, ActivityView } from "../../shared/core";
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
      "rounded-control text-meta flex items-center justify-center gap-1 py-1 font-medium whitespace-nowrap transition-all duration-150",
      selected
        ? "bg-selected text-ink shadow-pill"
        : "text-ink-secondary hover:text-ink"
    )}
    onClick={onClick}
    type="button"
  >
    <span data-snap>{title}</span>
    <span className="text-micro text-ink-tertiary tabular-nums" data-snap>
      {count}
    </span>
  </button>
);

/**
 * アクティビティ（右ペイン）。共通のチャンネル見出しの下に収まる従属カラムとして、
 * 「アクティビティ」小見出し、一括アーカイブ、未読/アーカイブのセグメント切替、日ごとのタイムラインを並べる
 */
export const Activity = ({
  activity,
  width,
  onSetTab,
  onArchive,
}: ActivityProps) => (
  <section
    aria-label="アクティビティ"
    className="flex min-h-0 shrink-0 flex-col"
    style={{ width }}
  >
    <div className="shrink-0 space-y-2.5 px-4 pt-3.5 pb-2.5">
      <div className="flex items-center justify-between gap-2">
        <span
          className="text-meta text-ink-secondary font-semibold whitespace-nowrap"
          data-snap
        >
          アクティビティ
        </span>
        {activity.canArchive && (
          <button
            className="rounded-control text-micro text-ink-tertiary hover:bg-hover hover:text-ink inline-flex items-center gap-1 px-1.5 py-0.5 transition-colors duration-150"
            onClick={onArchive}
            title="このチャンネルの未読をすべてアーカイブ"
            type="button"
          >
            <SymbolIcon name="archivebox" size={11} />
            <span>すべてアーカイブ</span>
          </button>
        )}
      </div>
      <div className="bg-chip rounded-row grid grid-cols-2 p-[2.5px]">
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
      </div>
    </div>
    <ScrollArea>
      <div className="px-4 pt-1 pb-4">
        {activity.groups.length === 0 ? (
          <div className="text-meta text-ink-tertiary py-10 text-center">
            {activity.tab === "unread"
              ? "未読のアクティビティはありません"
              : "アーカイブ済みの履歴はありません"}
          </div>
        ) : (
          activity.groups.map((group, groupIndex) => (
            <div
              className={groupIndex > 0 ? "mt-5" : undefined}
              key={group.key}
            >
              <div className="mb-2 flex items-center gap-2">
                <span
                  className="text-micro text-ink-tertiary shrink-0 font-semibold whitespace-nowrap"
                  data-snap
                >
                  {dayBucketLabel(group.day)}
                </span>
                <span className="bg-separator h-px min-w-0 flex-1" />
              </div>
              <div className="relative flex flex-col gap-1">
                <span className="bg-separator pointer-events-none absolute top-3.5 bottom-3.5 left-[9.5px] w-px" />
                {group.entries.map((row) => (
                  <ActivityRow key={row.id} row={row} />
                ))}
              </div>
            </div>
          ))
        )}
      </div>
    </ScrollArea>
  </section>
);
