import { useEffect, useRef } from "react";

import { dispatch, useViewState } from "../../shared/core";
import type { PaneHandle, ViewState } from "../../shared/core";
import { LocaleProvider } from "../../shared/i18n";
import { cx } from "../../shared/ui/cx";
import { ESCAPE_LAYER, useEscape } from "../../shared/ui/use-escape";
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

/** The two actions that the pane boundary handles pass to the core */
const paneDrag = (handle: PaneHandle) => ({
  name: handle,
  onDrag: (dx: number) => dispatch({ type: "dragPane", handle, dx }),
  onEnd: () => dispatch({ type: "endPaneDrag" }),
});

/** ⌘Q quits. Esc goes to the core only when no dialog, field or settings screen takes it, and the core decides whether it hides the panel */
const usePanelKeys = () => {
  useQuitKey(() => dispatch({ type: "quit" }));
  useEscape(() => dispatch({ type: "dismiss" }), ESCAPE_LAYER.app);
};

/**
 * The panel. Lays out a full-height sidebar and a workspace area on the right (the app-wide status banner at the top plus
 * the workspace card for the selected channel).
 * The channel header spans the feed and the activity, and shows that the activity belongs to this channel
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
  usePanelKeys();
  const { layout, sidebar, screen } = view;
  // When the selected channel changes, the feed and the activity do not keep their scroll position and show from the top
  const scope = sidebar.selectedChannelId ?? "none";
  const { frame } = layout;

  return (
    <LocaleProvider locale={view.locale}>
      <div
        className={cx(
          "bg-chrome relative flex h-full overflow-hidden",
          frame.type === "floating"
            ? "rounded-panel pt-2"
            : "pt-titlebar w-full"
        )}
        ref={root}
        style={
          frame.type === "floating" ? { width: frame.panelWidth } : undefined
        }
      >
        {/* The title bar is transparent over the chrome color, so this band is what the user drags the window by */}
        {frame.type === "standard" && (
          <div
            className="h-titlebar absolute inset-x-0 top-0 z-[4]"
            data-tauri-drag-region
          />
        )}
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
        Overlays an invisible handle that extends 6px to each side over the 8px chrome strip between the sidebar and the right area.
        8px alone was too narrow. 6px is a width that does not reach the sidebar rows (12px from the edge) or the card content (12px or more from the edge)
      */}
        <div className="relative w-2 shrink-0">
          <PaneResizeHandle
            className="absolute -inset-x-1.5 inset-y-0 z-[3]"
            {...paneDrag("sidebarFeed")}
          />
        </div>
        <div className="mr-2 mb-2 flex min-h-0 min-w-0 flex-1 flex-col gap-2">
          {/* Auth errors and similar show above the right area, on both the main screen and the settings screen */}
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
                  width={
                    frame.type === "floating" ? frame.feedWidth : undefined
                  }
                />
                {screen.activity && (
                  <>
                    {/*
                    Overlays an invisible ±8px handle while the line itself stays a 1px rule.
                    ±5px was too narrow on a 1x display. 8px is a width that does not reach the feed card (12px from the rule) or
                    the activity row hover (10px from the rule)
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
        {frame.type === "floating" && (
          <>
            <PaneResizeHandle
              className="absolute inset-y-0 left-0 z-[5] w-2"
              {...paneDrag("leftEdge")}
            />
            <PaneResizeHandle
              className="absolute inset-y-0 right-0 z-[5] w-2"
              {...paneDrag("rightEdge")}
            />
          </>
        )}
        <DialogHost dialog={view.dialog} onAction={dispatch} />
      </div>
    </LocaleProvider>
  );
};
