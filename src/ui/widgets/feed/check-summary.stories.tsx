import type { Meta, StoryObj } from "@storybook/react-vite";

import { pullRequest } from "../../shared/storybook/core-states";
import { CheckSummary } from "./check-summary";

const meta = {
  title: "widgets/feed/CheckSummary",
  component: CheckSummary,
  args: { segments: pullRequest("panel", "PR_demo_1").checkSummary },
} satisfies Meta<typeof CheckSummary>;

export default meta;
type Story = StoryObj<typeof meta>;

/** A mix of failed, running, canceled, success and skipped */
export const Mixed: Story = {};

export const AllPassing: Story = {
  args: { segments: pullRequest("panel", "PR_demo_2").checkSummary },
};

export const Single: Story = {
  args: { segments: pullRequest("panel", "PR_demo_5").checkSummary },
};
