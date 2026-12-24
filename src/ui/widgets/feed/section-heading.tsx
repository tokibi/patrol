import type { ChannelSummary } from "../../shared/core/generated/ChannelSummary";
import { useMessages } from "../../shared/i18n";
import { IconButton } from "../../shared/ui/icon-button";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface SectionHeadingProps {
  channel: ChannelSummary;
  onEdit: () => void;
}

/**
 * The heading of one channel's cards while the feed shows several channels. It is plain text on the panel.
 * The icon has a fixed-width slot so that the names line up whatever the symbol, and the settings button lines up with the cards' one
 */
export const SectionHeading = ({ channel, onEdit }: SectionHeadingProps) => {
  const t = useMessages().channelHeader;
  return (
    <div className="flex items-center gap-1.5 pr-3.5 pl-3">
      <span className="text-ink-secondary flex w-5 shrink-0 justify-center">
        <SymbolIcon name={channel.symbol} size={13} />
      </span>
      <h2
        className="text-body text-ink min-w-0 flex-1 truncate font-semibold"
        data-snap
        title={channel.name}
      >
        {channel.name}
      </h2>
      <IconButton
        box={24}
        onClick={onEdit}
        symbol="gearshape"
        symbolSize={12}
        title={t.channelSettings}
      />
    </div>
  );
};
