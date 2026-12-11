import type { Meta, StoryObj } from "@storybook/react-vite";

import { issue, pullRequest } from "../../shared/storybook/core-states";
import { LabelChips } from "./label-chips";

const meta = {
  title: "widgets/feed/LabelChips",
  component: LabelChips,
  args: { labels: pullRequest("panel", "PR_demo_1").labels },
} satisfies Meta<typeof LabelChips>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Two: Story = {};

/** What does not fit is shown as a count */
export const WithOverflow: Story = {
  args: { labels: pullRequest("panel", "PR_demo_3").labels },
};

export const FromIssue: Story = {
  args: { labels: issue("panel-maintenance", "I_demo_3").labels },
};

/** When there are no labels, nothing is shown */
export const None: Story = {
  args: { labels: pullRequest("panel", "PR_demo_2").labels },
};
