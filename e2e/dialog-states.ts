/**
 * The list of states for checking how dialogs and the settings screen render. The real core builds each state by applying actions to a fixture.
 * The baseline image comparison (`baseline.spec.ts`) uses the same list
 */
import type { Action } from "../src/ui/shared/core/generated/Action.ts";

export const FIXTURE = "e2e/fixtures/demo-fixture.json";
/** The UNIX time (ms) that matches the fixture's `demoNow` (818478000 seconds from the Swift reference date) */
export const NOW_MS = (818_478_000 + 978_307_200) * 1000;

export const CHANNEL_REVIEW = "00000000-0000-4000-8000-000000000101";
export const CHANNEL_MAINTENANCE = "00000000-0000-4000-8000-000000000102";
const CHANNEL_MUTED = "00000000-0000-4000-8000-000000000103";
export const QUERY_REVIEW = "00000000-0000-4000-8000-000000000201";
export const QUERY_DEPENDABOT = "00000000-0000-4000-8000-000000000204";
const QUERY_GHES = "00000000-0000-4000-8000-000000000205";
export const HOST_GHES = "00000000-0000-4000-8000-000000000301";

export interface DialogState {
  name: string;
  actions: Action[];
  /** Fixture override */
  patch?: Record<string, unknown>;
  /** Text that must be rendered */
  text: string;
}

const IMPORT_TEXT = (hostLine: string) =>
  `version: 1
channels:
  - name: 取り込み
    symbol: star
    queries:
      - name: GHESのレビュー
        query: is:open is:pr
${hostLine}      - name: 既定ホスト
        query: is:open
`;

const record = (code: string, alt: boolean): Action => ({
  type: "recordShortcutKey",
  code,
  modifiers: { meta: true, shift: false, alt, ctrl: false },
});

const removeChannel = (channelId: string, destination: string): Action[] => [
  { type: "openChannelEditor", channelId },
  { type: "beginChannelDelete" },
  { type: "chooseDeleteDestination", channelId: destination },
  { type: "deleteChannel" },
];

const edit = (change: Extract<Action, { type: "editQuery" }>["edit"]) =>
  ({ type: "editQuery", edit: change }) satisfies Action;

const SETTINGS: Action = { type: "openSettings" };

export const DIALOG_STATES: DialogState[] = [
  // Query editor
  {
    name: "query-form",
    actions: [{ type: "openQueryEditor", queryId: QUERY_REVIEW }],
    text: "クエリ設定",
  },
  {
    name: "query-form-filled",
    actions: [
      { type: "openQueryEditor", queryId: QUERY_REVIEW },
      edit({ type: "kind", kind: "issue" }),
      edit({ type: "involvement", involvement: null }),
      edit({ type: "includeLabels", text: "bug, need_review" }),
      edit({ type: "excludeLabels", text: "wip" }),
      edit({ type: "repo", repo: "acme/widgets" }),
    ],
    text: "クエリ設定",
  },
  {
    name: "query-ghes",
    actions: [{ type: "openQueryEditor", queryId: QUERY_GHES }],
    text: "ghes.example.test",
  },
  {
    name: "query-raw",
    actions: [{ type: "openQueryEditor", queryId: QUERY_DEPENDABOT }],
    text: "フォームで編集",
  },
  {
    name: "query-raw-hint",
    actions: [
      { type: "openQueryEditor", queryId: QUERY_REVIEW },
      edit({ type: "mode", mode: "raw" }),
      edit({ type: "searchQuery", text: "is:open is:pr author:app/x" }),
      edit({ type: "mode", mode: "form" }),
    ],
    text: "この検索式はフォームで表現できないため",
  },
  {
    name: "query-one-host",
    actions: [
      { type: "removeHost", hostId: HOST_GHES },
      { type: "openQueryEditor", queryId: QUERY_REVIEW },
    ],
    text: "クエリ設定",
  },
  // Channel editor
  {
    name: "channel",
    actions: [{ type: "openChannelEditor", channelId: CHANNEL_REVIEW }],
    text: "チャンネル設定",
  },
  {
    name: "channel-menu-bar-off",
    actions: [{ type: "openChannelEditor", channelId: CHANNEL_MUTED }],
    text: "チャンネル設定",
  },
  {
    name: "channel-new",
    actions: [{ type: "addChannel", name: "新しいチャンネル" }],
    text: "新しいチャンネル",
  },
  {
    name: "channel-delete-choose",
    actions: [
      { type: "openChannelEditor", channelId: CHANNEL_REVIEW },
      { type: "beginChannelDelete" },
    ],
    text: "移動して削除",
  },
  {
    name: "channel-delete-chosen",
    actions: [
      { type: "openChannelEditor", channelId: CHANNEL_REVIEW },
      { type: "beginChannelDelete" },
      { type: "chooseDeleteDestination", channelId: CHANNEL_MAINTENANCE },
    ],
    text: "メンテナンス",
  },
  {
    name: "channel-delete-blocked",
    actions: [
      ...removeChannel(CHANNEL_MUTED, CHANNEL_REVIEW),
      ...removeChannel(CHANNEL_MAINTENANCE, CHANNEL_REVIEW),
      { type: "openChannelEditor", channelId: CHANNEL_REVIEW },
    ],
    // This fixture has the old format, so loading it fills in the no-notification setting. Keep that from happening
    patch: { "channels.v1.mutedSeeded": true },
    text: "チャンネル設定",
  },
  // Confirmations and notices
  {
    name: "import-confirm",
    actions: [
      SETTINGS,
      {
        type: "settingsFileRead",
        text: IMPORT_TEXT("        host: new.example.test\n"),
      },
    ],
    text: "次のホストが追加されます: new.example.test",
  },
  {
    name: "import-confirm-no-hosts",
    actions: [SETTINGS, { type: "settingsFileRead", text: IMPORT_TEXT("") }],
    text: "設定を置き換えますか?",
  },
  {
    name: "notice-read-failed",
    actions: [
      SETTINGS,
      {
        type: "settingsFileFailed",
        failure: "read",
        message: "ファイルを開けません",
      },
    ],
    text: "ファイルを開けません",
  },
  {
    name: "notice-write-failed",
    actions: [
      SETTINGS,
      {
        type: "settingsFileFailed",
        failure: "write",
        message: "権限がありません",
      },
    ],
    text: "ファイルを保存できませんでした",
  },
  {
    name: "notice-export-failed",
    actions: [
      SETTINGS,
      { type: "removeHost", hostId: HOST_GHES },
      { type: "exportSettings" },
    ],
    text: "設定を書き出せません",
  },
  // Settings screen
  { name: "settings", actions: [SETTINGS], text: "パネルの表示 / 非表示" },
  {
    name: "settings-launch-at-login",
    actions: [SETTINGS, { type: "syncLaunchAtLogin", enabled: true }],
    text: "ログイン時に自動起動",
  },
  {
    name: "settings-shortcut",
    actions: [
      SETTINGS,
      { type: "startRecordingShortcut" },
      record("KeyP", true),
    ],
    text: "⌥⌘P",
  },
  {
    name: "settings-recording",
    actions: [SETTINGS, { type: "startRecordingShortcut" }],
    text: "キーを入力…",
  },
  {
    name: "settings-add-host",
    actions: [SETTINGS, { type: "startAddingHost" }],
    text: "キャンセル",
  },
  {
    name: "settings-add-host-typed",
    actions: [
      SETTINGS,
      { type: "startAddingHost" },
      { type: "editNewHostname", text: "https://Ghes.Corp.test/x" },
    ],
    text: "キャンセル",
  },
  {
    name: "settings-add-host-invalid",
    actions: [
      SETTINGS,
      { type: "startAddingHost" },
      { type: "editNewHostname", text: "bad host" },
    ],
    text: "キャンセル",
  },
  {
    name: "settings-yaml-edited",
    actions: [SETTINGS, { type: "editSettingsYaml", text: IMPORT_TEXT("") }],
    text: "設定ファイル (YAML)",
  },
  {
    name: "settings-yaml-invalid",
    actions: [
      SETTINGS,
      { type: "editSettingsYaml", text: "version: 2\nchannels: []\n" },
      { type: "applySettingsYaml" },
    ],
    text: "version 2 には対応していません",
  },
  {
    name: "settings-yaml-unavailable",
    actions: [SETTINGS, { type: "removeHost", hostId: HOST_GHES }],
    text: "現在の設定をYAMLにできません",
  },
  {
    name: "settings-odd-interval",
    actions: [SETTINGS],
    patch: {
      "hosts.v1": [
        {
          id: "9DA9DE28-0001-4000-8000-000000000001",
          hostname: "github.com",
          pollInterval: 30,
          includeInBadge: true,
          notifyOnNewNotification: true,
        },
        {
          id: HOST_GHES,
          hostname: "ghes.example.test",
          pollInterval: 120,
          includeInBadge: false,
          notifyOnNewNotification: true,
        },
      ],
    },
    text: "2分",
  },
];
