import { useRef } from "react";

import { dispatch, useViewState } from "../../shared/core";
import type { PaneHandle, ViewState } from "../../shared/core";
import { useQuitKey } from "../../shared/ui/use-quit-key";
import { useSnappedText } from "../../shared/ui/use-typography";
import { Activity } from "../../widgets/activity/activity";
import { Feed } from "../../widgets/feed/feed";
import { PaneResizeHandle } from "../../widgets/pane-resize/pane-resize-handle";
import { SettingsPane } from "../../widgets/settings/settings-pane";
import { Sidebar } from "../../widgets/sidebar/sidebar";
import { DialogHost } from "./dialog-host";

/** ペインの境界のハンドルが、コアに渡す2つの操作 */
const paneDrag = (handle: PaneHandle) => ({
  name: handle,
  onDrag: (dx: number) => dispatch({ type: "dragPane", handle, dx }),
  onEnd: () => dispatch({ type: "endPaneDrag" }),
});

/**
 * パネル。サイドバーと、選択中チャンネルのカード（フィードとアクティビティ）を、ペイン幅どおりに並べる。
 * 描画はコアの `ViewState` のとおりで、操作はすべて `dispatch` でコアに渡す。
 * 設定画面とダイアログは、1つの操作ごとに `Action` を作るため、ウィジェットが `Action` を作り、ここでは `dispatch` を渡す
 */
export const PanelPage = () => {
  const view = useViewState();
  return view ? <Panel view={view} /> : null;
};

export const Panel = ({ view }: { view: ViewState }) => {
  const root = useRef<HTMLDivElement>(null);
  useSnappedText(root);
  useQuitKey(() => dispatch({ type: "quit" }));
  const { layout, sidebar, screen } = view;
  // 選択中チャンネルが変わったら、フィードとアクティビティはスクロール位置を引き継がず、先頭から表示する
  const scope = sidebar.selectedChannelId ?? "none";

  return (
    <div
      className="bg-chrome rounded-panel relative flex h-full overflow-hidden pt-2"
      ref={root}
      style={{ width: layout.panelWidth }}
    >
      <Sidebar
        onAddChannel={() => dispatch({ type: "addChannel" })}
        onAddQuery={(channelId) => dispatch({ type: "addQuery", channelId })}
        onEditChannel={(channelId) =>
          dispatch({ type: "openChannelEditor", channelId })
        }
        onEditQuery={(queryId) =>
          dispatch({ type: "openQueryEditor", queryId })
        }
        onJumpToQuery={(queryId) => dispatch({ type: "jumpToQuery", queryId })}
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
        status={view.status}
        view={sidebar}
        width={layout.sidebarWidth}
      />
      {/* サイドバーとカードの間の、chrome色の帯そのものがハンドルの面。色の差が境目を示すので、見える線は置かない */}
      <PaneResizeHandle className="w-2 shrink-0" {...paneDrag("sidebarFeed")} />
      <div className="bg-panel rounded-surface mr-2 mb-2 flex min-w-0 flex-1">
        {screen.type === "main" ? (
          <>
            <Feed
              feed={screen.feed}
              key={scope}
              onJumpHandled={() => dispatch({ type: "clearJumpTarget" })}
              onJumpToFirstFailure={(queryId) =>
                dispatch({ type: "jumpToFirstFailure", queryId })
              }
              onToggleActivity={() => dispatch({ type: "toggleActivity" })}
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
                {/* 見た目は1pxの罫線のまま、±5pxの見えないハンドルを重ねる（レイアウトの幅は増やさない） */}
                <div className="bg-separator relative w-px shrink-0">
                  <PaneResizeHandle
                    className="absolute inset-y-0 -left-[5px] z-[3] w-[11px]"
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
                  onSetTab={(tab) => dispatch({ type: "setActivityTab", tab })}
                  onToggleActivity={() => dispatch({ type: "toggleActivity" })}
                  width={layout.activityWidth}
                />
              </>
            )}
          </>
        ) : (
          <SettingsPane onAction={dispatch} view={screen.settings} />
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
  );
};
