import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { activityOf, viewState } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { Activity } from "./activity";

/** The part of the core-built state that goes to the activity */
const stateArgs = (name: string) => ({
  activity: activityOf(name),
  width: viewState(name).layout.activityWidth,
});

const meta = {
  title: "widgets/activity/Activity",
  component: Activity,
  decorators: [onCard()],
  parameters: { layout: "fullscreen" },
  args: {
    ...stateArgs("panel"),
    onSetTab: fn(),
    onArchive: fn(),
    onArchiveRow: fn(),
  },
} satisfies Meta<typeof Activity>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Unread items are laid out as a timeline under the headings for each day */
export const Unread: Story = {};

export const Archived: Story = { args: stateArgs("panel-activity-archived") };

/** After archiving all unread items. Unread is empty, and the archive has accumulated them */
export const AllArchived: Story = {
  args: stateArgs("panel-activity-all-archived"),
};

export const Empty: Story = { args: stateArgs("panel-no-activity") };

export const Narrow: Story = { args: { width: 260 } };

export const Wide: Story = { args: { width: 420 } };
