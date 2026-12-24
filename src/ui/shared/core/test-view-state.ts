/**
 * A `ViewState` for tests. It covers the panel's main display (the displayed channel, PRs and issues, the check list, the activity).
 * The values mean the same as the core's `view_state`. A test replaces only the parts it needs with `with`
 */
import type { ActivityView } from "./generated/ActivityView";
import type { FeedView } from "./generated/FeedView";
import type { PullRequestRow } from "./generated/PullRequestRow";
import type { ViewState } from "./generated/ViewState";

const CHANNEL_A = "00000000-0000-4000-8000-00000000000a";
const CHANNEL_B = "00000000-0000-4000-8000-00000000000b";
const QUERY_REVIEW = "00000000-0000-4000-8000-0000000000a1";
const QUERY_MINE = "00000000-0000-4000-8000-0000000000a2";

const pullRequest = (
  overrides: Partial<PullRequestRow> = {}
): PullRequestRow => ({
  id: "PR_1",
  title: "検索結果のページネーションを無限スクロールに置き換える",
  url: "https://github.com/acme/widgets/pull/412",
  repository: "acme/widgets",
  number: 412n,
  updatedAt: "2026-12-09T09:52:00Z",
  isDraft: false,
  ciGlyph: "failure",
  labels: { visible: [{ name: "bug", colorHex: "d73a4a" }], overflow: 1 },
  reviewers: {
    visible: [
      { login: "alice", avatarUrl: null, state: "approved" },
      { login: "bob", avatarUrl: null, state: "requested" },
    ],
    overflow: 2,
  },
  checkSummary: [
    { state: "failure", count: 1 },
    { state: "success", count: 8 },
  ],
  checks: { type: "collapsed" },
  ...overrides,
});

const feed = (): FeedView => ({
  header: {
    scope: {
      type: "channel",
      channel: { id: CHANNEL_A, name: "要確認", symbol: "tray.full" },
    },
    unreadActivityCount: 0,
  },
  body: {
    type: "groups",
    groups: [
      {
        id: QUERY_REVIEW,
        name: "レビュー依頼",
        hostLabel: null,
        searchQuery: "is:open is:pr review-requested:@me",
        url: "https://github.com/pulls?q=is%3Aopen+is%3Apr+review-requested%3A%40me",
        itemCount: 2,
        collapsed: false,
        error: null,
        items: [
          { type: "pullRequest", ...pullRequest() },
          {
            type: "issue",
            id: "I_1",
            title: "起動が遅い",
            url: "https://github.com/acme/widgets/issues/7",
            repository: "acme/widgets",
            number: 7n,
            updatedAt: "2026-12-09T08:00:00Z",
            labels: { visible: [], overflow: 0 },
          },
        ],
      },
      {
        id: QUERY_MINE,
        name: "自分のPR",
        hostLabel: "ghes.example.test",
        searchQuery: "is:open is:pr author:@me",
        url: "https://ghes.example.test/pulls?q=is%3Aopen+is%3Apr+author%3A%40me",
        itemCount: 1,
        collapsed: true,
        error: { type: "search", message: "検索式を解釈できません" },
        items: [],
      },
    ],
  },
  jumpTarget: null,
});

const activity = (): ActivityView => ({
  tab: "unread",
  unreadCount: 2,
  archivedCount: 5,
  canArchive: true,
  groups: [
    {
      key: "today",
      day: { type: "today" },
      entries: [
        {
          id: "E1",
          kind: "ciFailed",
          detail: { type: "failedChecks", count: 2n },
          occurredAt: "2026-12-09T10:00:00Z",
          title: "検索結果のページネーションを無限スクロールに置き換える",
          url: "https://github.com/acme/widgets/pull/412",
          repository: "acme/widgets",
          number: 412n,
          commentExcerpt: null,
          commentAuthor: null,
        },
        {
          id: "E2",
          kind: "newComment",
          detail: { type: "user", login: "carol" },
          occurredAt: "2026-12-09T09:00:00Z",
          title: "起動が遅い",
          url: "https://github.com/acme/widgets/issues/7",
          repository: "acme/widgets",
          number: null,
          commentExcerpt: "再現しました\n手順は以下です",
          commentAuthor: "carol",
        },
      ],
    },
  ],
});

/** A panel with two channels (`要確認` displayed) showing the activity */
export const sampleViewState = (): ViewState => ({
  locale: "ja",
  status: { kind: "ok" },
  lastUpdated: "2026-12-09T10:00:00Z",
  layout: {
    sidebarWidth: 200,
    activityWidth: 390,
    activityVisible: true,
    frame: { type: "floating", feedWidth: 390, panelWidth: 997 },
  },
  sidebar: {
    displayedChannelIds: [CHANNEL_A],
    canAddQuery: true,
    settingsSelected: false,
    groups: [
      {
        group: { type: "channel", channelId: CHANNEL_A },
        channel: { id: CHANNEL_A, name: "要確認", symbol: "tray.full" },
        selected: true,
        collapsed: false,
        itemCount: 2,
        queries: [
          {
            id: QUERY_REVIEW,
            name: "レビュー依頼",
            count: 2,
            hostIssue: null,
          },
          {
            id: QUERY_MINE,
            name: "自分のPR",
            count: 0,
            hostIssue: "network",
          },
        ],
      },
      {
        group: { type: "channel", channelId: CHANNEL_B },
        channel: { id: CHANNEL_B, name: "メンテナンス", symbol: "wrench" },
        selected: false,
        collapsed: true,
        itemCount: 0,
        queries: [],
      },
    ],
  },
  screen: { type: "main", feed: feed(), activity: activity() },
  dialog: null,
});
