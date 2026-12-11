import type { ChannelSummary } from "../../shared/core/generated/ChannelSummary";
import { useMessages } from "../../shared/i18n";
import { CountBadge } from "../../shared/ui/count-badge";
import { cx } from "../../shared/ui/cx";
import { IconButton } from "../../shared/ui/icon-button";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface ChannelHeaderProps {
  channel: ChannelSummary | null;
  activityOpen: boolean;
  unreadCount: number;
  onEditChannel?: () => void;
  onToggleActivity: () => void;
}

/**
 * The shared header of the selected channel. It spans both the feed and the activity as one header,
 * and shows through the structure that the activity belongs to this channel
 */
export const ChannelHeader = ({
  channel,
  activityOpen,
  unreadCount,
  onEditChannel,
  onToggleActivity,
}: ChannelHeaderProps) => {
  const t = useMessages().channelHeader;
  return (
    <header className="border-border h-header flex shrink-0 items-center justify-between gap-3 border-b px-4">
      <div className="flex min-w-0 items-center gap-2.5">
        <span className="bg-chip text-ink rounded-button flex size-7 shrink-0 items-center justify-center">
          <SymbolIcon name={channel?.symbol ?? "tray.full"} size={14} />
        </span>
        <span
          className="text-heading text-ink tracking-heading min-w-0 truncate font-bold"
          data-snap
        >
          {channel?.name ?? "—"}
        </span>
      </div>
      <div className="flex shrink-0 items-center gap-1">
        {channel && onEditChannel && (
          <IconButton
            box={28}
            onClick={onEditChannel}
            symbol="gearshape"
            symbolSize={13}
            title={t.channelSettings}
          />
        )}
        <button
          aria-label={activityOpen ? t.hideActivity : t.showActivity}
          aria-pressed={activityOpen}
          className={cx(
            "rounded-button text-micro inline-flex h-7 items-center gap-1.5 px-2.5 font-medium transition-colors duration-150",
            activityOpen
              ? "bg-chip text-ink"
              : "text-ink-tertiary hover:bg-hover hover:text-ink"
          )}
          onClick={onToggleActivity}
          title={activityOpen ? t.hideActivity : t.showActivity}
          type="button"
        >
          <SymbolIcon name="sidebar.right" size={13} />
          <span>{t.activity}</span>
          {!activityOpen && unreadCount > 0 && (
            <CountBadge count={unreadCount} />
          )}
        </button>
      </div>
    </header>
  );
};
