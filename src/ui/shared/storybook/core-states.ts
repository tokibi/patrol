/**
 * The `ViewState` that the real core built, used as story input.
 * The list of states is `e2e/story-states.ts`. If a story built a `ViewState` by hand, values the core never makes would still pass the type check,
 * so widget stories receive only the parts taken from here
 */
import { states } from "virtual:patrol-view-states";

import type {
  ActivityRow,
  ActivityView,
  DialogView,
  FeedView,
  IssueRow,
  PullRequestRow,
  QueryGroupView,
  SettingsView,
  ViewState,
} from "../core";
import type { ItemView } from "../core/generated/ItemView";

/** The state with that name. A name not in the list is a typo, so it throws */
export const viewState = (name: string): ViewState => {
  const state = states[name];
  if (!state) {
    throw new Error(`no view state named "${name}" in e2e/story-states.ts`);
  }
  return state;
};

export const floatingFeedWidth = (name: string): number => {
  const { frame } = viewState(name).layout;
  if (frame.type !== "floating") {
    throw new Error(`"${name}" is a standard-style window`);
  }
  return frame.feedWidth;
};

/** The state of the watch screen (feed and activity). It throws if given a settings screen state */
export const mainScreen = (
  name: string
): { feed: FeedView; activity: ActivityView | null } => {
  const { screen } = viewState(name);
  if (screen.type !== "main") {
    throw new Error(`"${name}" is the settings screen`);
  }
  return screen;
};

/** The activity of a state that shows the activity */
export const activityOf = (name: string): ActivityView => {
  const { activity } = mainScreen(name);
  if (!activity) {
    throw new Error(`"${name}" hides the activity`);
  }
  return activity;
};

export const settingsOf = (name: string): SettingsView => {
  const { screen } = viewState(name);
  if (screen.type !== "settings") {
    throw new Error(`"${name}" is not the settings screen`);
  }
  return screen.settings;
};

/** Among the open dialogs, the one whose kind is `type` */
export const dialogOf = <T extends DialogView["type"]>(
  name: string,
  type: T
): Extract<DialogView, { type: T }> => {
  const { dialog } = viewState(name);
  if (dialog?.type !== type) {
    throw new Error(`"${name}" does not open a ${type} dialog`);
  }
  return dialog as Extract<DialogView, { type: T }>;
};

/** The per-query groups of the feed. It throws for an empty screen (no queries or channels) */
export const queryGroups = (name: string): QueryGroupView[] => {
  const { body } = mainScreen(name).feed;
  if (body.type !== "groups") {
    throw new Error(`"${name}" has an empty feed`);
  }
  return body.groups;
};

/** All items of the feed (the query groups in order) */
const feedItems = (name: string): ItemView[] =>
  queryGroups(name).flatMap((group) => group.items);

/** A PR row of the feed. `id` is the GitHub node ID (such as `PR_demo_1` in the fixture) */
export const pullRequest = (name: string, id: string): PullRequestRow => {
  const found = feedItems(name).find((item) => item.id === id);
  if (found?.type !== "pullRequest") {
    throw new Error(`"${name}" has no pull request ${id}`);
  }
  return found;
};

/** An issue row of the feed */
export const issue = (name: string, id: string): IssueRow => {
  const found = feedItems(name).find((item) => item.id === id);
  if (found?.type !== "issue") {
    throw new Error(`"${name}" has no issue ${id}`);
  }
  return found;
};

/** The first activity row whose kind is `kind` */
export const activityRow = (
  name: string,
  kind: ActivityRow["kind"]
): ActivityRow => {
  for (const group of activityOf(name).groups) {
    const found = group.entries.find((entry) => entry.kind === kind);
    if (found) {
      return found;
    }
  }
  throw new Error(`"${name}" has no ${kind} activity`);
};
