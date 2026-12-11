import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { activityRow } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { ActivityRow } from "./activity-row";

const meta = {
  title: "widgets/activity/ActivityRow",
  component: ActivityRow,
  decorators: [
    onCard(120),
    (Story) => (
      <div className="w-[420px] px-1.5">
        <Story />
      </div>
    ),
  ],
  parameters: { layout: "fullscreen" },
  args: { row: activityRow("panel", "ciFailed"), onArchive: fn() },
} satisfies Meta<typeof ActivityRow>;

export default meta;
type Story = StoryObj<typeof meta>;

export const CiFailed: Story = {};

export const CiRecovered: Story = {
  args: { row: activityRow("panel", "ciRecovered") },
};

/** A comment excerpt and its author */
export const NewComment: Story = {
  args: { row: activityRow("panel", "newComment") },
};

export const ReviewApproved: Story = {
  args: { row: activityRow("panel", "reviewApproved") },
};

export const ChangesRequested: Story = {
  args: { row: activityRow("panel", "changesRequested") },
};

export const NewMatch: Story = {
  args: { row: activityRow("panel", "newMatch") },
};

/** A row in the archived tab. The archive button does not appear */
export const InArchive: Story = {
  args: { onArchive: undefined },
};
