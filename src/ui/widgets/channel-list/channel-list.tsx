import type { ChannelView } from "../../shared/core";

interface ChannelListProps {
  channels: ChannelView[];
  selectedChannelId: string;
  onSelect: (channelId: string) => void;
}

/** チャンネルの一覧。選択中の行を強調し、クリックされたチャンネルのIDを渡す */
export const ChannelList = ({
  channels,
  selectedChannelId,
  onSelect,
}: ChannelListProps) => (
  <ul className="flex flex-col gap-1">
    {channels.map((channel) => (
      <li key={channel.id}>
        <button
          aria-current={channel.id === selectedChannelId}
          className="rounded-control text-body text-ink aria-[current=true]:bg-surface-selected aria-[current=true]:text-accent flex w-full items-center gap-3 px-3 py-2 text-left"
          onClick={() => onSelect(channel.id)}
          type="button"
        >
          <span aria-hidden="true">{channel.symbol}</span>
          <span className="grow">{channel.name}</span>
          <span className="text-label text-ink-muted">{channel.count}</span>
        </button>
      </li>
    ))}
  </ul>
);
