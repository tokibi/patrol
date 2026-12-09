import type { SidebarGroupView } from "../../shared/core";

interface ChannelListProps {
  groups: SidebarGroupView[];
  onSelect: (channelId: string) => void;
}

/** チャンネルの一覧。選択中の行を強調し、クリックされたチャンネルのIDを渡す。所属先のないクエリの塊は出さない */
export const ChannelList = ({ groups, onSelect }: ChannelListProps) => (
  <ul className="flex flex-col gap-1">
    {groups.map((group) => {
      const { channel } = group;
      if (!channel) {
        return null;
      }
      return (
        <li key={channel.id}>
          <button
            aria-current={group.selected}
            className="rounded-control text-body text-ink aria-[current=true]:bg-surface-selected aria-[current=true]:text-accent flex w-full items-center gap-3 px-3 py-2 text-left"
            onClick={() => onSelect(channel.id)}
            type="button"
          >
            <span aria-hidden="true">{channel.symbol}</span>
            <span className="grow">{channel.name}</span>
            <span className="text-label text-ink-muted">
              {group.queries.reduce((total, query) => total + query.count, 0)}
            </span>
          </button>
        </li>
      );
    })}
  </ul>
);
