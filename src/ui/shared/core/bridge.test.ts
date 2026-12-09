import { beforeEach, describe, expect, it, vi } from "vitest";

import { dispatch, subscribeViewState } from "./bridge";
import type { ViewState } from "./generated/ViewState";

const tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

type Handler = (event: { payload: ViewState }) => void;

const view = (name: string): ViewState => ({
  dialog: null,
  lastUpdated: null,
  layout: {
    activityVisible: true,
    activityWidth: 390,
    feedWidth: 390,
    panelWidth: 1000,
    sidebarWidth: 200,
  },
  screen: {
    activity: null,
    feed: {
      body: { reason: "noQueries", type: "empty" },
      header: {
        channel: null,
        itemCount: 0,
        queryCount: 0,
        showsActivityToggle: false,
      },
      jumpTarget: null,
    },
    type: "main",
  },
  sidebar: {
    canAddQuery: false,
    groups: [
      {
        channel: { id: name, name, symbol: "tray.full" },
        collapsed: false,
        group: { channelId: name, type: "channel" },
        hasFailure: false,
        itemCount: 0,
        queries: [],
        selected: true,
      },
    ],
    selectedChannelId: name,
    settingsSelected: false,
  },
  status: { kind: "ok" },
});

/** listen の購読を手元で操作できるようにする。unlisten は購読を解除した回数の確認に使う */
const fakeEvents = () => {
  const unlisten = vi.fn();
  const handlers: Handler[] = [];
  tauri.listen.mockImplementation((_name: string, handler: Handler) => {
    handlers.push(handler);
    return Promise.resolve(unlisten);
  });
  const emit = (payload: ViewState) => {
    for (const handler of handlers) {
      handler({ payload });
    }
  };
  return { emit, unlisten };
};

/** 購読の確立と初期状態の読み込みが終わるまで待つ */
const ready = () => vi.waitFor(() => expect(tauri.invoke).toHaveBeenCalled());

describe("dispatch", () => {
  beforeEach(() => vi.resetAllMocks());

  it("passes the action to the dispatch command", async () => {
    tauri.invoke.mockResolvedValue(undefined);
    await dispatch({ type: "selectChannel", channelId: "review" });
    expect(tauri.invoke).toHaveBeenCalledWith("dispatch", {
      action: { type: "selectChannel", channelId: "review" },
    });
  });
});

describe("subscribeViewState", () => {
  beforeEach(() => vi.resetAllMocks());

  it("delivers the initial view state, then each state event", async () => {
    const events = fakeEvents();
    tauri.invoke.mockResolvedValue(view("default"));
    const seen: (string | undefined)[] = [];
    subscribeViewState((s) => seen.push(s.sidebar.groups[0]?.channel?.name));
    await vi.waitFor(() => expect(seen).toEqual(["default"]));
    events.emit(view("review"));
    expect(seen).toEqual(["default", "review"]);
    expect(tauri.listen).toHaveBeenCalledWith("state", expect.any(Function));
    expect(tauri.invoke).toHaveBeenCalledWith("view_state");
  });

  it("drops a stale initial response that arrives after an event", async () => {
    const events = fakeEvents();
    const initial = Promise.withResolvers<ViewState>();
    tauri.invoke.mockReturnValue(initial.promise);
    const seen: (string | undefined)[] = [];
    subscribeViewState((s) => seen.push(s.sidebar.groups[0]?.channel?.name));
    await ready();
    events.emit(view("review"));
    initial.resolve(view("default"));
    await initial.promise;
    expect(seen).toEqual(["review"]);
  });

  it("stops delivering and unlistens after unsubscribe", async () => {
    const events = fakeEvents();
    tauri.invoke.mockResolvedValue(view("default"));
    const seen: (string | undefined)[] = [];
    const unsubscribe = subscribeViewState((s) =>
      seen.push(s.sidebar.groups[0]?.channel?.name)
    );
    await vi.waitFor(() => expect(seen).toEqual(["default"]));
    unsubscribe();
    events.emit(view("review"));
    expect(seen).toEqual(["default"]);
    expect(events.unlisten).toHaveBeenCalledTimes(1);
  });

  it("unlistens even when unsubscribed before the listener is ready", async () => {
    const events = fakeEvents();
    tauri.invoke.mockResolvedValue(view("default"));
    subscribeViewState(() => {})();
    await vi.waitFor(() => expect(events.unlisten).toHaveBeenCalledTimes(1));
  });
});
