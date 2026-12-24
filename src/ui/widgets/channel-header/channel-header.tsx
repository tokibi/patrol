import type { FeedScope } from "../../shared/core/generated/FeedScope";
import { useMessages } from "../../shared/i18n";
import type { Messages } from "../../shared/i18n";
import { CountBadge } from "../../shared/ui/count-badge";
import { cx } from "../../shared/ui/cx";
import { IconButton } from "../../shared/ui/icon-button";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface ChannelHeaderProps {
  scope: FeedScope;
  activityOpen: boolean;
  unreadCount: number;
  /** Offered only while one channel is displayed */
  onEditChannel?: (channelId: string) => void;
  onToggleActivity: () => void;
}

/** The icon and the text that name what the panel shows */
const heading = (scope: FeedScope, t: Messages["channelHeader"]) => {
  switch (scope.type) {
    case "channel": {
      return { symbol: scope.channel.symbol, title: scope.channel.name };
    }
    case "channels": {
      return { symbol: "square.stack", title: t.showingChannels(scope.count) };
    }
    default: {
      return { symbol: "tray.full", title: "—" };
    }
  }
};

/**
 * The shared header of the displayed channels. It spans both the feed and the activity as one header,
 * and shows through the structure that the activity belongs to these channels
 */
export const ChannelHeader = ({
  scope,
  activityOpen,
  unreadCount,
  onEditChannel,
  onToggleActivity,
}: ChannelHeaderProps) => {
  const t = useMessages().channelHeader;
  const { symbol, title } = heading(scope, t);
  const channel = scope.type === "channel" ? scope.channel : null;
  return (
    <header className="border-border h-header flex shrink-0 items-center justify-between gap-3 border-b px-4">
      <div className="flex min-w-0 items-center gap-2.5">
        <span className="bg-chip text-ink rounded-button flex size-7 shrink-0 items-center justify-center">
          <SymbolIcon name={symbol} size={14} />
        </span>
        <span
          className="text-heading text-ink tracking-heading min-w-0 truncate font-bold"
          data-snap
        >
          {title}
        </span>
      </div>
      <div className="flex shrink-0 items-center gap-1">
        {channel && onEditChannel && (
          <IconButton
            box={28}
            onClick={() => onEditChannel(channel.id)}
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
