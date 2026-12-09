import { dispatch, useViewState } from "../../shared/core";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { ChannelList } from "../../widgets/channel-list/channel-list";

/** ステップ1のプレースホルダー。コアからの往復(状態の読み込みと `SelectChannel`)を確かめる */
export const ChannelsPage = () => {
  const view = useViewState();
  if (!view) {
    return null;
  }
  return (
    <main className="rounded-surface bg-surface shadow-overlay h-full p-4">
      <h1 className="text-title text-ink mb-3 flex items-center gap-2">
        <SymbolIcon name="tray.full" size={18} weight="medium" />
        Patrol
      </h1>
      <ChannelList
        channels={view.channels}
        onSelect={(channelId) => dispatch({ type: "selectChannel", channelId })}
        selectedChannelId={view.selectedChannelId}
      />
    </main>
  );
};
