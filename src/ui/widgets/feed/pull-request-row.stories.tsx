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

/** CI is failing. A long title is limited to two lines */
export const Failing: Story = {};

export const Passing: Story = {
  args: { pr: pullRequest("panel", "PR_demo_2") },
};

/** CI is running. There are many labels and reviewers, and the overflow is shown as a count */
export const ManyLabelsAndReviewers: Story = {
  args: { pr: pullRequest("panel", "PR_demo_3") },
};

/** A Draft sinks the title one step. It has no checks */
export const Draft: Story = {
  args: { pr: pullRequest("panel", "PR_demo_4") },
};

export const ShortTitle: Story = {
  args: { pr: pullRequest("panel", "PR_demo_5") },
};

/** The state with the check list open. The items cut off by the limit become a link to GitHub */
export const ChecksExpanded: Story = {
  decorators: [
    // Raises the surface by the height of the list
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
