/**
 * The list of states for the panel and its widgets. The real core builds each state by applying actions to a fixture.
 * Storybook turns every entry in this list into story input (`.storybook/core-states.ts`).
 * The dialog and settings screen states are shared with the e2e render checks (`dialog-states.ts`)
 */
import type { Action } from "../src/ui/shared/core/generated/Action.ts";
import {
  CHANNEL_MAINTENANCE,
  DIALOG_STATES,
  QUERY_REVIEW,
} from "./dialog-states.ts";

export { FIXTURE, NOW_MS } from "./dialog-states.ts";

/** Spec of a state the core builds */
interface StateSpec {
  /** The state name. Stories pick the state by this name */
  name: string;
  /** Actions applied in order after the fixture loads */
  actions: Action[];
  /** Fixture override (per top-level key) */
  patch?: Record<string, unknown>;
}

const CHANNEL_REVIEW = "00000000-0000-4000-8000-000000000101";
const CHANNEL_MUTED = "00000000-0000-4000-8000-000000000103";
const QUERY_MINE = "00000000-0000-4000-8000-000000000202";

/** Keeps the step that fills in a no-notification channel from running (loading an old-format fixture fills it in) */
const NO_SEED = { "channels.v1.mutedSeeded": true };

const checks = (...prIds: string[]): Action[] =>
  prIds.map((prId) => ({ type: "toggleChecks", prId }));

/** A state where the fetch failed. A status card appears */
const failure = (failureValue: Record<string, unknown>) => ({
  tickFailure: failureValue,
});

const PANEL_STATES: StateSpec[] = [
  // Default. The sidebar, feed and activity sit side by side
  { name: "panel", actions: [] },
  {
    name: "panel-standard",
    actions: [{ type: "setWindowStyle", style: "standard" }],
  },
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
    // A query that failed to fetch and a query with an empty result
    name: "panel-muted-channel",
    actions: [{ type: "selectChannel", channelId: CHANNEL_MUTED }],
  },
  {
    // Two channels displayed: a section per channel in the feed
    name: "panel-two-channels",
    actions: [{ type: "toggleChannel", channelId: CHANNEL_MAINTENANCE }],
  },
  {
    // One of the two displayed channels has no queries
    name: "panel-two-channels-without-queries",
    actions: [{ type: "toggleChannel", channelId: CHANNEL_MAINTENANCE }],
    patch: {
      ...NO_SEED,
      "sections.v1": [
        {
          id: QUERY_REVIEW,
          name: "レビュー依頼",
          channelID: CHANNEL_REVIEW,
          query: "is:open is:pr review-requested:@me",
        },
      ],
    },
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
    // A query whose channel is gone goes into the unassigned group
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
  // Activity
  {
    name: "panel-activity-archived",
    actions: [{ type: "setActivityTab", tab: "archived" }],
  },
  {
    name: "panel-activity-all-archived",
    actions: [{ type: "archiveTimeline" }],
  },
  {
    name: "panel-activity-hidden",
    actions: [{ type: "toggleActivity" }],
  },
  { name: "panel-no-activity", actions: [], patch: { "timeline.v1": [] } },
  // Status card
  {
    name: "panel-auth-error",
    actions: [],
    patch: failure({ type: "auth" }),
  },
  {
    name: "panel-rate-limited",
    actions: [],
    // Expected resume time (UNIX seconds)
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
  // Empty feed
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
