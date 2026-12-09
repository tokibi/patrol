/**
 * テスト用の `ViewState`。パネルの主な表示（選択中のチャンネル、PRとissue、check一覧、アクティビティ）を一通り含む。
 * 値の意味はコアの `view_state` と同じ。テストは、必要な部分だけを `with` で差し替える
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
    channel: { id: CHANNEL_A, name: "要確認", symbol: "tray.full" },
    queryCount: 2,
    itemCount: 3,
    showsActivityToggle: false,
  },
  body: {
    type: "groups",
    groups: [
      {
        id: QUERY_REVIEW,
        name: "レビュー依頼",
        hostLabel: null,
        searchQuery: "is:open is:pr review-requested:@me",
        itemCount: 2,
        failureCount: 1,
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
        itemCount: 1,
        failureCount: 0,
        collapsed: true,
        error: { message: "検索式を解釈できません", cause: "query" },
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

/** 2チャンネル（要確認が選択中）、アクティビティ表示中のパネル */
export const sampleViewState = (): ViewState => ({
  status: { kind: "ok" },
  lastUpdated: "2026-12-09T10:00:00Z",
  layout: {
    sidebarWidth: 200,
    feedWidth: 390,
    activityWidth: 390,
    activityVisible: true,
    panelWidth: 997,
  },
  sidebar: {
    selectedChannelId: CHANNEL_A,
    canAddQuery: true,
    settingsSelected: false,
    groups: [
      {
        group: { type: "channel", channelId: CHANNEL_A },
        channel: { id: CHANNEL_A, name: "要確認", symbol: "tray.full" },
        selected: true,
        collapsed: false,
        itemCount: 2,
        hasFailure: true,
        queries: [
          {
            id: QUERY_REVIEW,
            name: "レビュー依頼",
            count: 2,
            hasFailure: true,
            hostIssueMessage: null,
          },
          {
            id: QUERY_MINE,
            name: "自分のPR",
            count: 0,
            hasFailure: false,
            hostIssueMessage: "接続エラー",
          },
        ],
      },
      {
        group: { type: "channel", channelId: CHANNEL_B },
        channel: { id: CHANNEL_B, name: "メンテナンス", symbol: "wrench" },
        selected: false,
        collapsed: true,
        itemCount: 0,
        hasFailure: false,
        queries: [],
      },
    ],
  },
  screen: { type: "main", feed: feed(), activity: activity() },
  dialog: null,
});
