import { useEffect, useRef } from "react";

import { dispatch, useViewState } from "../../shared/core";
import type { PaneHandle, ViewState } from "../../shared/core";
import { LocaleProvider } from "../../shared/i18n";
import { useQuitKey } from "../../shared/ui/use-quit-key";
import { useSnappedText } from "../../shared/ui/use-typography";
import { Activity } from "../../widgets/activity/activity";
import { ChannelHeader } from "../../widgets/channel-header/channel-header";
import { Feed } from "../../widgets/feed/feed";
import { PaneResizeHandle } from "../../widgets/pane-resize/pane-resize-handle";
import { SettingsPane } from "../../widgets/settings/settings-pane";
import { Sidebar } from "../../widgets/sidebar/sidebar";
import { StatusBanner } from "../../widgets/status-banner/status-banner";
import { DialogHost } from "./dialog-host";

/** ペインの境界のハンドルが、コアに渡す2つの操作 */
const paneDrag = (handle: PaneHandle) => ({
  name: handle,
  onDrag: (dx: number) => dispatch({ type: "dragPane", handle, dx }),
  onEnd: () => dispatch({ type: "endPaneDrag" }),
});

/**
 * パネル。全高サイドバーと、右側のワークスペース領域（最上部のアプリ全体ステータスバー＋
 * 選択中チャンネルのワークスペースカード）を並べる。
 * チャンネル見出しはフィードとアクティビティを横断させ、アクティビティがこのチャンネルに属することを示す
 */
export const PanelPage = () => {
  const view = useViewState();
  return view ? <Panel view={view} /> : null;
};

export const Panel = ({ view }: { view: ViewState }) => {
  const root = useRef<HTMLDivElement>(null);
  useSnappedText(root);
  useEffect(() => {
    document.documentElement.lang = view.locale;
  }, [view.locale]);
  useQuitKey(() => dispatch({ type: "quit" }));
  const { layout, sidebar, screen } = view;
  // 選択中チャンネルが変わったら、フィードとアクティビティはスクロール位置を引き継がず、先頭から表示する
  const scope = sidebar.selectedChannelId ?? "none";

  return (
    <LocaleProvider locale={view.locale}>
      <div
        className="bg-chrome rounded-panel relative flex h-full overflow-hidden pt-2"
        ref={root}
        style={{ width: layout.panelWidth }}
      >
        <Sidebar
          lastUpdated={view.lastUpdated}
          onAddChannel={(name) => dispatch({ type: "addChannel", name })}
          onAddQuery={(channelId, name) =>
            dispatch({ type: "addQuery", channelId, name })
          }
          onEditChannel={(channelId) =>
            dispatch({ type: "openChannelEditor", channelId })
          }
          onEditQuery={(queryId) =>
            dispatch({ type: "openQueryEditor", queryId })
          }
          onJumpToQuery={(queryId) =>
            dispatch({ type: "jumpToQuery", queryId })
          }
          onMoveChannel={(channelId, target, after) =>
            dispatch({ type: "moveChannel", channelId, target, after })
          }
          onMoveQuery={(queryId, target) =>
            dispatch({ type: "moveQuery", queryId, target })
          }
          onRefresh={() => dispatch({ type: "refreshNow" })}
          onSelectChannel={(channelId) =>
            dispatch({ type: "selectChannel", channelId })
          }
          onToggleGroup={(group) =>
            dispatch({ type: "toggleSidebarGroup", group })
          }
          onToggleSettings={() => dispatch({ type: "toggleSettings" })}
          view={sidebar}
          width={layout.sidebarWidth}
        />
        {/*
        サイドバーと右領域の間の8pxのchrome帯に、両側へ6pxずつはみ出す見えないハンドルを重ねる。
        8pxだけでは狭かった。6pxは、サイドバーの行(端から12px)とカードの中身(端から12px以上)にかからない幅
      */}
        <div className="relative w-2 shrink-0">
          <PaneResizeHandle
            className="absolute -inset-x-1.5 inset-y-0 z-[3]"
            {...paneDrag("sidebarFeed")}
          />
        </div>
        <div className="mr-2 mb-2 flex min-h-0 min-w-0 flex-1 flex-col gap-2">
          {/* 認証エラーなどは、メイン画面でも設定画面でも右領域の上に出す */}
          <StatusBanner
            onRefresh={() => dispatch({ type: "refreshNow" })}
            status={view.status}
          />
          {screen.type === "main" ? (
            <div className="bg-panel rounded-workspace shadow-workspace flex min-h-0 flex-1 flex-col overflow-hidden">
              <ChannelHeader
                activityOpen={screen.activity !== null}
                channel={screen.feed.header.channel}
                onEditChannel={
                  screen.feed.header.channel
                    ? () => {
                        const channelId = screen.feed.header.channel?.id;
                        if (channelId) {
                          dispatch({ type: "openChannelEditor", channelId });
                        }
                      }
                    : undefined
                }
                onToggleActivity={() => dispatch({ type: "toggleActivity" })}
                unreadCount={screen.feed.header.unreadActivityCount}
              />
              <div className="flex min-h-0 flex-1">
                <Feed
                  feed={screen.feed}
                  key={scope}
                  onEditQuery={(queryId) =>
                    dispatch({ type: "openQueryEditor", queryId })
                  }
                  onJumpHandled={() => dispatch({ type: "clearJumpTarget" })}
                  onToggleChecks={(prId) =>
                    dispatch({ type: "toggleChecks", prId })
                  }
                  onToggleQueryCollapsed={(queryId) =>
                    dispatch({ type: "toggleQueryCollapsed", queryId })
                  }
                  width={layout.feedWidth}
                />
                {screen.activity && (
                  <>
                    {/*
                    見た目は1pxの罫線のまま、±8pxの見えないハンドルを重ねる。
                    ±5pxでは等倍のディスプレイで狭すぎた。8pxは、フィードのカード(罫線から12px)と
                    アクティビティの行のホバー(罫線から10px)にかからない幅
                  */}
                    <div className="bg-separator relative w-px shrink-0">
                      <PaneResizeHandle
                        className="absolute inset-y-0 -left-2 z-[3] w-[17px]"
                        {...paneDrag("feedActivity")}
                      />
                    </div>
                    <Activity
                      activity={screen.activity}
                      key={scope}
                      onArchive={() => {
                        if (sidebar.selectedChannelId) {
                          dispatch({
                            type: "archiveTimeline",
                            channelId: sidebar.selectedChannelId,
                          });
                        }
                      }}
                      onArchiveRow={(id) =>
                        dispatch({ type: "archiveTimelineEntry", id })
                      }
                      onSetTab={(tab) =>
                        dispatch({ type: "setActivityTab", tab })
                      }
                      width={layout.activityWidth}
                    />
                  </>
                )}
              </div>
            </div>
          ) : (
            <div className="bg-panel rounded-workspace shadow-workspace flex min-h-0 flex-1 flex-col overflow-hidden">
              <SettingsPane onAction={dispatch} view={screen.settings} />
            </div>
          )}
        </div>
        {/* ウィンドウの左右の端の見えないハンドル。フィードの幅だけを増減する */}
        <PaneResizeHandle
          className="absolute inset-y-0 left-0 z-[5] w-2"
          {...paneDrag("leftEdge")}
        />
        <PaneResizeHandle
          className="absolute inset-y-0 right-0 z-[5] w-2"
          {...paneDrag("rightEdge")}
        />
        <DialogHost dialog={view.dialog} onAction={dispatch} />
      </div>
    </LocaleProvider>
  );
};
