import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { mainScreen, viewState } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { Feed } from "./feed";

/** コアが作った状態の、フィードに渡す部分 */
const stateArgs = (name: string) => ({
  feed: mainScreen(name).feed,
  width: viewState(name).layout.feedWidth,
});

const meta = {
  title: "widgets/feed/Feed",
  component: Feed,
  decorators: [onCard()],
  parameters: { layout: "fullscreen" },
  args: {
    ...stateArgs("panel"),
    onToggleActivity: fn(),
    onToggleQueryCollapsed: fn(),
    onJumpToFirstFailure: fn(),
    onToggleChecks: fn(),
    onJumpHandled: fn(),
  },
} satisfies Meta<typeof Feed>;

export default meta;
type Story = StoryObj<typeof meta>;

/** チャンネルの全クエリの結果を、1つのスクロールで並べる */
export const Default: Story = {};

/** PRの行を押して、checkの一覧を開いた状態(上限で切れた分は、GitHubへのリンク) */
export const ChecksExpanded: Story = {
  args: stateArgs("panel-checks-expanded"),
};

export const QueriesCollapsed: Story = {
  args: stateArgs("panel-query-collapsed"),
};

/** issueと、Dependabotの更新PR */
export const IssuesAndDependencyPullRequests: Story = {
  args: stateArgs("panel-maintenance"),
};

/** 取得に失敗したクエリは、エラーを出し、結果の欄は空のクエリ */
export const QueryError: Story = { args: stateArgs("panel-muted-channel") };

/** アクティビティを隠すと、見出しに、表示し直すボタンが出る */
export const ActivityHidden: Story = {
  args: stateArgs("panel-activity-hidden"),
};

/** コアが、サイドバーで選んだクエリへのスクロールを指している。スクロールしたら `onJumpHandled` で知らせる */
export const JumpTarget: Story = { args: stateArgs("panel-jump-target") };

export const NoQueries: Story = { args: stateArgs("panel-no-queries") };

export const NoChannels: Story = { args: stateArgs("panel-no-channels") };
