import { beforeEach, describe, expect, it, vi } from "vitest";

import { dispatch, subscribeViewState } from "./bridge";
import type { ViewState } from "./generated/ViewState";
import type { ViewStateUpdate } from "./generated/ViewStateUpdate";

const tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
  label: "standard",
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));
vi.mock("@tauri-apps/api/webviewWindow", () => ({
  getCurrentWebviewWindow: () => ({ label: tauri.label }),
}));

type Handler = (event: { payload: ViewStateUpdate }) => void;

const view = (name: string): ViewState => ({
  locale: "ja",
  dialog: null,
  lastUpdated: null,
  layout: {
    activityVisible: true,
    activityWidth: 390,
    frame: { type: "floating", feedWidth: 390, panelWidth: 1000 },
    sidebarWidth: 200,
  },
  screen: {
    activity: null,
    feed: {
      body: { reason: "noQueries", type: "empty" },
      header: {
        scope: { type: "none" },
        unreadActivityCount: 0,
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
        itemCount: 0,
        queries: [],
        selected: true,
      },
    ],
    displayedChannelIds: [name],
    settingsSelected: false,
  },
  status: { kind: "ok" },
});

/** An update that the shell sends with a version number */
const update = (revision: number, name: string): ViewStateUpdate => ({
  revision,
  view: view(name),
});

/** Lets the test drive the `listen` subscription by hand. `unlisten` is used to check how many times the subscription was cancelled */
const fakeEvents = () => {
  const unlisten = vi.fn();
  const handlers: Handler[] = [];
  tauri.listen.mockImplementation((_name: string, handler: Handler) => {
    handlers.push(handler);
    return Promise.resolve(unlisten);
  });
  const emit = (payload: ViewStateUpdate) => {
    for (const handler of handlers) {
      handler({ payload });
    }
  };
  return { emit, unlisten };
};

/** Waits until the subscription is set up and the initial state is loaded */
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
    tauri.invoke.mockResolvedValue(update(1, "default"));
    const seen: (string | undefined)[] = [];
    subscribeViewState((s) => seen.push(s.sidebar.groups[0]?.channel?.name));
    await vi.waitFor(() => expect(seen).toEqual(["default"]));
    events.emit(update(2, "review"));
    expect(seen).toEqual(["default", "review"]);
    // Only the events the shell sends to this window's label reach it
    expect(tauri.listen).toHaveBeenCalledWith("state", expect.any(Function), {
      target: "standard",
    });
    expect(tauri.invoke).toHaveBeenCalledWith("view_state");
  });

  it("drops an initial response that is older than an event it already saw", async () => {
    const events = fakeEvents();
    const initial = Promise.withResolvers<ViewStateUpdate>();
    tauri.invoke.mockReturnValue(initial.promise);
    const seen: (string | undefined)[] = [];
    subscribeViewState((s) => seen.push(s.sidebar.groups[0]?.channel?.name));
    await ready();
    events.emit(update(2, "review"));
    initial.resolve(update(1, "default"));
    await initial.promise;
    expect(seen).toEqual(["review"]);
  });

  it("keeps an initial response that is newer than an event it already saw", async () => {
    const events = fakeEvents();
    const initial = Promise.withResolvers<ViewStateUpdate>();
    tauri.invoke.mockReturnValue(initial.promise);
    const seen: (string | undefined)[] = [];
    subscribeViewState((s) => seen.push(s.sidebar.groups[0]?.channel?.name));
    await ready();
    events.emit(update(2, "review"));
    initial.resolve(update(3, "latest"));
    await vi.waitFor(() => expect(seen).toEqual(["review", "latest"]));
  });

  it("drops an event that arrives after a newer one", async () => {
    const events = fakeEvents();
    tauri.invoke.mockResolvedValue(update(1, "default"));
    const seen: (string | undefined)[] = [];
    subscribeViewState((s) => seen.push(s.sidebar.groups[0]?.channel?.name));
    await vi.waitFor(() => expect(seen).toEqual(["default"]));
    // Two updates sent by different threads arrive in reverse order
    events.emit(update(3, "newest"));
    events.emit(update(2, "older"));
    expect(seen).toEqual(["default", "newest"]);
  });

  it("drops a repeated revision", async () => {
    const events = fakeEvents();
    tauri.invoke.mockResolvedValue(update(1, "default"));
    const seen: (string | undefined)[] = [];
    subscribeViewState((s) => seen.push(s.sidebar.groups[0]?.channel?.name));
    await vi.waitFor(() => expect(seen).toEqual(["default"]));
    events.emit(update(2, "review"));
    events.emit(update(2, "review"));
    expect(seen).toEqual(["default", "review"]);
  });

  it("stops delivering and unlistens after unsubscribe", async () => {
    const events = fakeEvents();
    tauri.invoke.mockResolvedValue(update(1, "default"));
    const seen: (string | undefined)[] = [];
    const unsubscribe = subscribeViewState((s) =>
      seen.push(s.sidebar.groups[0]?.channel?.name)
    );
    await vi.waitFor(() => expect(seen).toEqual(["default"]));
    unsubscribe();
    events.emit(update(2, "review"));
    expect(seen).toEqual(["default"]);
    expect(events.unlisten).toHaveBeenCalledTimes(1);
  });

  it("unlistens even when unsubscribed before the listener is ready", async () => {
    const events = fakeEvents();
    tauri.invoke.mockResolvedValue(update(1, "default"));
    subscribeViewState(() => {})();
    await vi.waitFor(() => expect(events.unlisten).toHaveBeenCalledTimes(1));
  });
});
