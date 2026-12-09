// Data model and the view logic of Core/Sources/Core (AppState, Channels, Queries, Timeline), ported.
// Input is the fixture shape: decoded JSON of what Patrol keeps in UserDefaults. Dates are Foundation
// reference dates (seconds since 2001-01-01), exactly as JSONEncoder writes them.
(function (root) {
  "use strict";

  const REFERENCE_EPOCH_MS = 978307200000;
  const DEFAULT_CHANNEL_ID = "5C7A11E1-0000-4000-8000-000000000001";
  const MUTED_CHANNEL_ID = "5C7A11E1-0000-4000-8000-000000000002";
  const DOT_COM_HOST_ID = "9DA9DE28-0001-4000-8000-000000000001";
  const toMs = (referenceSeconds) => REFERENCE_EPOCH_MS + referenceSeconds * 1000;

  /** Same checks as UserDefaults.standard.double(...) > 0 ? rounded : default. */
  const storedWidth = (v, dflt) => (typeof v === "number" && v > 0 ? Math.round(v) : dflt);

  const Metrics = {
    contentHeight: 600, barHeight: 38, maxPanelWidth: 1680, cardInset: 8,
    sidebarDefaultWidth: 200, sidebarWidthRange: [160, 400],
    feedDefaultWidth: 390, feedMinWidth: 300,
    activityDefaultWidth: 390, activityWidthRange: [260, 700],
  };

  /** PanelView.initialActivityVisible / initialActivityWidth / initialFeedWidth (legacy migrations included). */
  function initialLayout(d) {
    const sidebar = storedWidth(d.sidebarWidth, Metrics.sidebarDefaultWidth);
    let activityVisible;
    if (typeof d.rightPaneVisible === "boolean") activityVisible = d.rightPaneVisible;
    else activityVisible = (d.notificationsPaneVisible ?? true) || !!d.timelinePaneVisible;
    const activity = d.rightPaneWidth > 0
      ? Math.round(d.rightPaneWidth)
      : storedWidth(d.notificationColumnWidth, Metrics.activityDefaultWidth);
    let feed;
    if (d.workColumnWidth > 0) feed = Math.round(d.workColumnWidth);
    else if (!(d.popoverWidth > 0)) feed = Metrics.feedDefaultWidth;
    else {
      const notificationVisible = d.notificationsPaneVisible ?? true;
      const notification = notificationVisible ? storedWidth(d.notificationColumnWidth, Metrics.activityDefaultWidth) + 1 : 0;
      feed = Math.max(Metrics.feedMinWidth, Math.round(d.popoverWidth - sidebar - 1 - notification - 1 - 40));
    }
    return { sidebar, feed, activity, activityVisible };
  }

  function createStore(fixture) {
    const d = fixture.defaults ?? {};
    const channels = fixture["channels.v1"] ?? [];
    const configs = (fixture["sections.v1"] ?? []).map((q) => ({
      id: q.id, name: q.name, searchQuery: q.query, hostID: q.hostID ?? null,
      channelID: q.channelID ?? MUTED_CHANNEL_ID,
    }));
    const snapshot = fixture["snapshot.v1"] ?? { queries: [], hostIssues: [] };
    // TimelineStore.load drops the retired notification kind and rows without a query.
    const timeline = (fixture["timeline.v1"] ?? [])
      .filter((e) => e.kind !== "notification" && e.queryID)
      .map((e) => ({ ...e, occurredAtMs: toMs(e.occurredAt) }));
    const layout = initialLayout(d);
    const now = typeof fixture.demoNow === "number" ? toMs(fixture.demoNow) : null;

    const state = {
      channels, configs, snapshot, timeline,
      status: fixture.status ?? "ok", // not persisted by Patrol; the demo fixture can set e.g. "rateLimited"
      selectedChannelID: d.selectedChannelID ?? null,
      collapsedQueries: new Set(d.collapsedSections ?? []),
      collapsedChannels: new Set(d.collapsedSidebarChannels ?? []),
      sidebarW: layout.sidebar, feedW: layout.feed, activityW: layout.activity, activityVisible: layout.activityVisible,
      expandedChecks: new Set(),
      tab: "unread",
      fixedNow: now,
    };

    const api = {
      state,
      now: () => state.fixedNow ?? Date.now(),
      effectiveSelectedChannelID() {
        if (state.selectedChannelID && channels.some((c) => c.id === state.selectedChannelID)) return state.selectedChannelID;
        return channels[0]?.id ?? DEFAULT_CHANNEL_ID;
      },
      setSelectedChannel(id) {
        state.selectedChannelID = channels.some((c) => c.id === id) ? id : channels[0]?.id ?? null;
      },
      queryConfigs: (channelID) => configs.filter((c) => c.channelID === channelID),
      querySnapshot: (id) => snapshot.queries.find((q) => q.id === id),
      items: (id) => api.querySnapshot(id)?.items ?? [],
      /** Sidebar grouping: one group per channel, then queries whose channel is gone. */
      channelGroups() {
        const groups = channels.map((channel) => ({ channel, configs: configs.filter((c) => c.channelID === channel.id) }));
        const known = new Set(channels.map((c) => c.id));
        const dangling = configs.filter((c) => !known.has(c.channelID));
        if (dangling.length) groups.push({ channel: null, configs: dangling });
        return groups;
      },
      hostIssueMessage(config) {
        const hostID = config.hostID ?? DOT_COM_HOST_ID;
        return (snapshot.hostIssues ?? []).find((h) => h.hostID === hostID)?.message ?? null;
      },
      isHostIssue(config) {
        const hostID = config.hostID ?? DOT_COM_HOST_ID;
        return (snapshot.hostIssues ?? []).some((h) => h.hostID === hostID);
      },
      /** PanelView.channelSummary: query count and unique items across them. */
      channelSummary() {
        const queries = api.queryConfigs(api.effectiveSelectedChannelID());
        const ids = new Set(queries.flatMap((q) => api.items(q.id)).map((i) => i.value.id));
        return { queries: queries.length, items: ids.size };
      },
      /** AppState.timelineEntries: scope by the query's current channel, fold the same detection made by several queries. */
      timelineEntries(archived) {
        const channelID = api.effectiveSelectedChannelID();
        const channelByQuery = new Map(configs.map((c) => [c.id, c.channelID]));
        const nameByQuery = new Map(configs.map((c) => [c.id, c.name]));
        const seen = new Set();
        const out = [];
        for (const e of timeline) {
          if (channelByQuery.get(e.queryID) !== channelID) continue;
          if (Boolean(e.archivedAt) !== archived) continue;
          if (!nameByQuery.has(e.queryID)) continue;
          const key = [e.occurredAt, e.kind, e.repository, e.number ?? "", e.commentAuthor ?? "", e.commentExcerpt ?? ""].join("\u0000");
          if (seen.has(key)) continue;
          seen.add(key);
          out.push(e);
        }
        return out;
      },
      /** AppState.badgeSegments: menu bar channels, each with its distinct item count. */
      badgeSegments() {
        return channels.filter((c) => c.showsInMenuBar).map((channel) => {
          const ids = new Set(api.queryConfigs(channel.id).flatMap((q) => api.items(q.id)).map((i) => i.value.id));
          return { channelID: channel.id, symbolName: channel.symbolName, count: ids.size };
        });
      },
      /** AppState.hasCIFailure: a failing PR in a query of a channel with CI notifications on. */
      hasCIFailure() {
        const ciChannels = new Set(channels.filter((c) => c.notifyOnCIChange).map((c) => c.id));
        const watched = new Set(configs.filter((c) => ciChannels.has(c.channelID)).map((c) => c.id));
        return snapshot.queries.some((q) => watched.has(q.id)
          && q.items.some((i) => i.type === "pullRequest" && api.isCIFailing(i.value)));
      },
      isCIFailing: (pr) => pr.ciState === "FAILURE" || pr.ciState === "ERROR",
    };
    return api;
  }

  root.PatrolModel = { createStore, Metrics, toMs };
})(window);
