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

/** The color of the avatar border shows the review state (approved, changes requested, comment, waiting) */
export const FourStates: Story = {};

export const WithOverflow: Story = {
  args: { reviewers: pullRequest("panel", "PR_demo_3").reviewers },
};

export const Single: Story = {
  args: { reviewers: pullRequest("panel", "PR_demo_2").reviewers },
};

/** When there are no reviewers, nothing is shown */
export const None: Story = {
  args: { reviewers: pullRequest("panel", "PR_demo_4").reviewers },
};
