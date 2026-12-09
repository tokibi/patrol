import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { pullRequest } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { PullRequestRow } from "./pull-request-row";

const meta = {
  title: "widgets/feed/PullRequestRow",
  component: PullRequestRow,
  decorators: [
    onCard(120),
    (Story) => (
      <div className="w-[540px] px-1.5">
        <Story />
      </div>
    ),
  ],
  args: { pr: pullRequest("panel", "PR_demo_1"), onToggleChecks: fn() },
  parameters: { layout: "fullscreen" },
} satisfies Meta<typeof PullRequestRow>;

export default meta;
type Story = StoryObj<typeof meta>;

/** CIが失敗している。長いタイトルは2行まで */
export const Failing: Story = {};

export const Passing: Story = {
  args: { pr: pullRequest("panel", "PR_demo_2") },
};

/** CI実行中。ラベルとレビュワーが多く、あふれた分は件数で示す */
export const ManyLabelsAndReviewers: Story = {
  args: { pr: pullRequest("panel", "PR_demo_3") },
};

/** Draftは、タイトルを一段沈める。checkがない */
export const Draft: Story = {
  args: { pr: pullRequest("panel", "PR_demo_4") },
};

export const ShortTitle: Story = {
  args: { pr: pullRequest("panel", "PR_demo_5") },
};

/** check一覧を開いた状態。上限で切れた分は、GitHubへのリンクになる */
export const ChecksExpanded: Story = {
  decorators: [
    // 一覧の分だけ、面を高くする
    (Story) => (
      <div className="h-[520px]">
        <Story />
      </div>
    ),
  ],
  args: { pr: pullRequest("panel-checks-expanded", "PR_demo_1") },
};

export const ChecksExpandedWithoutOverflow: Story = {
  decorators: ChecksExpanded.decorators ?? [],
  args: { pr: pullRequest("panel-checks-expanded", "PR_demo_3") },
};
