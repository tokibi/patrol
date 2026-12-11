import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { mainScreen } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { ChannelHeader } from "./channel-header";

const { feed } = mainScreen("panel");
// The state with the activity closed. The heading receives the unread count from the core
const hidden = mainScreen("panel-activity-hidden");

const meta = {
  title: "widgets/channel-header/ChannelHeader",
  component: ChannelHeader,
  decorators: [
    onCard(120),
    (Story) => (
      <div className="w-[780px]">
        <Story />
      </div>
    ),
  ],
  args: {
    channel: feed.header.channel,
    activityOpen: true,
    unreadCount: feed.header.unreadActivityCount,
    onEditChannel: fn(),
    onToggleActivity: fn(),
  },
} satisfies Meta<typeof ChannelHeader>;

export default meta;
type Story = StoryObj<typeof meta>;

export const ActivityOpen: Story = {};

export const ActivityClosedWithUnread: Story = {
  args: {
    activityOpen: false,
    unreadCount: hidden.feed.header.unreadActivityCount,
  },
};

export const EmptyChannel: Story = {
  args: { channel: null, activityOpen: false, unreadCount: 0 },
};
