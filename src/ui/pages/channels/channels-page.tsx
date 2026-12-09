import { dispatch, useViewState } from "../../shared/core";
import type { StatusView } from "../../shared/core";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { ChannelList } from "../../widgets/channel-list/channel-list";

/** 取得状態の文言。文言はUIが決め、コアは種類だけを渡す */
const STATUS_TEXT: Record<StatusView["kind"], string> = {
  authError: "認証エラー",
  networkError: "オフライン",
  ok: "最新",
  rateLimited: "レート制限中",
  settingUp: "準備中",
};

/** プレースホルダー。コアからの状態の読み込みと `SelectChannel` の往復を確かめる。パネルの画面は6bで作る */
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
        groups={view.sidebar.groups}
        onSelect={(channelId) => dispatch({ type: "selectChannel", channelId })}
      />
      <p className="text-meta text-ink-muted mt-3">
        {STATUS_TEXT[view.status.kind]}
        {view.lastUpdated ? ` ・ ${view.lastUpdated}` : ""}
      </p>
    </main>
  );
};
