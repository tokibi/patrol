import type { Meta, StoryObj } from "@storybook/react-vite";

import { issue } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { IssueRow } from "./issue-row";

const meta = {
  title: "widgets/feed/IssueRow",
  component: IssueRow,
  decorators: [
    onCard(120),
    (Story) => (
      <div className="w-[540px] px-1.5">
        <Story />
      </div>
    ),
  ],
  parameters: { layout: "fullscreen" },
  args: { issue: issue("panel-maintenance", "I_demo_1") },
} satisfies Meta<typeof IssueRow>;

export default meta;
type Story = StoryObj<typeof meta>;

export const WithLabels: Story = {};

export const NoLabels: Story = {
  args: { issue: issue("panel-maintenance", "I_demo_2") },
};

export const ManyLabels: Story = {
  args: { issue: issue("panel-maintenance", "I_demo_3") },
};
