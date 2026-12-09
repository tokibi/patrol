/**
 * ストーリーの入力になる、実際のコアが作った `ViewState`。
 * 状態の一覧は `e2e/story-states.ts`。ストーリーが `ViewState` を手で組み立てると、コアが作らない値も型に通ってしまうため、
 * ウィジェットのストーリーは、ここから取り出した部分だけを渡す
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

/** 名前の状態。一覧にない名前は、タイプミスなので投げる */
export const viewState = (name: string): ViewState => {
  const state = states[name];
  if (!state) {
    throw new Error(`no view state named "${name}" in e2e/story-states.ts`);
  }
  return state;
};

/** 監視画面(フィードとアクティビティ)の状態。設定画面の状態を渡すと投げる */
export const mainScreen = (
  name: string
): { feed: FeedView; activity: ActivityView | null } => {
  const { screen } = viewState(name);
  if (screen.type !== "main") {
    throw new Error(`"${name}" is the settings screen`);
  }
  return screen;
};

/** アクティビティを出している状態のアクティビティ */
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

/** 開いているダイアログのうち、種類が `type` のもの */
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

/** フィードのクエリごとのまとまり。空の画面(クエリやチャンネルがない状態)なら投げる */
export const queryGroups = (name: string): QueryGroupView[] => {
  const { body } = mainScreen(name).feed;
  if (body.type !== "groups") {
    throw new Error(`"${name}" has an empty feed`);
  }
  return body.groups;
};

/** フィードの全アイテム(クエリのまとまりを順に並べたもの) */
const feedItems = (name: string): ItemView[] =>
  queryGroups(name).flatMap((group) => group.items);

/** フィードのPR行。`id` はGitHubのノードID(フィクスチャの `PR_demo_1` など) */
export const pullRequest = (name: string, id: string): PullRequestRow => {
  const found = feedItems(name).find((item) => item.id === id);
  if (found?.type !== "pullRequest") {
    throw new Error(`"${name}" has no pull request ${id}`);
  }
  return found;
};

/** フィードのissue行 */
export const issue = (name: string, id: string): IssueRow => {
  const found = feedItems(name).find((item) => item.id === id);
  if (found?.type !== "issue") {
    throw new Error(`"${name}" has no issue ${id}`);
  }
  return found;
};

/** アクティビティの行のうち、最初の種類が `kind` のもの */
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
