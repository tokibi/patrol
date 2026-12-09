import type { Meta, StoryObj } from "@storybook/react-vite";

import { pullRequest } from "../../shared/storybook/core-states";
import { ReviewerStack } from "./reviewer-stack";

const meta = {
  title: "widgets/feed/ReviewerStack",
  component: ReviewerStack,
  args: { reviewers: pullRequest("panel", "PR_demo_1").reviewers },
} satisfies Meta<typeof ReviewerStack>;

export default meta;
type Story = StoryObj<typeof meta>;

/** アバターの枠の色が、レビューの状態(承認、要修正、コメント、待ち)を示す */
export const FourStates: Story = {};

export const WithOverflow: Story = {
  args: { reviewers: pullRequest("panel", "PR_demo_3").reviewers },
};

export const Single: Story = {
  args: { reviewers: pullRequest("panel", "PR_demo_2").reviewers },
};

/** レビュワーがいないときは、何も出さない */
export const None: Story = {
  args: { reviewers: pullRequest("panel", "PR_demo_4").reviewers },
};
