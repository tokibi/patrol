/**
 * パネルと、そのウィジェットの状態の一覧。状態は、実際のコアが、フィクスチャに操作を適用して作る。
 * Storybookが、この一覧の全部をストーリーの入力にする(`.storybook/core-states.ts`)。
 * ダイアログと設定画面の状態は、e2eの描画の確認と共有する(`dialog-states.ts`)
 */
import type { Action } from "../src/ui/shared/core/generated/Action.ts";
import {
  CHANNEL_MAINTENANCE,
  DIALOG_STATES,
  QUERY_REVIEW,
} from "./dialog-states.ts";

export { FIXTURE, NOW_MS } from "./dialog-states.ts";

/** コアに作らせる状態の指定 */
interface StateSpec {
  /** 状態の名前。ストーリーが、この名前で状態を取り出す */
  name: string;
  /** フィクスチャを読み込んだ後に、順に適用する操作 */
  actions: Action[];
  /** フィクスチャの差し替え(最上位のキーごと) */
  patch?: Record<string, unknown>;
}

const CHANNEL_REVIEW = "00000000-0000-4000-8000-000000000101";
const CHANNEL_MUTED = "00000000-0000-4000-8000-000000000103";
const QUERY_MINE = "00000000-0000-4000-8000-000000000202";

/** 通知なしのチャンネルを補う処理が働かないようにする(旧形式のフィクスチャを読むと補われる) */
const NO_SEED = { "channels.v1.mutedSeeded": true };

const checks = (...prIds: string[]): Action[] =>
  prIds.map((prId) => ({ type: "toggleChecks", prId }));

/** 取得が失敗した状態。状況カードが出る */
const failure = (failureValue: Record<string, unknown>) => ({
  tickFailure: failureValue,
});

const PANEL_STATES: StateSpec[] = [
  // 既定。サイドバー、フィード、アクティビティが並ぶ
  { name: "panel", actions: [] },
  {
    name: "panel-checks-expanded",
    actions: checks("PR_demo_1", "PR_demo_3"),
  },
  {
    name: "panel-query-collapsed",
    actions: [{ type: "toggleQueryCollapsed", queryId: QUERY_REVIEW }],
  },
  {
    name: "panel-maintenance",
    actions: [{ type: "selectChannel", channelId: CHANNEL_MAINTENANCE }],
  },
  {
    // 取得に失敗したクエリと、結果が空のクエリ
    name: "panel-muted-channel",
    actions: [{ type: "selectChannel", channelId: CHANNEL_MUTED }],
  },
  {
    name: "panel-sidebar-group-collapsed",
    actions: [
      {
        type: "toggleSidebarGroup",
        group: { type: "channel", channelId: CHANNEL_MAINTENANCE },
      },
    ],
  },
  {
    // チャンネルが消えたクエリは、未所属のグループに入る
    name: "panel-unaffiliated",
    actions: [],
    patch: {
      ...NO_SEED,
      "channels.v1": [
        {
          id: CHANNEL_REVIEW,
          name: "要確認",
          symbolName: "tray.full",
          showsInMenuBar: true,
          notifyOnNewMatch: true,
          notifyOnCIChange: true,
          notifyOnReviewDecision: true,
          notifyOnNewComment: true,
        },
      ],
    },
  },
  {
    name: "panel-jump-target",
    actions: [{ type: "jumpToQuery", queryId: QUERY_MINE }],
  },
  // アクティビティ
  {
    name: "panel-activity-archived",
    actions: [{ type: "setActivityTab", tab: "archived" }],
  },
  {
    name: "panel-activity-all-archived",
    actions: [{ type: "archiveTimeline", channelId: CHANNEL_REVIEW }],
  },
  {
    name: "panel-activity-hidden",
    actions: [{ type: "toggleActivity" }],
  },
  { name: "panel-no-activity", actions: [], patch: { "timeline.v1": [] } },
  // 状況カード
  {
    name: "panel-auth-error",
    actions: [],
    patch: failure({ type: "auth" }),
  },
  {
    name: "panel-rate-limited",
    actions: [],
    // 再開の見込み時刻(UNIX秒)
    patch: failure({ type: "rateLimited", until: 1_796_788_800 }),
  },
  {
    name: "panel-rate-limited-unknown",
    actions: [],
    patch: failure({ type: "rateLimited" }),
  },
  {
    name: "panel-network-error",
    actions: [],
    patch: failure({ type: "network" }),
  },
  // 空のフィード
  {
    name: "panel-no-queries",
    actions: [],
    patch: { ...NO_SEED, "sections.v1": [] },
  },
  {
    name: "panel-no-channels",
    actions: [],
    patch: { ...NO_SEED, "channels.v1": [], "sections.v1": [] },
  },
];

export const STORY_STATES: StateSpec[] = [...PANEL_STATES, ...DIALOG_STATES];
